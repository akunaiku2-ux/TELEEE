#![forbid(unsafe_code)]

//! Bounded Sans-I/O codecs and derivation helpers for the authorization-key
//! handshake.
//!
//! The codec half encodes `req_pq_multi` and decodes one complete `resPQ`
//! without opening a socket, generating nonces, or performing DH. The caller
//! supplies CSPRNG nonce bytes and must correlate both nonces with its handshake
//! state before using the response. The decoder borrows `pq` and the fingerprint
//! vector instead of allocating from attacker-controlled input. The separate
//! `pq` module provides bounded Pollard-rho/Brent factorization, and `rsa_pad`
//! provides pinned public-key parsing plus the bounded Telegram RSA_PAD gate.
//! The derivation half handles fixed-width auth-key hashes, nonce hashes, the
//! initial server salt, and temporary AES key/IV KDF; it does not implement a
//! complete handshake state machine or perform network I/O.
//!
//! Pinned public keys and their signed fingerprints come from
//! `schemas/PROVENANCE.md`; they are public key material, not private keys or a
//! live Test DC result. Selection is profile-aware and fails closed when the
//! expected fingerprint is absent, duplicated, or accompanied by the opposite
//! pinned profile.

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;

use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

use stg_tl::{Reader, TL_VECTOR_CONSTRUCTOR_ID, TlError, Writer};

use crate::mtproto::MAX_MESSAGE_BODY_BYTES;
use crate::pq::{FactorizationLimits, PqError, PqFactors};
use crate::rsa_pad::{RsaPadError, RsaPublicKey};

pub const REQ_PQ_MULTI_CONSTRUCTOR_ID: u32 = 0xbe7e_8ef1;
pub const RES_PQ_CONSTRUCTOR_ID: u32 = 0x0516_2463;
pub const PQ_BYTES: usize = 8;
pub const MAX_SERVER_PUBLIC_KEY_FINGERPRINTS: usize = 64;
pub const AUTH_KEY_BYTES: usize = 256;
pub const AUTH_KEY_ID_BYTES: usize = 8;
pub const AUTH_KEY_AUX_HASH_BYTES: usize = 8;
pub const NEW_NONCE_BYTES: usize = 32;
pub const SERVER_NONCE_BYTES: usize = 16;
pub const NEW_NONCE_HASH_BYTES: usize = 16;
pub const TEMP_AES_KEY_BYTES: usize = 32;
pub const TEMP_AES_IV_BYTES: usize = 32;

pub const PRODUCTION_RSA_FINGERPRINT: i64 = -3_414_540_481_677_951_611;
pub const TEST_RSA_FINGERPRINT: i64 = -5_595_554_452_916_591_101;

const FINGERPRINT_BYTES: usize = 8;
const PRODUCTION_RSA_PEM: &str = include_str!("../../../schemas/telegram_production_rsa.pem");
const TEST_RSA_PEM: &str = include_str!("../../../schemas/telegram_test_rsa.pem");

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthKeyError {
    Tl(TlError),
    InvalidConstructor { expected: u32, actual: u32 },
    InvalidBody,
    BodyTooLarge,
    InvalidPqLength,
    TooManyFingerprints,
    EmptyFingerprintList,
    UnknownFingerprint,
    AmbiguousFingerprint,
    ProfileMismatch,
    InvalidNonceHashTag,
}

impl fmt::Display for AuthKeyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tl(error) => write!(formatter, "TL error: {error}"),
            Self::InvalidConstructor { expected, actual } => write!(
                formatter,
                "unexpected auth-key constructor: expected {expected:#010x}, got {actual:#010x}"
            ),
            Self::InvalidBody => formatter.write_str("invalid or misaligned auth-key body"),
            Self::BodyTooLarge => formatter.write_str("auth-key body exceeds its local limit"),
            Self::InvalidPqLength => formatter.write_str("pq must be exactly 64 bits"),
            Self::TooManyFingerprints => {
                formatter.write_str("server public-key fingerprint vector exceeds its local bound")
            }
            Self::EmptyFingerprintList => {
                formatter.write_str("server public-key fingerprint vector is empty")
            }
            Self::UnknownFingerprint => {
                formatter.write_str("no pinned RSA key matches the requested profile")
            }
            Self::AmbiguousFingerprint => {
                formatter.write_str("the expected pinned RSA fingerprint is duplicated")
            }
            Self::ProfileMismatch => {
                formatter.write_str("response contains the opposite pinned RSA profile")
            }
            Self::InvalidNonceHashTag => {
                formatter.write_str("new_nonce_hash tag must be 1, 2, or 3")
            }
        }
    }
}

impl From<TlError> for AuthKeyError {
    fn from(error: TlError) -> Self {
        Self::Tl(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RsaKeyProfile {
    Production,
    Test,
}

/// One pinned public key. The PEM is public, but debug output still redacts it
/// so logs cannot accidentally become a key-catalog dump.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct PinnedRsaKey {
    profile: RsaKeyProfile,
    fingerprint: i64,
    pem: &'static str,
}

impl PinnedRsaKey {
    pub const fn profile(self) -> RsaKeyProfile {
        self.profile
    }

    pub const fn fingerprint(self) -> i64 {
        self.fingerprint
    }

    pub const fn pem(self) -> &'static str {
        self.pem
    }

    /// Parses and validates this pinned public key, including its exact
    /// MTProto fingerprint and the Telegram 2048-bit/exponent-65537 policy.
    pub fn parse_pinned(self) -> Result<RsaPublicKey, RsaPadError> {
        let key = RsaPublicKey::from_pem(self.pem)?;
        if key.fingerprint()? != self.fingerprint {
            return Err(RsaPadError::FingerprintMismatch);
        }
        key.validate_telegram()?;
        Ok(key)
    }
}

impl fmt::Debug for PinnedRsaKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PinnedRsaKey")
            .field("profile", &self.profile)
            .field("fingerprint", &self.fingerprint)
            .field("pem", &"<redacted>")
            .finish()
    }
}

pub const fn pinned_rsa_key(profile: RsaKeyProfile) -> PinnedRsaKey {
    match profile {
        RsaKeyProfile::Production => PinnedRsaKey {
            profile,
            fingerprint: PRODUCTION_RSA_FINGERPRINT,
            pem: PRODUCTION_RSA_PEM,
        },
        RsaKeyProfile::Test => PinnedRsaKey {
            profile,
            fingerprint: TEST_RSA_FINGERPRINT,
            pem: TEST_RSA_PEM,
        },
    }
}

/// Borrowed iterator over the signed little-endian `long` fingerprint values.
pub struct FingerprintIter<'a> {
    remaining: &'a [u8],
}

impl Iterator for FingerprintIter<'_> {
    type Item = i64;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining.len() < FINGERPRINT_BYTES {
            self.remaining = &[];
            return None;
        }
        let mut bytes = [0_u8; FINGERPRINT_BYTES];
        bytes.copy_from_slice(&self.remaining[..FINGERPRINT_BYTES]);
        self.remaining = &self.remaining[FINGERPRINT_BYTES..];
        Some(i64::from_le_bytes(bytes))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.remaining.len() / FINGERPRINT_BYTES;
        (len, Some(len))
    }
}

impl ExactSizeIterator for FingerprintIter<'_> {}

/// A decoded `resPQ`. Nonce correlation and RSA key use remain caller gates.
pub struct ResPq<'a> {
    nonce: [u8; 16],
    server_nonce: [u8; 16],
    pq: &'a [u8],
    fingerprint_bytes: &'a [u8],
}

impl<'a> ResPq<'a> {
    pub const fn nonce(&self) -> &[u8; 16] {
        &self.nonce
    }

    pub const fn server_nonce(&self) -> &[u8; 16] {
        &self.server_nonce
    }

    pub const fn pq(&self) -> &'a [u8] {
        self.pq
    }

    /// Decodes the unsigned big-endian `pq` byte string as a 64-bit integer.
    /// TL `pq`, `p`, and `q` are big-endian byte strings; the nonces and TL
    /// integer fields remain little-endian.
    pub fn pq_u64(&self) -> u64 {
        let mut bytes = [0_u8; PQ_BYTES];
        bytes.copy_from_slice(self.pq);
        u64::from_be_bytes(bytes)
    }

    /// Factors this response's `pq` with the deterministic default seed
    /// schedule. The result is validated for distinct prime factors, `p < q`,
    /// and the exact original product; no RSA/DH operation is performed.
    pub fn factor_pq(&self, limits: FactorizationLimits) -> Result<PqFactors, PqError> {
        crate::pq::factor_pq(self.pq_u64(), limits)
    }

    /// Factors this response's `pq` with a caller-supplied initial seed. The
    /// seed is reproducibility input, not a claim of CSPRNG quality.
    pub fn factor_pq_with_seed(
        &self,
        seed: u64,
        limits: FactorizationLimits,
    ) -> Result<PqFactors, PqError> {
        crate::pq::factor_pq_with_seed(self.pq_u64(), seed, limits)
    }

    pub fn matches_request_nonce(&self, nonce: &[u8; 16]) -> bool {
        self.nonce == *nonce
    }

    pub fn fingerprint_count(&self) -> usize {
        self.fingerprint_bytes.len() / FINGERPRINT_BYTES
    }

    pub fn fingerprints(&self) -> FingerprintIter<'a> {
        FingerprintIter {
            remaining: self.fingerprint_bytes,
        }
    }

    /// Selects only the caller-requested pinned profile. Unknown rotation
    /// fingerprints are ignored when the expected key is present exactly once.
    pub fn select_pinned_key(&self, profile: RsaKeyProfile) -> Result<PinnedRsaKey, AuthKeyError> {
        let expected = pinned_rsa_key(profile);
        let opposite = pinned_rsa_key(match profile {
            RsaKeyProfile::Production => RsaKeyProfile::Test,
            RsaKeyProfile::Test => RsaKeyProfile::Production,
        });
        let mut matches = 0_usize;
        let mut opposite_present = false;
        for fingerprint in self.fingerprints() {
            if fingerprint == expected.fingerprint {
                matches += 1;
            }
            if fingerprint == opposite.fingerprint {
                opposite_present = true;
            }
        }
        if opposite_present {
            return Err(AuthKeyError::ProfileMismatch);
        }
        if matches == 0 {
            return Err(AuthKeyError::UnknownFingerprint);
        }
        if matches != 1 {
            return Err(AuthKeyError::AmbiguousFingerprint);
        }
        Ok(expected)
    }
}

impl fmt::Debug for ResPq<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ResPq")
            .field("nonce", &"<redacted>")
            .field("server_nonce", &"<redacted>")
            .field("pq_bytes", &self.pq.len())
            .field("fingerprint_count", &self.fingerprint_count())
            .finish()
    }
}

/// Encodes one complete `req_pq_multi#be7e8ef1 nonce:int128` request.
/// The caller remains responsible for CSPRNG nonce generation and zeroization.
pub fn encode_req_pq_multi(nonce: &[u8; 16]) -> Result<Vec<u8>, AuthKeyError> {
    let mut writer = Writer::with_limit(MAX_MESSAGE_BODY_BYTES);
    writer.write_u32(REQ_PQ_MULTI_CONSTRUCTOR_ID)?;
    writer.write_int128(nonce)?;
    Ok(writer.into_inner())
}

/// Decodes exactly one complete `resPQ#05162463`, including its boxed
/// `Vector<long>` and zero padding. No bytes are allocated from the input.
pub fn decode_res_pq(input: &[u8]) -> Result<ResPq<'_>, AuthKeyError> {
    if input.len() > MAX_MESSAGE_BODY_BYTES {
        return Err(AuthKeyError::BodyTooLarge);
    }
    if input.len() < 4 || input.len() % 4 != 0 {
        return Err(AuthKeyError::InvalidBody);
    }
    let mut reader = Reader::with_limits(input, MAX_MESSAGE_BODY_BYTES, 64);
    let actual = reader.read_u32()?;
    if actual != RES_PQ_CONSTRUCTOR_ID {
        return Err(AuthKeyError::InvalidConstructor {
            expected: RES_PQ_CONSTRUCTOR_ID,
            actual,
        });
    }
    let nonce = reader.read_int128()?;
    let server_nonce = reader.read_int128()?;
    let pq = reader.read_bytes()?;
    if pq.len() != PQ_BYTES {
        return Err(AuthKeyError::InvalidPqLength);
    }
    let vector = reader.read_u32()?;
    if vector != TL_VECTOR_CONSTRUCTOR_ID {
        return Err(AuthKeyError::InvalidConstructor {
            expected: TL_VECTOR_CONSTRUCTOR_ID,
            actual: vector,
        });
    }
    let count = reader.read_vector_length()?;
    if count == 0 {
        return Err(AuthKeyError::EmptyFingerprintList);
    }
    if count > MAX_SERVER_PUBLIC_KEY_FINGERPRINTS {
        return Err(AuthKeyError::TooManyFingerprints);
    }
    let fingerprint_bytes = count
        .checked_mul(FINGERPRINT_BYTES)
        .ok_or(AuthKeyError::InvalidBody)?;
    if fingerprint_bytes > reader.remaining() {
        return Err(TlError::UnexpectedEof.into());
    }
    let fingerprint_bytes = reader.read_raw(fingerprint_bytes)?;
    reader.finish()?;
    Ok(ResPq {
        nonce,
        server_nonce,
        pq,
        fingerprint_bytes,
    })
}

/// Returns the wire-format `auth_key_id`: the final eight bytes of SHA-1 over
/// the fixed-width, big-endian 256-byte authorization key. SHA-1 is required by
/// MTProto for this identifier; it is not used as a new password primitive.
pub fn auth_key_id(value: &[u8; AUTH_KEY_BYTES]) -> [u8; AUTH_KEY_ID_BYTES] {
    let digest = Zeroizing::new(crate::rsa_pad::sha1(value));
    let mut id = [0_u8; AUTH_KEY_ID_BYTES];
    id.copy_from_slice(&digest[12..20]);
    id
}

/// Returns `auth_key_aux_hash`: the first eight bytes of SHA-1 over the same
/// fixed-width authorization key. This is distinct from `auth_key_id`.
pub fn auth_key_aux_hash(value: &[u8; AUTH_KEY_BYTES]) -> [u8; AUTH_KEY_AUX_HASH_BYTES] {
    let digest = Zeroizing::new(crate::rsa_pad::sha1(value));
    let mut aux_hash = [0_u8; AUTH_KEY_AUX_HASH_BYTES];
    aux_hash.copy_from_slice(&digest[..8]);
    aux_hash
}

/// Computes one of Telegram's `new_nonce_hash1`, `new_nonce_hash2`, or
/// `new_nonce_hash3` values. The nonce is hashed at its full 32-byte width,
/// including leading zero bytes; no integer conversion strips them.
pub fn new_nonce_hash(
    new_nonce: &[u8; NEW_NONCE_BYTES],
    tag: u8,
    aux_hash: &[u8; AUTH_KEY_AUX_HASH_BYTES],
) -> Result<[u8; NEW_NONCE_HASH_BYTES], AuthKeyError> {
    if !(1..=3).contains(&tag) {
        return Err(AuthKeyError::InvalidNonceHashTag);
    }
    let mut input = [0_u8; NEW_NONCE_BYTES + 1 + AUTH_KEY_AUX_HASH_BYTES];
    input[..NEW_NONCE_BYTES].copy_from_slice(new_nonce);
    input[NEW_NONCE_BYTES] = tag;
    input[NEW_NONCE_BYTES + 1..].copy_from_slice(aux_hash);
    let digest = Zeroizing::new(crate::rsa_pad::sha1(&input));
    input.zeroize();
    let mut output = [0_u8; NEW_NONCE_HASH_BYTES];
    output.copy_from_slice(&digest[4..20]);
    Ok(output)
}

/// Verifies a received nonce hash without a short-circuiting byte comparison.
pub fn verify_new_nonce_hash(
    new_nonce: &[u8; NEW_NONCE_BYTES],
    tag: u8,
    aux_hash: &[u8; AUTH_KEY_AUX_HASH_BYTES],
    supplied: &[u8; NEW_NONCE_HASH_BYTES],
) -> Result<bool, AuthKeyError> {
    let expected = new_nonce_hash(new_nonce, tag, aux_hash)?;
    Ok(bool::from(expected.as_slice().ct_eq(supplied.as_slice())))
}

/// Initial server salt: XOR of the first eight bytes of `new_nonce` and
/// `server_nonce`, in wire byte order.
pub fn initial_server_salt(
    new_nonce: &[u8; NEW_NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
) -> [u8; AUTH_KEY_ID_BYTES] {
    let mut salt = [0_u8; AUTH_KEY_ID_BYTES];
    for index in 0..AUTH_KEY_ID_BYTES {
        salt[index] = new_nonce[index] ^ server_nonce[index];
    }
    salt
}

/// Temporary AES-256-IGE key and IV derived during the DH handshake. Both
/// values are secret temporary material and are zeroized on drop.
pub struct TemporaryAesKeys {
    key: [u8; TEMP_AES_KEY_BYTES],
    iv: [u8; TEMP_AES_IV_BYTES],
}

impl TemporaryAesKeys {
    pub fn key(&self) -> &[u8; TEMP_AES_KEY_BYTES] {
        &self.key
    }

    pub fn iv(&self) -> &[u8; TEMP_AES_IV_BYTES] {
        &self.iv
    }
}

impl fmt::Debug for TemporaryAesKeys {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TemporaryAesKeys(REDACTED)")
    }
}

impl Drop for TemporaryAesKeys {
    fn drop(&mut self) {
        self.key.zeroize();
        self.iv.zeroize();
    }
}

/// Derives `tmp_aes_key` and `tmp_aes_iv` from fixed-width `new_nonce` and
/// `server_nonce` values. In particular, leading zero bytes are preserved in
/// every SHA-1 input and in the final four IV bytes. This is only the KDF; it
/// does not decrypt `server_DH_params_ok` or mutate handshake state.
pub fn derive_temporary_aes_keys(
    new_nonce: &[u8; NEW_NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
) -> TemporaryAesKeys {
    let mut new_server = [0_u8; NEW_NONCE_BYTES + SERVER_NONCE_BYTES];
    new_server[..NEW_NONCE_BYTES].copy_from_slice(new_nonce);
    new_server[NEW_NONCE_BYTES..].copy_from_slice(server_nonce);
    let first = Zeroizing::new(crate::rsa_pad::sha1(&new_server));
    new_server.zeroize();

    let mut server_new = [0_u8; NEW_NONCE_BYTES + SERVER_NONCE_BYTES];
    server_new[..SERVER_NONCE_BYTES].copy_from_slice(server_nonce);
    server_new[SERVER_NONCE_BYTES..].copy_from_slice(new_nonce);
    let second = Zeroizing::new(crate::rsa_pad::sha1(&server_new));
    server_new.zeroize();

    let mut new_new = [0_u8; NEW_NONCE_BYTES * 2];
    new_new[..NEW_NONCE_BYTES].copy_from_slice(new_nonce);
    new_new[NEW_NONCE_BYTES..].copy_from_slice(new_nonce);
    let third = Zeroizing::new(crate::rsa_pad::sha1(&new_new));
    new_new.zeroize();

    let mut key = [0_u8; TEMP_AES_KEY_BYTES];
    key[..20].copy_from_slice(&first[..]);
    key[20..].copy_from_slice(&second[..12]);
    let mut iv = [0_u8; TEMP_AES_IV_BYTES];
    iv[..8].copy_from_slice(&second[12..20]);
    iv[8..28].copy_from_slice(&third[..]);
    iv[28..].copy_from_slice(&new_nonce[..4]);
    TemporaryAesKeys { key, iv }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{format, vec, vec::Vec};
    use sha2::{Digest, Sha256};

    const NONCE: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    const SERVER_NONCE: [u8; 16] = [
        16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    ];
    const PQ: [u8; PQ_BYTES] = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];
    const OFFICIAL_PQ: u64 = 0x17ed_4894_1a08_f981;
    const OFFICIAL_P: u64 = 0x494c_553b;
    const OFFICIAL_Q: u64 = 0x5391_1073;
    const UNKNOWN_FINGERPRINT: i64 = 0x1122_3344_5566_7788;

    fn res_pq_bytes(pq: &[u8], fingerprints: &[i64]) -> Vec<u8> {
        let mut writer = Writer::with_limit(MAX_MESSAGE_BODY_BYTES);
        writer.write_u32(RES_PQ_CONSTRUCTOR_ID).unwrap();
        writer.write_int128(&NONCE).unwrap();
        writer.write_int128(&SERVER_NONCE).unwrap();
        writer.write_bytes(pq).unwrap();
        writer.write_u32(TL_VECTOR_CONSTRUCTOR_ID).unwrap();
        writer.write_vector_length(fingerprints.len()).unwrap();
        for fingerprint in fingerprints {
            writer.write_i64(*fingerprint).unwrap();
        }
        writer.into_inner()
    }

    #[test]
    fn request_matches_independent_golden_vector() {
        let encoded = encode_req_pq_multi(&NONCE).unwrap();
        assert_eq!(
            encoded.as_slice(),
            include_bytes!("../tests/fixtures/req-pq-multi.bin").as_slice()
        );
    }

    #[test]
    fn pq_bytes_are_big_endian_and_factor_the_official_vector() {
        let decoded =
            decode_res_pq(include_bytes!("../tests/fixtures/res-pq-official.bin")).unwrap();
        assert_eq!(decoded.pq_u64(), OFFICIAL_PQ);
        let factors = decoded.factor_pq(FactorizationLimits::default()).unwrap();
        assert_eq!(factors.p(), OFFICIAL_P);
        assert_eq!(factors.q(), OFFICIAL_Q);
        assert_eq!(factors.product(), OFFICIAL_PQ);
    }

    #[test]
    fn production_response_decodes_and_selects_only_its_profile() {
        let decoded =
            decode_res_pq(include_bytes!("../tests/fixtures/res-pq-production.bin")).unwrap();
        assert_eq!(decoded.nonce(), &NONCE);
        assert_eq!(decoded.server_nonce(), &SERVER_NONCE);
        assert_eq!(decoded.pq(), PQ.as_slice());
        assert!(decoded.matches_request_nonce(&NONCE));
        assert!(!decoded.matches_request_nonce(&SERVER_NONCE));
        assert_eq!(decoded.fingerprint_count(), 2);
        assert_eq!(
            decoded.fingerprints().collect::<Vec<_>>(),
            vec![PRODUCTION_RSA_FINGERPRINT, UNKNOWN_FINGERPRINT]
        );
        assert_eq!(
            decoded
                .select_pinned_key(RsaKeyProfile::Production)
                .unwrap(),
            pinned_rsa_key(RsaKeyProfile::Production)
        );
        assert!(matches!(
            decoded.select_pinned_key(RsaKeyProfile::Test),
            Err(AuthKeyError::ProfileMismatch)
        ));
    }

    #[test]
    fn test_response_decodes_and_selects_test_key() {
        let decoded = decode_res_pq(include_bytes!("../tests/fixtures/res-pq-test.bin")).unwrap();
        assert_eq!(
            decoded.fingerprints().collect::<Vec<_>>(),
            vec![TEST_RSA_FINGERPRINT, UNKNOWN_FINGERPRINT]
        );
        let key = decoded.select_pinned_key(RsaKeyProfile::Test).unwrap();
        assert_eq!(key.profile(), RsaKeyProfile::Test);
        assert_eq!(key.fingerprint(), TEST_RSA_FINGERPRINT);
        assert!(key.pem().contains("BEGIN RSA PUBLIC KEY"));
        assert!(matches!(
            decoded.select_pinned_key(RsaKeyProfile::Production),
            Err(AuthKeyError::ProfileMismatch)
        ));
    }

    #[test]
    fn selection_rejects_unknown_duplicate_and_opposite_profiles() {
        let unknown_bytes = res_pq_bytes(&PQ, &[UNKNOWN_FINGERPRINT]);
        let unknown = decode_res_pq(&unknown_bytes).unwrap();
        assert!(matches!(
            unknown.select_pinned_key(RsaKeyProfile::Production),
            Err(AuthKeyError::UnknownFingerprint)
        ));

        let duplicate_bytes = res_pq_bytes(
            &PQ,
            &[PRODUCTION_RSA_FINGERPRINT, PRODUCTION_RSA_FINGERPRINT],
        );
        let duplicate = decode_res_pq(&duplicate_bytes).unwrap();
        assert!(matches!(
            duplicate.select_pinned_key(RsaKeyProfile::Production),
            Err(AuthKeyError::AmbiguousFingerprint)
        ));

        let opposite_bytes = res_pq_bytes(&PQ, &[PRODUCTION_RSA_FINGERPRINT, TEST_RSA_FINGERPRINT]);
        let opposite = decode_res_pq(&opposite_bytes).unwrap();
        assert!(matches!(
            opposite.select_pinned_key(RsaKeyProfile::Production),
            Err(AuthKeyError::ProfileMismatch)
        ));
        assert!(matches!(
            opposite.select_pinned_key(RsaKeyProfile::Test),
            Err(AuthKeyError::ProfileMismatch)
        ));
    }

    #[test]
    fn malformed_constructors_padding_counts_and_trailing_data_fail_closed() {
        let request = encode_req_pq_multi(&NONCE).unwrap();
        assert!(matches!(
            decode_res_pq(&request),
            Err(AuthKeyError::InvalidConstructor { .. })
        ));

        let mut trailing = res_pq_bytes(&PQ, &[PRODUCTION_RSA_FINGERPRINT]);
        trailing.extend_from_slice(&[0; 4]);
        assert!(matches!(
            decode_res_pq(&trailing),
            Err(AuthKeyError::Tl(TlError::TrailingBytes))
        ));

        let mut padding = res_pq_bytes(&PQ, &[PRODUCTION_RSA_FINGERPRINT]);
        // Constructor + nonces = 36; short bytes header = 1; pq = 8; padding = 3.
        padding[47] = 1;
        assert!(matches!(
            decode_res_pq(&padding),
            Err(AuthKeyError::Tl(TlError::NonZeroPadding))
        ));

        let wrong_pq = res_pq_bytes(&[0; PQ_BYTES - 1], &[PRODUCTION_RSA_FINGERPRINT]);
        assert!(matches!(
            decode_res_pq(&wrong_pq),
            Err(AuthKeyError::InvalidPqLength)
        ));

        let mut negative = res_pq_bytes(&PQ, &[PRODUCTION_RSA_FINGERPRINT]);
        negative[52..56].copy_from_slice(&(-1_i32).to_le_bytes());
        assert!(matches!(
            decode_res_pq(&negative),
            Err(AuthKeyError::Tl(TlError::NegativeVectorLength))
        ));

        let mut too_many = res_pq_bytes(&PQ, &[PRODUCTION_RSA_FINGERPRINT]);
        too_many[52..56].copy_from_slice(&(65_i32).to_le_bytes());
        assert!(matches!(
            decode_res_pq(&too_many),
            Err(AuthKeyError::TooManyFingerprints)
        ));

        let mut short_vector = res_pq_bytes(&PQ, &[PRODUCTION_RSA_FINGERPRINT]);
        short_vector[52..56].copy_from_slice(&2_i32.to_le_bytes());
        assert!(matches!(
            decode_res_pq(&short_vector),
            Err(AuthKeyError::Tl(TlError::UnexpectedEof))
        ));

        let empty = res_pq_bytes(&PQ, &[]);
        assert!(matches!(
            decode_res_pq(&empty),
            Err(AuthKeyError::EmptyFingerprintList)
        ));

        let valid = res_pq_bytes(&PQ, &[PRODUCTION_RSA_FINGERPRINT]);
        assert!(matches!(
            decode_res_pq(&valid[..valid.len() - 4]),
            Err(AuthKeyError::Tl(TlError::UnexpectedEof))
        ));
    }

    #[test]
    fn invalid_lengths_and_oversized_input_are_rejected() {
        assert!(matches!(decode_res_pq(&[]), Err(AuthKeyError::InvalidBody)));
        assert!(matches!(
            decode_res_pq(&[0; 3]),
            Err(AuthKeyError::InvalidBody)
        ));
        let oversized = vec![0; MAX_MESSAGE_BODY_BYTES + 1];
        assert!(matches!(
            decode_res_pq(&oversized),
            Err(AuthKeyError::BodyTooLarge)
        ));
    }

    #[test]
    fn pinned_pem_hashes_match_provenance() {
        let production = pinned_rsa_key(RsaKeyProfile::Production);
        assert_eq!(
            Sha256::digest(production.pem().as_bytes()).as_slice(),
            [
                0xc8, 0x1f, 0x97, 0x6f, 0x60, 0xa0, 0x29, 0x23, 0xe5, 0xc4, 0x05, 0xf6, 0x9a, 0x1c,
                0xf6, 0x5b, 0xde, 0x8c, 0x8d, 0xc8, 0xc8, 0xaf, 0xf1, 0x89, 0xf9, 0x2a, 0x45, 0x92,
                0x3f, 0xae, 0x73, 0x03,
            ]
            .as_slice()
        );
        let test = pinned_rsa_key(RsaKeyProfile::Test);
        assert_eq!(
            Sha256::digest(test.pem().as_bytes()).as_slice(),
            [
                0xf1, 0x0c, 0xc4, 0xbb, 0x47, 0x00, 0x74, 0x37, 0x97, 0x76, 0x0a, 0x4d, 0x6d, 0x14,
                0x63, 0x5e, 0xf6, 0x64, 0x73, 0x30, 0xbd, 0x3b, 0x1f, 0x1c, 0x0c, 0x91, 0x7c, 0xec,
                0x52, 0x50, 0xf3, 0xe4,
            ]
            .as_slice()
        );
    }

    #[test]
    fn debug_output_redacts_nonces_pq_and_pem() {
        let decoded =
            decode_res_pq(include_bytes!("../tests/fixtures/res-pq-production.bin")).unwrap();
        let rendered = format!("{decoded:?}");
        assert!(rendered.contains("redacted"));
        assert!(!rendered.contains(&format!("{NONCE:?}")));
        assert!(!rendered.contains(&format!("{SERVER_NONCE:?}")));

        let key = pinned_rsa_key(RsaKeyProfile::Production);
        let rendered = format!("{key:?}");
        assert!(rendered.contains("redacted"));
        assert!(!rendered.contains("BEGIN RSA PUBLIC KEY"));
    }

    fn hex(input: &str) -> Vec<u8> {
        fn digit(byte: u8) -> u8 {
            match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => panic!("invalid test hex"),
            }
        }
        input
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| (digit(pair[0]) << 4) | digit(pair[1]))
            .collect()
    }

    #[test]
    fn auth_key_hashes_match_independent_gotd_vector() {
        let value: [u8; AUTH_KEY_BYTES] = core::array::from_fn(|index| index as u8);
        assert_eq!(auth_key_id(&value), [50, 209, 88, 110, 164, 87, 223, 200]);
        assert_eq!(
            auth_key_aux_hash(&value),
            [73, 22, 214, 189, 183, 247, 142, 104]
        );
    }

    #[test]
    fn temporary_keys_match_gotd_and_preserve_leading_zeroes() {
        let new_nonce: [u8; NEW_NONCE_BYTES] =
            hex("311C85DB234AA2640AFC4A76A735CF5B1F0FD68BD17FA181E1229AD867CC024D")
                .try_into()
                .unwrap();
        let server_nonce: [u8; SERVER_NONCE_BYTES] =
            hex("A5CF4D33F4A11EA877BA4AA573907330").try_into().unwrap();
        let keys = derive_temporary_aes_keys(&new_nonce, &server_nonce);
        assert_eq!(
            keys.key().as_slice(),
            hex("F011280887C7BB01DF0FC4E17830E0B91FBB8BE4B2267CB985AE25F33B527253").as_slice()
        );
        assert_eq!(
            keys.iv().as_slice(),
            hex("3212D579EE35452ED23E0D0C92841AA7D31B2E9BDEF2151E80D15860311C85DB").as_slice()
        );

        let leading_new_nonce: [u8; NEW_NONCE_BYTES] =
            hex("000102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F")
                .try_into()
                .unwrap();
        let leading_server_nonce: [u8; SERVER_NONCE_BYTES] =
            hex("002122232425262728292A2B2C2D2E2F").try_into().unwrap();
        let leading = derive_temporary_aes_keys(&leading_new_nonce, &leading_server_nonce);
        assert_eq!(
            leading.key().as_slice(),
            hex("0A2D0F607499A866848E41798A34315E4922C39FE55C6CAF5BC322C4B8C08C6A").as_slice()
        );
        assert_eq!(
            leading.iv().as_slice(),
            hex("9CB702D4FD6E5D25E864070E166E6218F6783E8511471A5AB7802CF200010203").as_slice()
        );
        assert_eq!(&leading.iv()[28..], &leading_new_nonce[..4]);
        let rendered = format!("{keys:?}");
        assert!(rendered.contains("REDACTED"));
        assert!(!rendered.contains("F0112808"));
    }

    #[test]
    fn nonce_hash_verification_and_initial_salt_are_bounded() {
        let new_nonce: [u8; NEW_NONCE_BYTES] =
            hex("311C85DB234AA2640AFC4A76A735CF5B1F0FD68BD17FA181E1229AD867CC024D")
                .try_into()
                .unwrap();
        let server_nonce: [u8; SERVER_NONCE_BYTES] =
            hex("A5CF4D33F4A11EA877BA4AA573907330").try_into().unwrap();
        let aux_hash: [u8; AUTH_KEY_AUX_HASH_BYTES] = hex("02E23EBC3A797CF0").try_into().unwrap();
        let expected: [u8; NEW_NONCE_HASH_BYTES] =
            hex("CCEBC0217266E1EDEC7FB0A0EED6C220").try_into().unwrap();
        assert_eq!(new_nonce_hash(&new_nonce, 1, &aux_hash).unwrap(), expected);
        assert!(verify_new_nonce_hash(&new_nonce, 1, &aux_hash, &expected).unwrap());
        let retry: [u8; NEW_NONCE_HASH_BYTES] =
            hex("8626FAD50AC90E7CCFA66FC449CD28F3").try_into().unwrap();
        assert_eq!(new_nonce_hash(&new_nonce, 2, &aux_hash).unwrap(), retry);
        let fail: [u8; NEW_NONCE_HASH_BYTES] =
            hex("D1BBB5C0EF0EAEA6306233CA00FBC8C5").try_into().unwrap();
        assert_eq!(new_nonce_hash(&new_nonce, 3, &aux_hash).unwrap(), fail);
        let mut wrong = expected;
        wrong[0] ^= 1;
        assert!(!verify_new_nonce_hash(&new_nonce, 1, &aux_hash, &wrong).unwrap());
        assert!(matches!(
            new_nonce_hash(&new_nonce, 0, &aux_hash),
            Err(AuthKeyError::InvalidNonceHashTag)
        ));
        assert!(matches!(
            new_nonce_hash(&new_nonce, 4, &aux_hash),
            Err(AuthKeyError::InvalidNonceHashTag)
        ));
        assert_eq!(
            initial_server_salt(&new_nonce, &server_nonce).as_slice(),
            hex("94D3C8E8D7EBBCCC").as_slice()
        );

        let leading_new_nonce: [u8; NEW_NONCE_BYTES] =
            hex("000102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F")
                .try_into()
                .unwrap();
        let leading_server_nonce: [u8; SERVER_NONCE_BYTES] =
            hex("002122232425262728292A2B2C2D2E2F").try_into().unwrap();
        let leading_hash: [u8; NEW_NONCE_HASH_BYTES] =
            hex("5C682AE4690F2C20D0AD94EA7972852D").try_into().unwrap();
        assert_eq!(
            new_nonce_hash(&leading_new_nonce, 1, &aux_hash).unwrap(),
            leading_hash
        );
        assert!(verify_new_nonce_hash(&leading_new_nonce, 1, &aux_hash, &leading_hash).unwrap());
        assert_eq!(
            initial_server_salt(&leading_new_nonce, &leading_server_nonce).as_slice(),
            hex("0020202020202020").as_slice()
        );
    }
}
