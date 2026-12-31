#![forbid(unsafe_code)]

//! Sans-I/O Obfuscated2 transport obfuscation.
//!
//! This module implements the 64-byte Obfuscated2 handshake header and the
//! two independent AES-256-CTR directions. It does not open sockets, parse MTProxy
//! links, implement FakeTLS, or perform an MTProto authorization-key handshake.
//! The caller supplies CSPRNG bytes and the already validated transport tag and
//! DC wire value. Secret key material is zeroized; no secret is included in
//! errors or `Debug` output.
//!
//! The outbound CTR stream consumes the complete 64-byte handshake before the
//! first payload byte. The inbound stream starts at byte zero for the first
//! server payload. Both streams are advanced by exactly the number of bytes
//! passed to `encrypt` or `decrypt`, including when calls are fragmented.

use core::fmt;

use aes::cipher::{Array, BlockCipherEncrypt, KeyInit};
use aes::{Aes256, Block};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

use crate::record::{RandomSource, RandomSourceError};

pub const OBFUSCATED2_HEADER_BYTES: usize = 64;
pub const OBFUSCATED2_SECRET_KEY_BYTES: usize = 16;
pub const OBFUSCATED2_KEY_BYTES: usize = 32;
pub const OBFUSCATED2_IV_BYTES: usize = 16;
pub const AES_BLOCK_BYTES: usize = 16;
/// A local anti-livelock bound, not a Telegram protocol constant. A CSPRNG
/// should practically never produce this many reserved candidates in a row.
pub const MAX_HEADER_ATTEMPTS: usize = 1024;

const RESERVED_FIRST_WORDS: [u32; 7] = [
    0x4441_4548, // HEAD
    0x5453_4f50, // POST
    0x2054_4547, // GET<space>
    0x4954_504f, // OPTI
    0x0201_0316, // reserved TLS-related prefix in the pinned implementations
    0xdddd_dddd, // Padded Intermediate
    0xeeee_eeee, // Intermediate
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Obfuscated2Error {
    InvalidSecretLength,
    InvalidHeaderLength,
    RandomSourceFailed,
    HeaderRetryExhausted,
    ProtocolMismatch,
    FakeTlsUnsupported,
}

impl fmt::Display for Obfuscated2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::InvalidSecretLength => {
                "Obfuscated2 secret must be empty or exactly 16 parsed key bytes"
            }
            Self::InvalidHeaderLength => "Obfuscated2 header must be exactly 64 bytes",
            Self::RandomSourceFailed => "injected random source failed",
            Self::HeaderRetryExhausted => {
                "random source repeatedly produced reserved Obfuscated2 headers"
            }
            Self::ProtocolMismatch => {
                "decrypted Obfuscated2 protocol tag does not match the expected tag"
            }
            Self::FakeTlsUnsupported => {
                "FakeTLS/ee MTProxy secrets require a separate verified FakeTLS implementation"
            }
        };
        f.write_str(text)
    }
}

impl From<RandomSourceError> for Obfuscated2Error {
    fn from(_error: RandomSourceError) -> Self {
        Self::RandomSourceFailed
    }
}

/// Metadata recovered from a received Obfuscated2 header.
///
/// `dc` preserves the signed 16-bit wire interpretation. DC offset and
/// media-only policy belong to the connection owner, not this module.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Obfuscated2Metadata {
    pub protocol: [u8; 4],
    pub dc: i16,
}

/// AES-CTR state for one direction. The counter is incremented as a
/// big-endian 128-bit integer, matching Go `cipher.NewCTR` and OpenSSL CTR.
struct CtrStream {
    cipher: Aes256,
    counter: [u8; OBFUSCATED2_IV_BYTES],
    key_stream: [u8; AES_BLOCK_BYTES],
    /// Number of key-stream bytes already consumed; 16 means generate next.
    used: usize,
}

impl CtrStream {
    fn new(key: &[u8; OBFUSCATED2_KEY_BYTES], iv: &[u8; OBFUSCATED2_IV_BYTES]) -> Self {
        let mut key_copy = *key;
        let mut key_array = Array::from(key_copy);
        let cipher = Aes256::new(&key_array);
        key_array.as_mut_slice().zeroize();
        key_copy.zeroize();
        Self {
            cipher,
            counter: *iv,
            key_stream: [0_u8; AES_BLOCK_BYTES],
            used: AES_BLOCK_BYTES,
        }
    }

    fn increment_counter(&mut self) {
        for byte in self.counter.iter_mut().rev() {
            let (next, overflow) = (*byte).overflowing_add(1);
            *byte = next;
            if !overflow {
                break;
            }
        }
    }

    fn apply(&mut self, bytes: &mut [u8]) {
        for byte in bytes {
            if self.used == AES_BLOCK_BYTES {
                let mut block = Block::from([0_u8; AES_BLOCK_BYTES]);
                self.cipher.encrypt_block(&mut block);
                let new_stream: [u8; AES_BLOCK_BYTES] = block.into();
                let previous = core::mem::replace(&mut self.key_stream, new_stream);
                previous.zeroize();
                self.increment_counter();
                self.used = 0;
            }
            *byte ^= self.key_stream[self.used];
            self.used += 1;
        }
    }
}

impl Drop for CtrStream {
    fn drop(&mut self) {
        self.counter.zeroize();
        self.key_stream.zeroize();
        self.used = 0;
    }
}

/// A directional Obfuscated2 stream. It deliberately does not implement
/// `Debug`, so key/IV state cannot be accidentally formatted into logs.
pub struct Obfuscated2 {
    outbound: CtrStream,
    inbound: CtrStream,
}

impl fmt::Debug for Obfuscated2 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Obfuscated2 { redacted }")
    }
}

impl Obfuscated2 {
    /// Creates a client handshake and returns `(connection, header)`.
    ///
    /// `secret` is either empty for direct Obfuscated2 or exactly the 16-byte
    /// key from an already parsed MTProxy secret. Full MTProxy links, including
    /// tags and cloak hosts, must be parsed by their owning adapter first.
    /// `dc` is the signed 16-bit wire value; Test/media offsets are not applied
    /// implicitly. The returned header must be written before payload bytes.
    pub fn handshake<R: RandomSource + ?Sized>(
        random: &mut R,
        protocol: [u8; 4],
        dc: i16,
        secret: &[u8],
    ) -> Result<(Self, [u8; OBFUSCATED2_HEADER_BYTES]), Obfuscated2Error> {
        validate_secret(secret)?;
        let mut init = generate_init(random)?;
        init[56..60].copy_from_slice(&protocol);
        init[60..62].copy_from_slice(&dc.to_le_bytes());

        let (mut outbound, inbound) = create_streams(&init, secret);
        let mut encrypted = Zeroizing::new([0_u8; OBFUSCATED2_HEADER_BYTES]);
        encrypted[..].copy_from_slice(&init[..]);
        // This advances outbound CTR by exactly 64 bytes. The first 56 bytes
        // of the wire header remain plaintext; only the tail is ciphertext.
        outbound.apply(&mut encrypted[..]);

        let mut header = [0_u8; OBFUSCATED2_HEADER_BYTES];
        header[..56].copy_from_slice(&init[..56]);
        header[56..].copy_from_slice(&encrypted[56..]);
        Ok((Self { outbound, inbound }, header))
    }

    /// Accepts a received 64-byte header for a deterministic mock server or a
    /// future socket adapter. The expected protocol tag is checked after
    /// decryption; a mismatch fails closed and drops both stream states.
    ///
    /// The returned connection has the directions swapped relative to a
    /// client: its `decrypt` consumes client outbound ciphertext and its
    /// `encrypt` produces server outbound ciphertext.
    pub fn accept(
        header: &[u8],
        secret: &[u8],
        expected_protocol: [u8; 4],
    ) -> Result<(Self, Obfuscated2Metadata), Obfuscated2Error> {
        if header.len() != OBFUSCATED2_HEADER_BYTES {
            return Err(Obfuscated2Error::InvalidHeaderLength);
        }
        validate_secret(secret)?;
        let mut received = Zeroizing::new([0_u8; OBFUSCATED2_HEADER_BYTES]);
        received[..].copy_from_slice(header);

        let (client_outbound, client_inbound) = create_streams(&received, secret);
        // gotd swaps the streams on the server side. The client outbound
        // stream is now the server inbound stream and has consumed the header.
        let mut inbound = client_outbound;
        let outbound = client_inbound;
        inbound.apply(&mut received[..]);

        let mut protocol = [0_u8; 4];
        protocol.copy_from_slice(&received[56..60]);
        let mut dc_bytes = [0_u8; 2];
        dc_bytes.copy_from_slice(&received[60..62]);
        let metadata = Obfuscated2Metadata {
            protocol,
            dc: i16::from_le_bytes(dc_bytes),
        };
        if metadata.protocol != expected_protocol {
            return Err(Obfuscated2Error::ProtocolMismatch);
        }
        Ok((Self { outbound, inbound }, metadata))
    }

    /// Encrypts client outbound bytes in place without resetting CTR state.
    pub fn encrypt(&mut self, bytes: &mut [u8]) {
        self.outbound.apply(bytes);
    }

    /// Decrypts server inbound bytes in place without resetting CTR state.
    /// On a server connection this method is the corresponding inbound path.
    pub fn decrypt(&mut self, bytes: &mut [u8]) {
        self.inbound.apply(bytes);
    }
}

fn validate_secret(secret: &[u8]) -> Result<(), Obfuscated2Error> {
    match secret.len() {
        0 | OBFUSCATED2_SECRET_KEY_BYTES => Ok(()),
        // gotd's parser distinguishes a 17-byte tagged secret from a longer
        // FakeTLS secret. This low-level API accepts only an already parsed
        // 16-byte key, so longer ee input is explicitly unsupported.
        len if len > OBFUSCATED2_SECRET_KEY_BYTES + 1 && secret.first() == Some(&0xee) => {
            Err(Obfuscated2Error::FakeTlsUnsupported)
        }
        _ => Err(Obfuscated2Error::InvalidSecretLength),
    }
}

fn sha256_key(key: &[u8], secret: &[u8]) -> Zeroizing<[u8; OBFUSCATED2_KEY_BYTES]> {
    let mut hasher = Sha256::new();
    hasher.update(key);
    hasher.update(secret);
    let mut digest = hasher.finalize();
    let mut output = Zeroizing::new([0_u8; OBFUSCATED2_KEY_BYTES]);
    output[..].copy_from_slice(digest.as_slice());
    digest.as_mut_slice().zeroize();
    output
}

fn create_streams(
    init: &[u8; OBFUSCATED2_HEADER_BYTES],
    secret: &[u8],
) -> (CtrStream, CtrStream) {
    debug_assert!(secret.is_empty() || secret.len() == OBFUSCATED2_SECRET_KEY_BYTES);
    let mut encrypt_key = Zeroizing::new([0_u8; OBFUSCATED2_KEY_BYTES]);
    let mut encrypt_iv = Zeroizing::new([0_u8; OBFUSCATED2_IV_BYTES]);
    encrypt_key[..].copy_from_slice(&init[8..40]);
    encrypt_iv[..].copy_from_slice(&init[40..56]);

    let mut reversed = Zeroizing::new([0_u8; 48]);
    reversed[..].copy_from_slice(&init[8..56]);
    reversed.reverse();
    let mut decrypt_key = Zeroizing::new([0_u8; OBFUSCATED2_KEY_BYTES]);
    let mut decrypt_iv = Zeroizing::new([0_u8; OBFUSCATED2_IV_BYTES]);
    decrypt_key[..].copy_from_slice(&reversed[..32]);
    decrypt_iv[..].copy_from_slice(&reversed[32..48]);

    if !secret.is_empty() {
        // `validate_secret` guarantees exactly 16 bytes on this path.
        let key_secret = &secret[..OBFUSCATED2_SECRET_KEY_BYTES];
        let new_encrypt_key = sha256_key(&encrypt_key[..], key_secret);
        let new_decrypt_key = sha256_key(&decrypt_key[..], key_secret);
        // Assignment drops and zeroizes the previous Zeroizing values.
        encrypt_key = new_encrypt_key;
        decrypt_key = new_decrypt_key;
    }

    let outbound = CtrStream::new(&encrypt_key, &encrypt_iv);
    let inbound = CtrStream::new(&decrypt_key, &decrypt_iv);
    (outbound, inbound)
}

fn forbidden_init(init: &[u8; OBFUSCATED2_HEADER_BYTES]) -> bool {
    if init[0] == 0xef {
        return true;
    }
    let first = u32::from_le_bytes([init[0], init[1], init[2], init[3]]);
    if RESERVED_FIRST_WORDS.contains(&first) {
        return true;
    }
    let second = u32::from_le_bytes([init[4], init[5], init[6], init[7]]);
    second == 0
}

fn generate_init<R: RandomSource + ?Sized>(
    random: &mut R,
) -> Result<Zeroizing<[u8; OBFUSCATED2_HEADER_BYTES]>, Obfuscated2Error> {
    for _ in 0..MAX_HEADER_ATTEMPTS {
        let mut candidate = Zeroizing::new([0_u8; OBFUSCATED2_HEADER_BYTES]);
        random.fill_bytes(&mut candidate[..])?;
        if !forbidden_init(&candidate) {
            return Ok(candidate);
        }
    }
    Err(Obfuscated2Error::HeaderRetryExhausted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed_hex<const N: usize>(input: &str) -> [u8; N] {
        fn nibble(byte: u8) -> u8 {
            match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => panic!("invalid test hex"),
            }
        }
        assert_eq!(input.len(), N * 2, "test vector length");
        let input = input.as_bytes();
        let mut output = [0_u8; N];
        for (index, byte) in output.iter_mut().enumerate() {
            *byte = (nibble(input[index * 2]) << 4) | nibble(input[index * 2 + 1]);
        }
        output
    }

    struct SliceRandom<'a> {
        bytes: &'a [u8],
        offset: usize,
        calls: usize,
    }

    impl<'a> SliceRandom<'a> {
        fn new(bytes: &'a [u8]) -> Self {
            Self {
                bytes,
                offset: 0,
                calls: 0,
            }
        }
    }

    impl RandomSource for SliceRandom<'_> {
        fn fill_bytes(&mut self, output: &mut [u8]) -> Result<(), RandomSourceError> {
            self.calls += 1;
            let end = self.offset.checked_add(output.len()).ok_or(RandomSourceError)?;
            if end > self.bytes.len() {
                return Err(RandomSourceError);
            }
            output.copy_from_slice(&self.bytes[self.offset..end]);
            self.offset = end;
            Ok(())
        }
    }

    struct FailingRandom;

    impl RandomSource for FailingRandom {
        fn fill_bytes(&mut self, _output: &mut [u8]) -> Result<(), RandomSourceError> {
            Err(RandomSourceError)
        }
    }

    struct RepeatingForbidden;

    impl RandomSource for RepeatingForbidden {
        fn fill_bytes(&mut self, output: &mut [u8]) -> Result<(), RandomSourceError> {
            output.fill(0xef);
            Ok(())
        }
    }

    const GOTD_INIT: &str = "f5768f50b731260a46be1027c2eeaa39350624f0b6da59eba56c81fe4510c2e0b61d3dd323ee02388633e3837a0c1c24fa6f29ccd724be6f416ff7b026f6cce6";
    const GOTD_SECRET: &str = "8a96ef6e42a18c21837580cd1c91c5a8";
    const GOTD_HEADER: &str = "f5768f50b731260a46be1027c2eeaa39350624f0b6da59eba56c81fe4510c2e0b61d3dd323ee02388633e3837a0c1c24fa6f29ccd724be6fbea2dde16dc59dd2";
    const EMPTY_INIT: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f";
    const EMPTY_HEADER: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f3031323334353637752b166d1c00fd5d";

    #[test]
    fn gotd_header_and_directional_payload_vectors() -> Result<(), Obfuscated2Error> {
        let init = fixed_hex::<64>(GOTD_INIT);
        let secret = fixed_hex::<16>(GOTD_SECRET);
        let mut random = SliceRandom::new(&init);
        let (mut client, header) =
            Obfuscated2::handshake(&mut random, [0xdd; 4], 2, &secret)?;
        assert_eq!(header, fixed_hex::<64>(GOTD_HEADER));
        assert_eq!(random.calls, 1);

        let mut encrypted = *b"abcd";
        client.encrypt(&mut encrypted);
        assert_eq!(encrypted, fixed_hex::<4>("ca7a8226"));
        let mut decrypted = *b"abcd";
        client.decrypt(&mut decrypted);
        assert_eq!(decrypted, fixed_hex::<4>("8f711982"));
        Ok(())
    }

    #[test]
    fn empty_secret_vector_matches_independent_openssl_result() -> Result<(), Obfuscated2Error> {
        let init = fixed_hex::<64>(EMPTY_INIT);
        let mut random = SliceRandom::new(&init);
        let (mut client, header) = Obfuscated2::handshake(&mut random, [0xdd; 4], 2, &[])?;
        assert_eq!(header, fixed_hex::<64>(EMPTY_HEADER));
        let mut encrypted = *b"abcd";
        client.encrypt(&mut encrypted);
        assert_eq!(encrypted, fixed_hex::<4>("53cba24c"));
        let mut decrypted = *b"abcd";
        client.decrypt(&mut decrypted);
        assert_eq!(decrypted, fixed_hex::<4>("4eff8014"));
        Ok(())
    }

    #[test]
    fn gotd_one_character_header_vector() -> Result<(), Obfuscated2Error> {
        let init = [b'a'; 64];
        let secret = [0xaa; 16];
        let mut random = SliceRandom::new(&init);
        let (mut client, header) =
            Obfuscated2::handshake(&mut random, [0xdd; 4], 2, &secret)?;
        let mut expected_header = [b'a'; 64];
        expected_header[56..].copy_from_slice(&fixed_hex::<8>("ab4162424f66fddc"));
        assert_eq!(header, expected_header);
        let mut encrypted = *b"abcd";
        client.encrypt(&mut encrypted);
        assert_eq!(encrypted, fixed_hex::<4>("38589e09"));
        let mut decrypted = *b"abcd";
        client.decrypt(&mut decrypted);
        assert_eq!(decrypted, fixed_hex::<4>("14ba5d2f"));
        Ok(())
    }

    #[test]
    fn reserved_candidates_retry_without_state_advance() -> Result<(), Obfuscated2Error> {
        let mut bytes = [0_u8; 128];
        bytes[..64].fill(0xef);
        for (index, byte) in bytes[64..].iter_mut().enumerate() {
            *byte = index as u8;
        }
        let mut random = SliceRandom::new(&bytes);
        let (mut client, header) = Obfuscated2::handshake(&mut random, [0xdd; 4], 2, &[])?;
        assert_eq!(random.calls, 2);
        assert_eq!(header, fixed_hex::<64>(EMPTY_HEADER));
        let mut encrypted = *b"abcd";
        client.encrypt(&mut encrypted);
        assert_eq!(encrypted, fixed_hex::<4>("53cba24c"));
        Ok(())
    }

    #[test]
    fn reserved_prefix_table_and_zero_second_word_fail_closed() {
        for word in RESERVED_FIRST_WORDS {
            let mut candidate = [1_u8; 64];
            candidate[..4].copy_from_slice(&word.to_le_bytes());
            candidate[4..8].copy_from_slice(&1_u32.to_le_bytes());
            assert!(forbidden_init(&candidate), "reserved word {word:#x}");
        }
        let mut abridged = [1_u8; 64];
        abridged[0] = 0xef;
        assert!(forbidden_init(&abridged));
        let mut zero_second = [1_u8; 64];
        zero_second[4..8].fill(0);
        assert!(forbidden_init(&zero_second));
        let mut valid = [1_u8; 64];
        valid[4..8].copy_from_slice(&1_u32.to_le_bytes());
        assert!(!forbidden_init(&valid));
    }

    #[test]
    fn fragmented_transforms_match_whole_transforms() -> Result<(), Obfuscated2Error> {
        let init = fixed_hex::<64>(GOTD_INIT);
        let secret = fixed_hex::<16>(GOTD_SECRET);
        let mut first_random = SliceRandom::new(&init);
        let (mut whole, _) = Obfuscated2::handshake(&mut first_random, [0xdd; 4], 2, &secret)?;
        let mut second_random = SliceRandom::new(&init);
        let (mut chunked, _) =
            Obfuscated2::handshake(&mut second_random, [0xdd; 4], 2, &secret)?;

        let mut whole_bytes = [0_u8; 37];
        for (index, byte) in whole_bytes.iter_mut().enumerate() {
            *byte = (index * 7 + 3) as u8;
        }
        let mut chunked_bytes = whole_bytes;
        whole.encrypt(&mut whole_bytes);
        for chunk in chunked_bytes.chunks_mut(3) {
            chunked.encrypt(chunk);
        }
        assert_eq!(whole_bytes, chunked_bytes);

        let mut whole_plain = [0_u8; 37];
        for (index, byte) in whole_plain.iter_mut().enumerate() {
            *byte = (index * 11 + 5) as u8;
        }
        let mut chunked_plain = whole_plain;
        whole.decrypt(&mut whole_plain);
        for chunk in chunked_plain.chunks_mut(5) {
            chunked.decrypt(chunk);
        }
        assert_eq!(whole_plain, chunked_plain);
        Ok(())
    }

    #[test]
    fn accept_supports_deterministic_mock_server_exchange() -> Result<(), Obfuscated2Error> {
        let init = fixed_hex::<64>(GOTD_INIT);
        let secret = fixed_hex::<16>(GOTD_SECRET);
        let mut random = SliceRandom::new(&init);
        let (mut client, header) =
            Obfuscated2::handshake(&mut random, [0xdd; 4], 2, &secret)?;
        let (mut server, metadata) = Obfuscated2::accept(&header, &secret, [0xdd; 4])?;
        assert_eq!(metadata.protocol, [0xdd; 4]);
        assert_eq!(metadata.dc, 2);

        let mut client_ciphertext = *b"abcd";
        client.encrypt(&mut client_ciphertext);
        assert_eq!(client_ciphertext, fixed_hex::<4>("ca7a8226"));
        let mut server_plaintext = client_ciphertext;
        server.decrypt(&mut server_plaintext);
        assert_eq!(server_plaintext, *b"abcd");

        let mut server_ciphertext = *b"wxyz";
        server.encrypt(&mut server_ciphertext);
        assert_eq!(server_ciphertext, fixed_hex::<4>("996b039c"));
        let mut client_plaintext = server_ciphertext;
        client.decrypt(&mut client_plaintext);
        assert_eq!(client_plaintext, *b"wxyz");
        Ok(())
    }

    #[test]
    fn invalid_inputs_and_rng_failures_are_typed() {
        let init = fixed_hex::<64>(EMPTY_INIT);
        let mut random = SliceRandom::new(&init);
        assert_eq!(
            Obfuscated2::handshake(&mut random, [0xdd; 4], 2, &[0_u8; 15]).err(),
            Some(Obfuscated2Error::InvalidSecretLength)
        );
        assert_eq!(random.calls, 0, "invalid secret must not consume RNG");

        let mut random = SliceRandom::new(&init);
        assert_eq!(
            Obfuscated2::handshake(&mut random, [0xdd; 4], 2, &[0xee; 18]).err(),
            Some(Obfuscated2Error::FakeTlsUnsupported)
        );
        assert_eq!(random.calls, 0);

        let mut random = SliceRandom::new(&init);
        assert_eq!(
            Obfuscated2::handshake(&mut random, [0xdd; 4], 2, &[0_u8; 17]).err(),
            Some(Obfuscated2Error::InvalidSecretLength)
        );
        assert_eq!(random.calls, 0);

        assert_eq!(
            Obfuscated2::handshake(&mut FailingRandom, [0xdd; 4], 2, &[]).err(),
            Some(Obfuscated2Error::RandomSourceFailed)
        );
        assert_eq!(
            Obfuscated2::handshake(&mut RepeatingForbidden, [0xdd; 4], 2, &[]).err(),
            Some(Obfuscated2Error::HeaderRetryExhausted)
        );
        assert_eq!(
            Obfuscated2::accept(&[0_u8; 63], &[], [0xdd; 4]).err(),
            Some(Obfuscated2Error::InvalidHeaderLength)
        );
    }

    #[test]
    fn accept_rejects_unexpected_protocol() -> Result<(), Obfuscated2Error> {
        let init = fixed_hex::<64>(GOTD_INIT);
        let secret = fixed_hex::<16>(GOTD_SECRET);
        let mut random = SliceRandom::new(&init);
        let (_, header) = Obfuscated2::handshake(&mut random, [0xdd; 4], 2, &secret)?;
        assert_eq!(
            Obfuscated2::accept(&header, &secret, [0xee; 4]).err(),
            Some(Obfuscated2Error::ProtocolMismatch)
        );
        Ok(())
    }
}
