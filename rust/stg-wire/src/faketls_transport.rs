#![forbid(unsafe_code)]

//! Sans-I/O FakeTLS and nested Obfuscated2 transport.
//!
//! This module implements the minimal ClientHello profile used by the pinned
//! gotd tests, ServerHello verification, FakeTLS payload records, and the
//! Obfuscated2 handshake nested inside FakeTLS. It deliberately performs no
//! DNS, socket, or live Test DC I/O. The caller supplies a CSPRNG, clock value,
//! parsed 16-byte MTProxy key, cloak host, protocol tag, and signed DC wire ID.
//!
//! The minimal profile is not a complete browser fingerprint. It contains a
//! TLS 1.3 cipher suite and SNI, and is intended for deterministic/mock-server
//! verification until a separately reviewed browser-compatible profile exists.

use alloc::vec::Vec;
use core::fmt;

use zeroize::{Zeroize, Zeroizing};

use crate::faketls::{
    CLIENT_RANDOM_BYTES, CLIENT_RANDOM_OFFSET, FakeTlsError, HANDSHAKE_TYPE_CLIENT_HELLO,
    MAX_FAKE_TLS_HANDSHAKE_RECORDS, MAX_SERVER_HELLO_PACKET_BYTES, MAX_TLS_RECORD_BYTES,
    MAX_TLS_RECORD_DATA_BYTES, TLS_RECORD_HEADER_BYTES, TlsRecordType, TlsVersion, decode_record,
    encode_record, hmac_sha256, validate_secret, verify_server_hello,
};
use crate::mtproxy::{MtProxySecret, SecretType};
use crate::obfuscated2::{Obfuscated2, Obfuscated2Error};
use crate::record::{RandomSource, RandomSourceError};

pub const MAX_CLOAK_HOST_BYTES: usize = 255;
/// A local bound on unread ciphertext. Callers must drain complete application
/// records with `decrypt_next` before feeding another large chunk.
pub const MAX_FAKE_TLS_BUFFER_BYTES: usize =
    MAX_TLS_RECORD_BYTES * (crate::faketls::MAX_FAKE_TLS_HANDSHAKE_RECORDS + 2);
const CLIENT_HELLO_FIXED_BODY_BYTES: usize = 75;
const CLIENT_HELLO_SNI_FIXED_BYTES: usize = 9;
const SERVER_NAME_LIST_FIXED_BYTES: usize = 3;
const SERVER_NAME_ENTRY_FIXED_BYTES: usize = 5;
const SESSION_ID_BYTES: usize = 32;
const TLS13_CIPHER_SUITE: [u8; 2] = [0x13, 0x01];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FakeTlsTransportError {
    FakeTls(FakeTlsError),
    Obfuscated2(Obfuscated2Error),
    RandomSourceFailed,
    InvalidSecretType,
    InvalidCloakHost,
    Failed,
    InputTooLarge,
    AllocationFailed,
}

impl fmt::Display for FakeTlsTransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FakeTls(error) => write!(f, "FakeTLS transport error: {error}"),
            Self::Obfuscated2(error) => write!(f, "Obfuscated2 transport error: {error}"),
            Self::RandomSourceFailed => f.write_str("injected random source failed"),
            Self::InvalidSecretType => {
                f.write_str("FakeTLS transport requires a parsed FakeTLS MTProxy secret")
            }
            Self::InvalidCloakHost => f.write_str("FakeTLS cloak host is not a valid DNS name"),
            Self::Failed => f.write_str("FakeTLS transport is poisoned after an error"),
            Self::InputTooLarge => f.write_str("FakeTLS input exceeds the buffered-input bound"),
            Self::AllocationFailed => f.write_str("FakeTLS transport allocation failed"),
        }
    }
}

impl From<FakeTlsError> for FakeTlsTransportError {
    fn from(error: FakeTlsError) -> Self {
        Self::FakeTls(error)
    }
}

impl From<Obfuscated2Error> for FakeTlsTransportError {
    fn from(error: Obfuscated2Error) -> Self {
        Self::Obfuscated2(error)
    }
}

impl From<RandomSourceError> for FakeTlsTransportError {
    fn from(_error: RandomSourceError) -> Self {
        Self::RandomSourceFailed
    }
}

fn zeroizing_copy(input: &[u8]) -> Result<Zeroizing<Vec<u8>>, FakeTlsTransportError> {
    let mut output = Vec::new();
    output
        .try_reserve_exact(input.len())
        .map_err(|_| FakeTlsTransportError::AllocationFailed)?;
    output.extend_from_slice(input);
    Ok(Zeroizing::new(output))
}

fn owned_copy(input: &[u8]) -> Result<Vec<u8>, FakeTlsTransportError> {
    let mut output = Vec::new();
    output
        .try_reserve_exact(input.len())
        .map_err(|_| FakeTlsTransportError::AllocationFailed)?;
    output.extend_from_slice(input);
    Ok(output)
}

fn valid_cloak_host(host: &str) -> bool {
    let bytes = host.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_CLOAK_HOST_BYTES || !host.is_ascii() {
        return false;
    }
    let labels = bytes.split(|byte| *byte == b'.');
    let mut label_count = 0;
    for label in labels {
        label_count += 1;
        if label.is_empty()
            || label.len() > 63
            || label.first() == Some(&b'-')
            || label.last() == Some(&b'-')
            || !label
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
        {
            return false;
        }
    }
    label_count > 0 && !host.ends_with('.')
}

fn push_u16(output: &mut Vec<u8>, value: usize) -> Result<(), FakeTlsTransportError> {
    let value = u16::try_from(value).map_err(|_| FakeTlsTransportError::InvalidCloakHost)?;
    output.extend_from_slice(&value.to_be_bytes());
    Ok(())
}

fn parsed_fake_tls_parts(secret: &MtProxySecret) -> Result<(&[u8], &str), FakeTlsTransportError> {
    if secret.kind() != SecretType::FakeTls {
        return Err(FakeTlsTransportError::InvalidSecretType);
    }
    let host = secret
        .cloak_host()
        .ok_or(FakeTlsTransportError::InvalidCloakHost)?;
    Ok((secret.key(), host))
}

/// Builds the minimal reference ClientHello and returns `(record, client_random)`.
///
/// The session ID is filled from the injected CSPRNG. The ClientRandom starts
/// zeroed for the HMAC, then receives the 32-byte digest with its final four
/// bytes XORed with `now_unix`, exactly as in the pinned gotd implementation.
pub fn generate_client_hello<R: RandomSource + ?Sized>(
    random: &mut R,
    cloak_host: &str,
    secret: &[u8],
    now_unix: u32,
) -> Result<(Vec<u8>, [u8; CLIENT_RANDOM_BYTES]), FakeTlsTransportError> {
    validate_secret(secret)?;
    if !valid_cloak_host(cloak_host) {
        return Err(FakeTlsTransportError::InvalidCloakHost);
    }
    let host = cloak_host.as_bytes();
    let sni_list_len = SERVER_NAME_LIST_FIXED_BYTES
        .checked_add(host.len())
        .ok_or(FakeTlsTransportError::InvalidCloakHost)?;
    let sni_entry_len = SERVER_NAME_ENTRY_FIXED_BYTES
        .checked_add(host.len())
        .ok_or(FakeTlsTransportError::InvalidCloakHost)?;
    let extension_len = CLIENT_HELLO_SNI_FIXED_BYTES
        .checked_add(host.len())
        .ok_or(FakeTlsTransportError::InvalidCloakHost)?;
    let body_len = CLIENT_HELLO_FIXED_BODY_BYTES
        .checked_add(extension_len)
        .ok_or(FakeTlsTransportError::InvalidCloakHost)?;
    let handshake_len = 4_usize
        .checked_add(body_len)
        .ok_or(FakeTlsTransportError::InvalidCloakHost)?;
    if handshake_len > MAX_TLS_RECORD_DATA_BYTES {
        return Err(FakeTlsError::RecordTooLarge.into());
    }

    let mut session_id = [0_u8; SESSION_ID_BYTES];
    random.fill_bytes(&mut session_id)?;

    let mut body = Zeroizing::new(Vec::new());
    body.try_reserve_exact(body_len)
        .map_err(|_| FakeTlsTransportError::AllocationFailed)?;
    body.extend_from_slice(&[0x03, 0x03]); // ClientHello legacy_version
    body.extend_from_slice(&[0_u8; CLIENT_RANDOM_BYTES]); // zeroed for HMAC
    body.push(SESSION_ID_BYTES as u8);
    body.extend_from_slice(&session_id);
    push_u16(&mut body, 2)?;
    body.extend_from_slice(&TLS13_CIPHER_SUITE);
    body.extend_from_slice(&[1, 0]); // one null compression method
    push_u16(&mut body, extension_len)?;
    push_u16(&mut body, 0)?; // server_name extension
    push_u16(&mut body, sni_entry_len)?;
    push_u16(&mut body, sni_list_len)?;
    body.push(0); // host_name
    push_u16(&mut body, host.len())?;
    body.extend_from_slice(host);
    debug_assert_eq!(body.len(), body_len);

    let mut handshake = Zeroizing::new(Vec::new());
    handshake
        .try_reserve_exact(handshake_len)
        .map_err(|_| FakeTlsTransportError::AllocationFailed)?;
    handshake.push(HANDSHAKE_TYPE_CLIENT_HELLO);
    let body_len_u32 =
        u32::try_from(body_len).map_err(|_| FakeTlsTransportError::InvalidCloakHost)?;
    handshake.extend_from_slice(&body_len_u32.to_be_bytes()[1..]);
    handshake.extend_from_slice(body.as_slice());
    debug_assert_eq!(handshake.len(), handshake_len);

    let mut record = Zeroizing::new(Vec::new());
    record
        .try_reserve_exact(TLS_RECORD_HEADER_BYTES + handshake_len)
        .map_err(|_| FakeTlsTransportError::AllocationFailed)?;
    encode_record(
        TlsRecordType::Handshake,
        TlsVersion::V10,
        handshake.as_slice(),
        &mut record,
    )?;

    let mac = Zeroizing::new(hmac_sha256(secret, &[record.as_slice()])?);
    record[CLIENT_RANDOM_OFFSET..CLIENT_RANDOM_OFFSET + CLIENT_RANDOM_BYTES]
        .copy_from_slice(&mac[..]);
    let digest_tail = u32::from_le_bytes([mac[28], mac[29], mac[30], mac[31]]);
    let masked_tail = digest_tail ^ now_unix;
    let tail_offset = CLIENT_RANDOM_OFFSET + CLIENT_RANDOM_BYTES - 4;
    record[tail_offset..tail_offset + 4].copy_from_slice(&masked_tail.to_le_bytes());

    let mut client_random = [0_u8; CLIENT_RANDOM_BYTES];
    client_random
        .copy_from_slice(&record[CLIENT_RANDOM_OFFSET..CLIENT_RANDOM_OFFSET + CLIENT_RANDOM_BYTES]);
    session_id.zeroize();
    let output = owned_copy(record.as_slice())?;
    Ok((output, client_random))
}

/// The first half of a FakeTLS handshake. `complete` consumes this value, so a
/// failed ServerHello verification cannot be retried with a different state.
pub struct FakeTlsHandshake {
    client_random: [u8; CLIENT_RANDOM_BYTES],
}

impl fmt::Debug for FakeTlsHandshake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FakeTlsHandshake { redacted }")
    }
}

impl Drop for FakeTlsHandshake {
    fn drop(&mut self) {
        self.client_random.zeroize();
    }
}

impl FakeTlsHandshake {
    /// Generates the ClientHello wire record and retains its ClientRandom for
    /// the later ServerHello check. No network operation is performed.
    pub fn begin<R: RandomSource + ?Sized>(
        random: &mut R,
        cloak_host: &str,
        secret: &[u8],
        now_unix: u32,
    ) -> Result<(Self, Vec<u8>), FakeTlsTransportError> {
        let (record, client_random) = generate_client_hello(random, cloak_host, secret, now_unix)?;
        Ok((Self { client_random }, record))
    }

    /// Parsed-secret adapter for the first handshake half. It rejects simple,
    /// secured, and malformed secrets instead of treating their full bytes as
    /// the FakeTLS HMAC key.
    pub fn begin_with_secret<R: RandomSource + ?Sized>(
        random: &mut R,
        secret: &MtProxySecret,
        now_unix: u32,
    ) -> Result<(Self, Vec<u8>), FakeTlsTransportError> {
        let (key, host) = parsed_fake_tls_parts(secret)?;
        Self::begin(random, host, key, now_unix)
    }

    /// Verifies the complete ServerHello packet, creates Obfuscated2, and wraps
    /// its 64-byte header as the first FakeTLS payload. The returned wire bytes
    /// contain ChangeCipherSpec followed by the Application record.
    pub fn complete<R: RandomSource + ?Sized>(
        self,
        server_hello: &[u8],
        random: &mut R,
        protocol: [u8; 4],
        dc: i16,
        secret: &[u8],
    ) -> Result<(FakeTlsTransport, Vec<u8>), FakeTlsTransportError> {
        verify_server_hello(server_hello, self.client_random, secret)?;
        let (obfuscated2, header) = Obfuscated2::handshake(random, protocol, dc, secret)?;
        let header = Zeroizing::new(header);
        let mut codec = FakeTlsCodec::new();
        let mut wire = Zeroizing::new(Vec::new());
        codec.encode_payload(&header[..], &mut wire)?;
        let output = owned_copy(wire.as_slice())?;
        Ok((
            FakeTlsTransport {
                codec,
                obfuscated2,
                failed: false,
            },
            output,
        ))
    }

    /// Parsed-secret adapter for the second handshake half. The same parsed
    /// FakeTLS secret must be supplied to `begin_with_secret` and this method.
    pub fn complete_with_secret<R: RandomSource + ?Sized>(
        self,
        server_hello: &[u8],
        random: &mut R,
        protocol: [u8; 4],
        dc: i16,
        secret: &MtProxySecret,
    ) -> Result<(FakeTlsTransport, Vec<u8>), FakeTlsTransportError> {
        let (key, _) = parsed_fake_tls_parts(secret)?;
        self.complete(server_hello, random, protocol, dc, key)
    }
}

/// Returns the exact ServerHello packet boundary, or `None` when more wire
/// bytes are required. The packet consists of the first Handshake record,
/// subsequent Handshake records through ChangeCipherSpec, and one Application
/// record. This mirrors `verify_server_hello`'s structure without authenticating
/// the packet or consuming bytes after that Application record.
fn server_hello_packet_len(input: &[u8]) -> Result<Option<usize>, FakeTlsError> {
    let (first, first_len) = match decode_record(input)? {
        Some(record) => record,
        None => return Ok(None),
    };
    if first.record_type != TlsRecordType::Handshake || first.data.len() < 38 {
        return Err(FakeTlsError::InvalidServerHello);
    }

    let mut offset = first_len;
    for _ in 0..MAX_FAKE_TLS_HANDSHAKE_RECORDS {
        let (record, record_len) = match decode_record(&input[offset..])? {
            Some(record) => record,
            None => return Ok(None),
        };
        offset = offset
            .checked_add(record_len)
            .ok_or(FakeTlsError::InvalidRecordLength)?;
        match record.record_type {
            TlsRecordType::Handshake => {}
            TlsRecordType::ChangeCipherSpec => {
                let (application, application_len) = match decode_record(&input[offset..])? {
                    Some(record) => record,
                    None => return Ok(None),
                };
                if application.record_type != TlsRecordType::Application {
                    return Err(FakeTlsError::UnexpectedRecordType);
                }
                offset = offset
                    .checked_add(application_len)
                    .ok_or(FakeTlsError::InvalidRecordLength)?;
                if offset > MAX_SERVER_HELLO_PACKET_BYTES {
                    return Err(FakeTlsError::PacketTooLarge);
                }
                return Ok(Some(offset));
            }
            _ => return Err(FakeTlsError::UnexpectedRecordType),
        }
    }
    Err(FakeTlsError::MissingChangeCipherSpec)
}

/// Incremental, bounded ServerHello packet reassembly.
///
/// `feed` consumes a prefix of `input` and returns the number of bytes consumed.
/// If a complete packet ends before the end of `input`, the remaining suffix is
/// not consumed or buffered; the caller must pass that suffix to the next
/// protocol layer. A return value of zero with non-empty input means that a
/// completed packet is already waiting in `next_packet` (or that `input` is
/// empty). Call `next_packet` to take that packet before feeding more bytes.
///
/// The internal buffer is limited to `MAX_SERVER_HELLO_PACKET_BYTES`. Structural
/// errors and allocation/bound failures poison the reader. HMAC verification is
/// deliberately left to `FakeTlsHandshake::complete` with the reassembled packet.
pub struct FakeTlsServerHelloReader {
    buffer: Zeroizing<Vec<u8>>,
    failed: bool,
}

impl fmt::Debug for FakeTlsServerHelloReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FakeTlsServerHelloReader { redacted }")
    }
}

impl Default for FakeTlsServerHelloReader {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeTlsServerHelloReader {
    pub fn new() -> Self {
        Self {
            buffer: Zeroizing::new(Vec::new()),
            failed: false,
        }
    }

    /// Consumes as much of `input` as possible without consuming a suffix after
    /// a complete ServerHello packet. The return value is relative to this
    /// call's `input`, not to bytes buffered by earlier calls.
    pub fn feed(&mut self, input: &[u8]) -> Result<usize, FakeTlsTransportError> {
        if self.failed {
            return Err(FakeTlsTransportError::Failed);
        }
        match server_hello_packet_len(&self.buffer) {
            Ok(Some(_)) => return Ok(0),
            Ok(None) => {}
            Err(error) => {
                self.failed = true;
                return Err(error.into());
            }
        }

        let feed_start_len = self.buffer.len();
        let mut consumed = 0_usize;
        while consumed < input.len() {
            let available = match MAX_SERVER_HELLO_PACKET_BYTES.checked_sub(self.buffer.len()) {
                Some(available) => available,
                None => {
                    self.failed = true;
                    return Err(FakeTlsTransportError::InputTooLarge);
                }
            };
            if available == 0 {
                self.failed = true;
                return Err(FakeTlsTransportError::InputTooLarge);
            }
            let take = core::cmp::min(input.len() - consumed, available);
            let end = match consumed.checked_add(take) {
                Some(end) => end,
                None => {
                    self.failed = true;
                    return Err(FakeTlsTransportError::InputTooLarge);
                }
            };
            if self.buffer.try_reserve_exact(take).is_err() {
                self.failed = true;
                return Err(FakeTlsTransportError::AllocationFailed);
            }
            self.buffer.extend_from_slice(&input[consumed..end]);
            consumed = end;

            match server_hello_packet_len(&self.buffer) {
                Ok(Some(packet_len)) => {
                    // Only bytes through the packet belong to this reader. Any
                    // bytes appended beyond it came from the unconsumed suffix.
                    let current_consumed = match packet_len.checked_sub(feed_start_len) {
                        Some(current) if current <= consumed => current,
                        _ => {
                            self.failed = true;
                            return Err(FakeTlsError::InvalidRecordLength.into());
                        }
                    };
                    self.buffer[packet_len..].fill(0);
                    self.buffer.truncate(packet_len);
                    return Ok(current_consumed);
                }
                Ok(None) => {}
                Err(error) => {
                    self.failed = true;
                    return Err(error.into());
                }
            }
        }
        Ok(consumed)
    }

    /// Appends one complete ServerHello packet to `output`, or returns `false`
    /// when more input is required. The packet is removed only after a successful
    /// append; trailing wire bytes are never included in the returned packet.
    pub fn next_packet(&mut self, output: &mut Vec<u8>) -> Result<bool, FakeTlsTransportError> {
        if self.failed {
            return Err(FakeTlsTransportError::Failed);
        }
        let packet_len = match server_hello_packet_len(&self.buffer) {
            Ok(Some(packet_len)) => packet_len,
            Ok(None) => return Ok(false),
            Err(error) => {
                self.failed = true;
                return Err(error.into());
            }
        };
        // `feed` truncates at the packet boundary, so the reader has exactly one
        // packet here. Keep this check explicit to prevent accidental suffix loss.
        if packet_len != self.buffer.len() {
            self.failed = true;
            return Err(FakeTlsError::InvalidRecordLength.into());
        }
        if output.try_reserve_exact(packet_len).is_err() {
            self.failed = true;
            return Err(FakeTlsTransportError::AllocationFailed);
        }
        output.extend_from_slice(&self.buffer[..packet_len]);
        self.buffer[..packet_len].fill(0);
        self.buffer.clear();
        Ok(true)
    }

    pub const fn is_failed(&self) -> bool {
        self.failed
    }
}

/// Incremental FakeTLS record codec used by the nested transport. It accepts
/// arbitrary fragmentation and skips ChangeCipherSpec records while reading.
struct FakeTlsCodec {
    read_buffer: Zeroizing<Vec<u8>>,
    read_pos: usize,
    first_payload: bool,
}

impl FakeTlsCodec {
    fn new() -> Self {
        Self {
            read_buffer: Zeroizing::new(Vec::new()),
            read_pos: 0,
            first_payload: false,
        }
    }

    fn compact(&mut self) {
        if self.read_pos == 0 {
            return;
        }
        let remaining = self.read_buffer.len() - self.read_pos;
        self.read_buffer.copy_within(self.read_pos.., 0);
        self.read_buffer.truncate(remaining);
        self.read_pos = 0;
    }

    fn feed(&mut self, input: &[u8]) -> Result<(), FakeTlsError> {
        self.compact();
        let new_len = self
            .read_buffer
            .len()
            .checked_add(input.len())
            .ok_or(FakeTlsError::PacketTooLarge)?;
        if new_len > MAX_FAKE_TLS_BUFFER_BYTES {
            return Err(FakeTlsError::PacketTooLarge);
        }
        self.read_buffer
            .try_reserve_exact(input.len())
            .map_err(|_| FakeTlsError::AllocationFailed)?;
        self.read_buffer.extend_from_slice(input);
        Ok(())
    }

    fn encode_payload(
        &mut self,
        payload: &[u8],
        output: &mut Vec<u8>,
    ) -> Result<usize, FakeTlsError> {
        if payload.len() > MAX_TLS_RECORD_DATA_BYTES {
            return Err(FakeTlsError::RecordTooLarge);
        }
        let application_len = TLS_RECORD_HEADER_BYTES
            .checked_add(payload.len())
            .ok_or(FakeTlsError::InvalidRecordLength)?;
        let wire_len = if self.first_payload {
            application_len
        } else {
            application_len
                .checked_add(TLS_RECORD_HEADER_BYTES + 1)
                .ok_or(FakeTlsError::InvalidRecordLength)?
        };
        let mut encoded = Zeroizing::new(Vec::new());
        encoded
            .try_reserve_exact(wire_len)
            .map_err(|_| FakeTlsError::AllocationFailed)?;
        if !self.first_payload {
            encode_record(
                TlsRecordType::ChangeCipherSpec,
                TlsVersion::V12,
                &[0x01],
                &mut encoded,
            )?;
        }
        encode_record(
            TlsRecordType::Application,
            TlsVersion::V12,
            payload,
            &mut encoded,
        )?;
        output
            .try_reserve_exact(wire_len)
            .map_err(|_| FakeTlsError::AllocationFailed)?;
        output.extend_from_slice(encoded.as_slice());
        self.first_payload = true;
        Ok(payload.len())
    }

    /// Returns `Ok(true)` after appending one non-empty Application payload.
    /// `Ok(false)` means more input is required; ChangeCipherSpec records are
    /// skipped. Handshake, Alert, Heartbeat, and unknown records fail closed.
    fn next_payload(&mut self, output: &mut Vec<u8>) -> Result<bool, FakeTlsError> {
        loop {
            let (record, record_len) = match decode_record(&self.read_buffer[self.read_pos..])? {
                Some(record) => record,
                None => return Ok(false),
            };
            match record.record_type {
                TlsRecordType::ChangeCipherSpec => {
                    self.read_pos = self
                        .read_pos
                        .checked_add(record_len)
                        .ok_or(FakeTlsError::InvalidRecordLength)?;
                }
                TlsRecordType::Application => {
                    if record.data.is_empty() {
                        self.read_pos = self
                            .read_pos
                            .checked_add(record_len)
                            .ok_or(FakeTlsError::InvalidRecordLength)?;
                        continue;
                    }
                    output
                        .try_reserve_exact(record.data.len())
                        .map_err(|_| FakeTlsError::AllocationFailed)?;
                    output.extend_from_slice(record.data);
                    self.read_pos = self
                        .read_pos
                        .checked_add(record_len)
                        .ok_or(FakeTlsError::InvalidRecordLength)?;
                    return Ok(true);
                }
                TlsRecordType::Handshake => return Err(FakeTlsError::UnexpectedRecordType),
                _ => return Err(FakeTlsError::UnsupportedRecordType),
            }
        }
    }
}

/// A completed FakeTLS + Obfuscated2 Sans-I/O transport.
///
/// `feed` accepts encrypted wire fragments. Call `decrypt_next` repeatedly to
/// obtain each decrypted Application payload. `encrypt_payload` returns the
/// plaintext length and appends the corresponding FakeTLS wire records to
/// `output`. No MTProto record or authorization-key handshake is performed.
pub struct FakeTlsTransport {
    codec: FakeTlsCodec,
    obfuscated2: Obfuscated2,
    failed: bool,
}

impl fmt::Debug for FakeTlsTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FakeTlsTransport { redacted }")
    }
}

impl FakeTlsTransport {
    pub fn feed(&mut self, input: &[u8]) -> Result<(), FakeTlsTransportError> {
        if self.failed {
            return Err(FakeTlsTransportError::Failed);
        }
        if input.len() > MAX_FAKE_TLS_BUFFER_BYTES {
            self.failed = true;
            return Err(FakeTlsTransportError::InputTooLarge);
        }
        match self.codec.feed(input) {
            Ok(()) => Ok(()),
            Err(error) => {
                self.failed = true;
                Err(error.into())
            }
        }
    }

    /// Decrypts at most one FakeTLS Application payload into `output`.
    /// Returns `Ok(false)` when more wire bytes are needed.
    pub fn decrypt_next(&mut self, output: &mut Vec<u8>) -> Result<bool, FakeTlsTransportError> {
        if self.failed {
            return Err(FakeTlsTransportError::Failed);
        }
        let mut encrypted = Zeroizing::new(Vec::new());
        let ready = match self.codec.next_payload(&mut encrypted) {
            Ok(ready) => ready,
            Err(error) => {
                self.failed = true;
                return Err(error.into());
            }
        };
        if !ready {
            return Ok(false);
        }
        self.obfuscated2.decrypt(&mut encrypted[..]);
        if output.try_reserve_exact(encrypted.len()).is_err() {
            self.failed = true;
            return Err(FakeTlsTransportError::AllocationFailed);
        }
        output.extend_from_slice(encrypted.as_slice());
        Ok(true)
    }

    /// Encrypts one plaintext payload with Obfuscated2 and appends its FakeTLS
    /// records to `output`. The first call also emits ChangeCipherSpec.
    pub fn encrypt_payload(
        &mut self,
        plaintext: &[u8],
        output: &mut Vec<u8>,
    ) -> Result<usize, FakeTlsTransportError> {
        if self.failed {
            return Err(FakeTlsTransportError::Failed);
        }
        let mut encrypted = match zeroizing_copy(plaintext) {
            Ok(encrypted) => encrypted,
            Err(error) => {
                self.failed = true;
                return Err(error);
            }
        };
        self.obfuscated2.encrypt(&mut encrypted[..]);
        let mut wire = Zeroizing::new(Vec::new());
        if let Err(error) = self.codec.encode_payload(&encrypted, &mut wire) {
            self.failed = true;
            return Err(error.into());
        }
        if output.try_reserve_exact(wire.len()).is_err() {
            self.failed = true;
            return Err(FakeTlsTransportError::AllocationFailed);
        }
        output.extend_from_slice(wire.as_slice());
        Ok(plaintext.len())
    }

    pub const fn is_failed(&self) -> bool {
        self.failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"0123456789abcdef";
    const NOW_UNIX: u32 = 1_286_736_061;
    const CLIENT_RECORD: &str = "16030100620100005e0303fc16c92b18936d0fda2e5fb84cc506321089b391171ccf14b61204e75a80817020404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f00021301010000130000000f000d00000a676f6f676c652e636f6d";
    const SERVER_PACKET: &str = "16030300520200004e030318a48d9ddddaf09447838d38f5effbabf6368a3053e2c0383d8a67af0f70c13d20404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f1301000006002b0002030416030300040b000000140303000101170303000414000000";

    fn nibble(byte: u8) -> u8 {
        match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            b'A'..=b'F' => byte - b'A' + 10,
            _ => panic!("invalid test hex"),
        }
    }

    fn hex(input: &str) -> Vec<u8> {
        assert_eq!(input.len() % 2, 0);
        input
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| (nibble(pair[0]) << 4) | nibble(pair[1]))
            .collect()
    }

    fn valid_server_packet(
        client_random: &[u8; CLIENT_RANDOM_BYTES],
    ) -> Result<Vec<u8>, FakeTlsTransportError> {
        let mut server = hex(SERVER_PACKET);
        server[11..43].fill(0);
        let mac = Zeroizing::new(hmac_sha256(SECRET, &[&client_random[..], &server[..]])?);
        server[11..43].copy_from_slice(&mac[..]);
        Ok(server)
    }

    struct SliceRandom<'a> {
        bytes: &'a [u8],
        offset: usize,
    }

    impl<'a> SliceRandom<'a> {
        fn new(bytes: &'a [u8]) -> Self {
            Self { bytes, offset: 0 }
        }
    }

    impl RandomSource for SliceRandom<'_> {
        fn fill_bytes(&mut self, output: &mut [u8]) -> Result<(), RandomSourceError> {
            let end = self
                .offset
                .checked_add(output.len())
                .ok_or(RandomSourceError)?;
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

    #[test]
    fn client_hello_matches_reference_vector() -> Result<(), FakeTlsTransportError> {
        let session: Vec<u8> = (0x40..=0x5f).collect();
        let mut random = SliceRandom::new(&session);
        let (record, client_random) =
            generate_client_hello(&mut random, "google.com", SECRET, NOW_UNIX)?;
        assert_eq!(record, hex(CLIENT_RECORD));
        assert_eq!(client_random.as_slice(), &record[11..43]);
        assert_eq!(
            crate::faketls::verify_client_hello_digest(&record, SECRET, NOW_UNIX)?,
            client_random
        );
        Ok(())
    }

    #[test]
    fn client_hello_rejects_bad_host_secret_and_rng() {
        let initial_random = [0_u8; 32];
        let mut random = SliceRandom::new(&initial_random);
        assert_eq!(
            generate_client_hello(&mut random, "bad..host", SECRET, NOW_UNIX),
            Err(FakeTlsTransportError::InvalidCloakHost)
        );
        assert_eq!(
            generate_client_hello(&mut random, "google.com", b"short", NOW_UNIX),
            Err(FakeTlsTransportError::FakeTls(
                FakeTlsError::InvalidSecretLength
            ))
        );
        assert_eq!(
            generate_client_hello(&mut FailingRandom, "google.com", SECRET, NOW_UNIX),
            Err(FakeTlsTransportError::RandomSourceFailed)
        );
    }

    #[test]
    fn parsed_secret_adapter_is_fail_closed() -> Result<(), FakeTlsTransportError> {
        let mut raw = Vec::new();
        raw.push(0xee);
        raw.extend_from_slice(SECRET);
        raw.extend_from_slice(b"google.com");
        let parsed = crate::mtproxy::parse_secret(&raw).expect("valid FakeTLS test secret");
        let session: Vec<u8> = (0x40..=0x5f).collect();
        let mut random = SliceRandom::new(&session);
        let (_handshake, record) =
            FakeTlsHandshake::begin_with_secret(&mut random, &parsed, NOW_UNIX)?;
        assert_eq!(record, hex(CLIENT_RECORD));

        let simple = crate::mtproxy::parse_secret(SECRET).expect("valid simple test secret");
        let mut random = SliceRandom::new(&session);
        assert_eq!(
            FakeTlsHandshake::begin_with_secret(&mut random, &simple, NOW_UNIX).err(),
            Some(FakeTlsTransportError::InvalidSecretType)
        );
        Ok(())
    }

    #[test]
    fn codec_supports_fragmentation_and_skips_change_cipher() -> Result<(), FakeTlsTransportError> {
        let mut codec = FakeTlsCodec::new();
        let mut wire = Vec::new();
        codec.encode_payload(b"hello", &mut wire)?;
        assert_eq!(wire[0], 0x14);
        assert_eq!(wire[6], 0x17);
        let mut encrypted = Zeroizing::new(Vec::new());
        for byte in &wire {
            codec.feed(core::slice::from_ref(byte))?;
            let mut output = Vec::new();
            let ready = codec.next_payload(&mut output)?;
            if ready {
                encrypted.extend_from_slice(&output);
            }
        }
        assert_eq!(encrypted.as_slice(), b"hello");
        Ok(())
    }

    #[test]
    fn codec_rejects_handshake_and_alert_records() -> Result<(), FakeTlsTransportError> {
        for (record_type, expected) in [
            (TlsRecordType::Handshake, FakeTlsError::UnexpectedRecordType),
            (TlsRecordType::Alert, FakeTlsError::UnsupportedRecordType),
        ] {
            let mut codec = FakeTlsCodec::new();
            let mut wire = Vec::new();
            encode_record(record_type, TlsVersion::V12, &[1], &mut wire)?;
            codec.feed(&wire)?;
            assert_eq!(codec.next_payload(&mut Vec::new()), Err(expected));
        }
        Ok(())
    }

    #[test]
    fn nested_handshake_wraps_obfuscated2_header() -> Result<(), FakeTlsTransportError> {
        // Build a valid ServerHello for the deterministic ClientRandom using
        // the same public HMAC construction as the reference implementation.
        let session: Vec<u8> = (0x40..=0x5f).collect();
        let mut begin_random = SliceRandom::new(&session);
        let (handshake, client_record) =
            FakeTlsHandshake::begin(&mut begin_random, "google.com", SECRET, NOW_UNIX)?;
        assert_eq!(client_record, hex(CLIENT_RECORD));
        let client_random = handshake.client_random;
        let mut server = hex(SERVER_PACKET);
        // SERVER_PACKET's ServerRandom is at offset 11. Recompute its HMAC over
        // client_random || packet with that field zeroed.
        server[11..43].fill(0);
        let mac = Zeroizing::new(hmac_sha256(SECRET, &[&client_random[..], &server[..]])?);
        server[11..43].copy_from_slice(&mac[..]);
        let obfs_random = [0x11_u8; 64];
        let mut random = SliceRandom::new(&obfs_random);
        let (mut transport, header_wire) =
            handshake.complete(&server, &mut random, [0xdd; 4], 10_002, SECRET)?;
        assert_eq!(header_wire[0], 0x14);
        assert_eq!(header_wire[6], 0x17);
        assert_eq!(
            u16::from_be_bytes([header_wire[9], header_wire[10]]) as usize + 11,
            header_wire.len()
        );
        // The Application payload is the 64-byte Obfuscated2 header. A mock
        // server accepts it and then uses the opposite CTR directions.
        let application = &header_wire[11..];
        let encrypted_header = Zeroizing::new(application.to_vec());
        let (mut server_obfs, metadata) =
            Obfuscated2::accept(encrypted_header.as_slice(), SECRET, [0xdd; 4])?;
        assert_eq!(metadata.protocol, [0xdd; 4]);
        assert_eq!(metadata.dc, 10_002);

        // Client -> server: unwrap the Application record and decrypt with the
        // server inbound stream, which has already consumed the 64-byte header.
        let mut wire = Vec::new();
        transport.encrypt_payload(b"ping", &mut wire)?;
        let (client_record, client_record_len) =
            decode_record(&wire)?.ok_or(FakeTlsError::UnexpectedEof)?;
        assert_eq!(client_record.record_type, TlsRecordType::Application);
        assert_eq!(client_record_len, wire.len());
        let mut client_ciphertext = Zeroizing::new(client_record.data.to_vec());
        server_obfs.decrypt(&mut client_ciphertext[..]);
        assert_eq!(client_ciphertext.as_slice(), b"ping");

        // Server -> client: encrypt with the server outbound stream and wrap
        // one Application record; the client inbound stream must recover it.
        let mut response = Zeroizing::new(b"pong".to_vec());
        server_obfs.encrypt(&mut response[..]);
        let mut response_wire = Vec::new();
        encode_record(
            TlsRecordType::Application,
            TlsVersion::V12,
            response.as_slice(),
            &mut response_wire,
        )?;
        transport.feed(&response_wire)?;
        let mut decrypted = Vec::new();
        assert!(transport.decrypt_next(&mut decrypted)?);
        assert_eq!(decrypted, b"pong");
        Ok(())
    }

    #[test]
    fn server_hello_reader_fragmentation_and_suffix() -> Result<(), FakeTlsTransportError> {
        let session: Vec<u8> = (0x40..=0x5f).collect();
        let mut begin_random = SliceRandom::new(&session);
        let (handshake, _) =
            FakeTlsHandshake::begin(&mut begin_random, "google.com", SECRET, NOW_UNIX)?;
        let server = valid_server_packet(&handshake.client_random)?;

        // One-byte fragments must not cause verification or packet delivery
        // before the final Application record is complete.
        let mut reader = FakeTlsServerHelloReader::new();
        let mut packet = Vec::new();
        for byte in &server {
            assert_eq!(reader.feed(core::slice::from_ref(byte))?, 1);
            if reader.next_packet(&mut packet)? {
                break;
            }
        }
        assert_eq!(packet, server);

        // A coalesced input may contain the next protocol bytes. Only the
        // ServerHello prefix is consumed and returned by this reader.
        let trailing = [0x16, 0x03, 0x03, 0x00];
        let prefix = 20;
        let mut reader = FakeTlsServerHelloReader::new();
        assert_eq!(reader.feed(&server[..prefix])?, prefix);
        let mut coalesced = server[prefix..].to_vec();
        coalesced.extend_from_slice(&trailing);
        let consumed = reader.feed(&coalesced)?;
        assert_eq!(consumed, server.len() - prefix);
        assert_eq!(reader.feed(&coalesced[consumed..])?, 0);
        let mut packet = Vec::new();
        assert!(reader.next_packet(&mut packet)?);
        assert_eq!(packet, server);
        assert_eq!(reader.feed(&coalesced[consumed..])?, trailing.len());
        assert!(!reader.next_packet(&mut Vec::new())?);
        Ok(())
    }

    #[test]
    fn server_hello_reader_rejects_invalid_structure_and_poisons() {
        let mut reader = FakeTlsServerHelloReader::new();
        let invalid_alert = [0x15, 0x03, 0x03, 0x00, 0x00];
        assert!(reader.feed(&invalid_alert).is_err());
        assert!(reader.is_failed());
        assert_eq!(
            reader.feed(&invalid_alert),
            Err(FakeTlsTransportError::Failed)
        );
        assert_eq!(
            reader.next_packet(&mut Vec::new()),
            Err(FakeTlsTransportError::Failed)
        );
    }

    #[test]
    fn transport_poisons_after_invalid_record() -> Result<(), FakeTlsTransportError> {
        let session: Vec<u8> = (0x40..=0x5f).collect();
        let mut begin_random = SliceRandom::new(&session);
        let (handshake, _) =
            FakeTlsHandshake::begin(&mut begin_random, "google.com", SECRET, NOW_UNIX)?;
        let client_random = handshake.client_random;
        let mut server = hex(SERVER_PACKET);
        server[11..43].fill(0);
        let mac = Zeroizing::new(hmac_sha256(SECRET, &[&client_random[..], &server[..]])?);
        server[11..43].copy_from_slice(&mac[..]);
        let obfs_random = [0x22_u8; 64];
        let mut random = SliceRandom::new(&obfs_random);
        let (mut transport, _) =
            handshake.complete(&server, &mut random, [0xdd; 4], 10_002, SECRET)?;
        let mut invalid = Vec::new();
        encode_record(TlsRecordType::Alert, TlsVersion::V12, &[1], &mut invalid)?;
        transport.feed(&invalid)?;
        assert_eq!(
            transport.decrypt_next(&mut Vec::new()),
            Err(FakeTlsTransportError::FakeTls(
                FakeTlsError::UnsupportedRecordType
            ))
        );
        assert!(transport.is_failed());
        assert_eq!(transport.feed(&invalid), Err(FakeTlsTransportError::Failed));
        Ok(())
    }
}
