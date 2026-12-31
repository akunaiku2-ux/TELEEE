#![forbid(unsafe_code)]

//! Sans-I/O FakeTLS record framing and HMAC digest verification.
//!
//! This module implements the bounded TLS record codec and digest checks used
//! by the pinned gotd FakeTLS tests. The companion `faketls_transport` module
//! contains the minimal reference ClientHello profile and Sans-I/O transport.
//! This module does not perform socket I/O, resolve a cloak host, or claim a
//! complete browser fingerprint; unsupported structures fail closed.

use alloc::vec::Vec;
use core::fmt;

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

pub const TLS_RECORD_HEADER_BYTES: usize = 5;
pub const MAX_TLS_RECORD_DATA_BYTES: usize = u16::MAX as usize;
pub const MAX_TLS_RECORD_BYTES: usize = TLS_RECORD_HEADER_BYTES + MAX_TLS_RECORD_DATA_BYTES;
pub const CLIENT_RANDOM_OFFSET: usize = 11;
pub const CLIENT_RANDOM_BYTES: usize = 32;
pub const SERVER_RANDOM_OFFSET: usize = 11;
pub const MAX_FAKE_TLS_HANDSHAKE_RECORDS: usize = 16;
pub const MAX_SERVER_HELLO_PACKET_BYTES: usize =
    (MAX_FAKE_TLS_HANDSHAKE_RECORDS + 2) * MAX_TLS_RECORD_BYTES;

pub const RECORD_TYPE_CHANGE_CIPHER_SPEC: u8 = 0x14;
pub const RECORD_TYPE_ALERT: u8 = 0x15;
pub const RECORD_TYPE_HANDSHAKE: u8 = 0x16;
pub const RECORD_TYPE_APPLICATION: u8 = 0x17;
pub const RECORD_TYPE_HEARTBEAT: u8 = 0x18;
pub const HANDSHAKE_TYPE_CLIENT_HELLO: u8 = 0x01;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TlsRecordType {
    ChangeCipherSpec,
    Alert,
    Handshake,
    Application,
    Heartbeat,
    Unknown(u8),
}

impl TlsRecordType {
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            RECORD_TYPE_CHANGE_CIPHER_SPEC => Self::ChangeCipherSpec,
            RECORD_TYPE_ALERT => Self::Alert,
            RECORD_TYPE_HANDSHAKE => Self::Handshake,
            RECORD_TYPE_APPLICATION => Self::Application,
            RECORD_TYPE_HEARTBEAT => Self::Heartbeat,
            other => Self::Unknown(other),
        }
    }

    pub const fn byte(self) -> u8 {
        match self {
            Self::ChangeCipherSpec => RECORD_TYPE_CHANGE_CIPHER_SPEC,
            Self::Alert => RECORD_TYPE_ALERT,
            Self::Handshake => RECORD_TYPE_HANDSHAKE,
            Self::Application => RECORD_TYPE_APPLICATION,
            Self::Heartbeat => RECORD_TYPE_HEARTBEAT,
            Self::Unknown(byte) => byte,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TlsVersion {
    V10,
    V11,
    V12,
    V13,
}

impl TlsVersion {
    pub const fn from_bytes(bytes: [u8; 2]) -> Option<Self> {
        match bytes {
            [0x03, 0x01] => Some(Self::V10),
            [0x03, 0x02] => Some(Self::V11),
            [0x03, 0x03] => Some(Self::V12),
            [0x03, 0x04] => Some(Self::V13),
            _ => None,
        }
    }

    pub const fn bytes(self) -> [u8; 2] {
        match self {
            Self::V10 => [0x03, 0x01],
            Self::V11 => [0x03, 0x02],
            Self::V12 => [0x03, 0x03],
            Self::V13 => [0x03, 0x04],
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub struct TlsRecord<'a> {
    pub record_type: TlsRecordType,
    pub version: TlsVersion,
    pub data: &'a [u8],
}

impl fmt::Debug for TlsRecord<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TlsRecord")
            .field("record_type", &self.record_type)
            .field("version", &self.version)
            .field("data_bytes", &self.data.len())
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FakeTlsError {
    UnexpectedEof,
    InvalidRecordLength,
    RecordTooLarge,
    PacketTooLarge,
    UnsupportedVersion,
    UnsupportedRecordType,
    UnexpectedRecordType,
    InvalidClientHello,
    ClientHelloDigestMismatch,
    InvalidTimestamp,
    InvalidServerHello,
    MissingChangeCipherSpec,
    InvalidSecretLength,
    DigestMismatch,
    TrailingData,
    AllocationFailed,
}

impl fmt::Display for FakeTlsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::UnexpectedEof => "FakeTLS record or handshake is truncated",
            Self::InvalidRecordLength => "FakeTLS record length is invalid",
            Self::RecordTooLarge => "FakeTLS record payload exceeds the u16 wire bound",
            Self::PacketTooLarge => "FakeTLS handshake packet exceeds the local bound",
            Self::UnsupportedVersion => "FakeTLS record uses an unsupported TLS version",
            Self::UnsupportedRecordType => "FakeTLS record type is unknown",
            Self::UnexpectedRecordType => "FakeTLS handshake encountered an unexpected record type",
            Self::InvalidClientHello => "FakeTLS ClientHello record is malformed",
            Self::ClientHelloDigestMismatch => "FakeTLS ClientHello digest mismatch",
            Self::InvalidTimestamp => "FakeTLS ClientHello timestamp mismatch",
            Self::InvalidServerHello => "FakeTLS ServerHello record is malformed",
            Self::MissingChangeCipherSpec => "FakeTLS ServerHello has no ChangeCipherSpec record",
            Self::InvalidSecretLength => "FakeTLS HMAC secret must be exactly 16 bytes",
            Self::DigestMismatch => "FakeTLS ServerHello HMAC digest mismatch",
            Self::TrailingData => "FakeTLS handshake has trailing bytes",
            Self::AllocationFailed => "FakeTLS parser allocation failed",
        };
        f.write_str(text)
    }
}

/// Decodes one complete record, or returns `Ok(None)` when more bytes are
/// required. The returned length includes the five-byte record header.
pub fn decode_record(input: &[u8]) -> Result<Option<(TlsRecord<'_>, usize)>, FakeTlsError> {
    if input.len() < TLS_RECORD_HEADER_BYTES {
        return Ok(None);
    }
    let version =
        TlsVersion::from_bytes([input[1], input[2]]).ok_or(FakeTlsError::UnsupportedVersion)?;
    let data_len = usize::from(u16::from_be_bytes([input[3], input[4]]));
    let record_len = TLS_RECORD_HEADER_BYTES
        .checked_add(data_len)
        .ok_or(FakeTlsError::InvalidRecordLength)?;
    if input.len() < record_len {
        return Ok(None);
    }
    Ok(Some((
        TlsRecord {
            record_type: TlsRecordType::from_byte(input[0]),
            version,
            data: &input[TLS_RECORD_HEADER_BYTES..record_len],
        },
        record_len,
    )))
}

/// Appends one bounded record to `output` and returns its encoded length.
/// The caller owns the aggregate output bound; each individual payload is
/// restricted to the u16 length field used by the wire format.
pub fn encode_record(
    record_type: TlsRecordType,
    version: TlsVersion,
    data: &[u8],
    output: &mut Vec<u8>,
) -> Result<usize, FakeTlsError> {
    if matches!(record_type, TlsRecordType::Unknown(_)) {
        return Err(FakeTlsError::UnsupportedRecordType);
    }
    if data.len() > MAX_TLS_RECORD_DATA_BYTES {
        return Err(FakeTlsError::RecordTooLarge);
    }
    let data_len = u16::try_from(data.len()).map_err(|_| FakeTlsError::RecordTooLarge)?;
    let record_len = TLS_RECORD_HEADER_BYTES
        .checked_add(data.len())
        .ok_or(FakeTlsError::InvalidRecordLength)?;
    output
        .try_reserve_exact(record_len)
        .map_err(|_| FakeTlsError::AllocationFailed)?;
    output.push(record_type.byte());
    output.extend_from_slice(&version.bytes());
    output.extend_from_slice(&data_len.to_be_bytes());
    output.extend_from_slice(data);
    Ok(record_len)
}

pub(crate) fn validate_secret(secret: &[u8]) -> Result<(), FakeTlsError> {
    if secret.len() == 16 {
        Ok(())
    } else {
        Err(FakeTlsError::InvalidSecretLength)
    }
}

pub(crate) fn hmac_sha256(secret: &[u8], parts: &[&[u8]]) -> Result<[u8; 32], FakeTlsError> {
    validate_secret(secret)?;
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(secret)
        .map_err(|_| FakeTlsError::InvalidSecretLength)?;
    for part in parts {
        mac.update(part);
    }
    let bytes = mac.finalize().into_bytes();
    let mut output = [0_u8; 32];
    output.copy_from_slice(&bytes[..]);
    Ok(output)
}

fn zeroizing_copy(input: &[u8]) -> Result<Zeroizing<Vec<u8>>, FakeTlsError> {
    let mut output = Vec::new();
    output
        .try_reserve_exact(input.len())
        .map_err(|_| FakeTlsError::AllocationFailed)?;
    output.extend_from_slice(input);
    Ok(Zeroizing::new(output))
}

fn read_u32_le(input: &[u8]) -> u32 {
    let mut bytes = [0_u8; 4];
    bytes.copy_from_slice(&input[..4]);
    u32::from_le_bytes(bytes)
}

/// Verifies the ClientRandom digest and injected timestamp from a complete
/// ClientHello record. This is deliberately only the digest/timestamp check;
/// SNI, cipher-suite, session-ID, and browser fingerprint validation remain
/// responsibilities of a future complete ClientHello adapter.
pub fn verify_client_hello_digest(
    record: &[u8],
    secret: &[u8],
    now_unix: u32,
) -> Result<[u8; CLIENT_RANDOM_BYTES], FakeTlsError> {
    validate_secret(secret)?;
    if record.len() > MAX_TLS_RECORD_BYTES {
        return Err(FakeTlsError::RecordTooLarge);
    }
    let (tls_record, consumed) = decode_record(record)?.ok_or(FakeTlsError::UnexpectedEof)?;
    if consumed != record.len()
        || tls_record.record_type != TlsRecordType::Handshake
        || tls_record.data.len() < 38
        || tls_record.data[0] != HANDSHAKE_TYPE_CLIENT_HELLO
    {
        return Err(FakeTlsError::InvalidClientHello);
    }

    let mut original = [0_u8; CLIENT_RANDOM_BYTES];
    original
        .copy_from_slice(&record[CLIENT_RANDOM_OFFSET..CLIENT_RANDOM_OFFSET + CLIENT_RANDOM_BYTES]);
    let mut zeroed = zeroizing_copy(record)?;
    zeroed[CLIENT_RANDOM_OFFSET..CLIENT_RANDOM_OFFSET + CLIENT_RANDOM_BYTES].fill(0);
    let mac = hmac_sha256(secret, &[zeroed.as_slice()])?;
    if !bool::from(original[..28].ct_eq(&mac[..28])) {
        return Err(FakeTlsError::ClientHelloDigestMismatch);
    }
    let timestamp = read_u32_le(&mac[28..32]) ^ read_u32_le(&original[28..32]);
    let actual_timestamp = timestamp.to_le_bytes();
    let expected_timestamp = now_unix.to_le_bytes();
    if !bool::from(actual_timestamp[..].ct_eq(&expected_timestamp[..])) {
        return Err(FakeTlsError::InvalidTimestamp);
    }
    Ok(original)
}

/// Verifies a complete FakeTLS ServerHello packet and returns the consumed
/// byte count. The HMAC covers `client_random || packet`, with the ServerRandom
/// field zeroed exactly as in the pinned gotd implementation. Extra handshake
/// records are bounded at 16 and trailing bytes are rejected.
pub fn verify_server_hello(
    input: &[u8],
    client_random: [u8; CLIENT_RANDOM_BYTES],
    secret: &[u8],
) -> Result<usize, FakeTlsError> {
    validate_secret(secret)?;
    if input.len() > MAX_SERVER_HELLO_PACKET_BYTES {
        return Err(FakeTlsError::PacketTooLarge);
    }
    let (first, first_len) = decode_record(input)?.ok_or(FakeTlsError::UnexpectedEof)?;
    if first.record_type != TlsRecordType::Handshake || first.data.len() < 38 {
        return Err(FakeTlsError::InvalidServerHello);
    }

    let mut offset = first_len;
    let mut change_cipher_found = false;
    for _ in 0..MAX_FAKE_TLS_HANDSHAKE_RECORDS {
        let (record, record_len) =
            decode_record(&input[offset..])?.ok_or(FakeTlsError::UnexpectedEof)?;
        offset = offset
            .checked_add(record_len)
            .ok_or(FakeTlsError::InvalidRecordLength)?;
        match record.record_type {
            TlsRecordType::Handshake => continue,
            TlsRecordType::ChangeCipherSpec => {
                change_cipher_found = true;
                break;
            }
            _ => return Err(FakeTlsError::UnexpectedRecordType),
        }
    }
    if !change_cipher_found {
        return Err(FakeTlsError::MissingChangeCipherSpec);
    }

    let (certificate, certificate_len) =
        decode_record(&input[offset..])?.ok_or(FakeTlsError::UnexpectedEof)?;
    if certificate.record_type != TlsRecordType::Application {
        return Err(FakeTlsError::UnexpectedRecordType);
    }
    offset = offset
        .checked_add(certificate_len)
        .ok_or(FakeTlsError::InvalidRecordLength)?;
    if offset != input.len() {
        return Err(FakeTlsError::TrailingData);
    }

    let packet = &input[..offset];
    if packet.len() < SERVER_RANDOM_OFFSET + CLIENT_RANDOM_BYTES {
        return Err(FakeTlsError::InvalidServerHello);
    }
    let mut original = [0_u8; CLIENT_RANDOM_BYTES];
    original
        .copy_from_slice(&packet[SERVER_RANDOM_OFFSET..SERVER_RANDOM_OFFSET + CLIENT_RANDOM_BYTES]);
    let mut zeroed = zeroizing_copy(packet)?;
    zeroed[SERVER_RANDOM_OFFSET..SERVER_RANDOM_OFFSET + CLIENT_RANDOM_BYTES].fill(0);
    let mac = hmac_sha256(secret, &[&client_random[..], zeroed.as_slice()])?;
    if !bool::from(original[..].ct_eq(&mac[..])) {
        return Err(FakeTlsError::DigestMismatch);
    }
    Ok(offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"0123456789abcdef";
    const NOW_UNIX: u32 = 1_286_736_061; // 2010-10-10 01:01:01 UTC
    const CLIENT_RECORD: &str = "16030100620100005e0303fc16c92b18936d0fda2e5fb84cc506321089b391171ccf14b61204e75a80817020404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f00021301010000130000000f000d00000a676f6f676c652e636f6d";
    const CLIENT_RANDOM: &str = "fc16c92b18936d0fda2e5fb84cc506321089b391171ccf14b61204e75a808170";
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

    fn fixed_hex<const N: usize>(input: &str) -> [u8; N] {
        let bytes = hex(input);
        assert_eq!(bytes.len(), N);
        let mut output = [0_u8; N];
        output.copy_from_slice(&bytes);
        output
    }

    #[test]
    fn record_codec_roundtrip_and_bounds() -> Result<(), FakeTlsError> {
        let encoded = hex("170303000461626364");
        let (record, consumed) = decode_record(&encoded)?.expect("complete test record");
        assert_eq!(record.record_type, TlsRecordType::Application);
        assert_eq!(record.version, TlsVersion::V12);
        assert_eq!(record.data, b"abcd");
        assert_eq!(consumed, encoded.len());
        let mut output = Vec::new();
        assert_eq!(
            encode_record(
                TlsRecordType::Application,
                TlsVersion::V12,
                b"abcd",
                &mut output
            )?,
            encoded.len()
        );
        assert_eq!(output, encoded);

        let large = [0x61_u8; 20_000];
        let mut output = Vec::new();
        encode_record(
            TlsRecordType::Application,
            TlsVersion::V12,
            &large,
            &mut output,
        )?;
        let (record, consumed) = decode_record(&output)?.expect("large test record");
        assert_eq!(record.data, &large[..]);
        assert_eq!(consumed, output.len());

        let maximum = alloc::vec![0x61_u8; MAX_TLS_RECORD_DATA_BYTES];
        let mut maximum_output = Vec::new();
        let written = encode_record(
            TlsRecordType::Application,
            TlsVersion::V12,
            &maximum,
            &mut maximum_output,
        )?;
        assert_eq!(written, MAX_TLS_RECORD_BYTES);
        let (record, consumed) = decode_record(&maximum_output)?.expect("maximum test record");
        assert_eq!(record.data.len(), MAX_TLS_RECORD_DATA_BYTES);
        assert_eq!(consumed, maximum_output.len());

        assert!(decode_record(&encoded[..4])?.is_none());
        assert!(decode_record(&encoded[..encoded.len() - 1])?.is_none());
        let mut bad_version = encoded;
        bad_version[1] = 0x02;
        assert_eq!(
            decode_record(&bad_version).err(),
            Some(FakeTlsError::UnsupportedVersion)
        );
        let too_large = alloc::vec![0_u8; MAX_TLS_RECORD_DATA_BYTES + 1];
        assert_eq!(
            encode_record(
                TlsRecordType::Application,
                TlsVersion::V12,
                &too_large,
                &mut Vec::new()
            )
            .err(),
            Some(FakeTlsError::RecordTooLarge)
        );
        Ok(())
    }

    #[test]
    fn independent_client_hello_vector_and_tamper_checks() -> Result<(), FakeTlsError> {
        let record = hex(CLIENT_RECORD);
        let random = verify_client_hello_digest(&record, SECRET, NOW_UNIX)?;
        assert_eq!(random, fixed_hex::<32>(CLIENT_RANDOM));
        assert_eq!(
            verify_client_hello_digest(&record, SECRET, NOW_UNIX + 1).err(),
            Some(FakeTlsError::InvalidTimestamp)
        );

        let mut tampered = record.clone();
        tampered[CLIENT_RANDOM_OFFSET] ^= 1;
        assert_eq!(
            verify_client_hello_digest(&tampered, SECRET, NOW_UNIX).err(),
            Some(FakeTlsError::ClientHelloDigestMismatch)
        );
        assert_eq!(
            verify_client_hello_digest(&record, &[0x42; 16], NOW_UNIX).err(),
            Some(FakeTlsError::ClientHelloDigestMismatch)
        );
        assert_eq!(
            verify_client_hello_digest(&record[..record.len() - 1], SECRET, NOW_UNIX).err(),
            Some(FakeTlsError::UnexpectedEof)
        );
        let mut trailing = record.clone();
        trailing.push(0);
        assert_eq!(
            verify_client_hello_digest(&trailing, SECRET, NOW_UNIX).err(),
            Some(FakeTlsError::InvalidClientHello)
        );
        assert_eq!(
            verify_client_hello_digest(&record, &[0_u8; 15], NOW_UNIX).err(),
            Some(FakeTlsError::InvalidSecretLength)
        );
        Ok(())
    }

    #[test]
    fn independent_server_hello_vector_and_tamper_checks() -> Result<(), FakeTlsError> {
        let packet = hex(SERVER_PACKET);
        let client_random = fixed_hex::<32>(CLIENT_RANDOM);
        assert_eq!(
            verify_server_hello(&packet, client_random, SECRET)?,
            packet.len()
        );
        assert_eq!(
            verify_server_hello(&packet, [0_u8; 32], SECRET).err(),
            Some(FakeTlsError::DigestMismatch)
        );
        assert_eq!(
            verify_server_hello(&packet, client_random, &[0x42; 16]).err(),
            Some(FakeTlsError::DigestMismatch)
        );

        let mut tampered = packet.clone();
        tampered[20] ^= 1;
        assert_eq!(
            verify_server_hello(&tampered, client_random, SECRET).err(),
            Some(FakeTlsError::DigestMismatch)
        );
        let mut trailing = packet.clone();
        trailing.push(0);
        assert_eq!(
            verify_server_hello(&trailing, client_random, SECRET).err(),
            Some(FakeTlsError::TrailingData)
        );
        let mut missing_ccs = packet.clone();
        let ccs = [0x14, 0x03, 0x03, 0x00, 0x01, 0x01];
        let ccs_offset = packet
            .windows(ccs.len())
            .position(|window| window == ccs)
            .expect("test packet contains ChangeCipherSpec");
        drop(missing_ccs.drain(ccs_offset..ccs_offset + ccs.len()));
        assert!(verify_server_hello(&missing_ccs, client_random, SECRET).is_err());
        assert!(verify_server_hello(&packet[..20], client_random, SECRET).is_err());
        assert_eq!(
            verify_server_hello(&packet, client_random, &[0_u8; 15]).err(),
            Some(FakeTlsError::InvalidSecretLength)
        );
        Ok(())
    }

    #[test]
    fn excessive_handshake_records_and_unknown_types_fail_closed() -> Result<(), FakeTlsError> {
        let oversized = alloc::vec![0_u8; MAX_SERVER_HELLO_PACKET_BYTES + 1];
        assert_eq!(
            verify_server_hello(&oversized, [0_u8; 32], SECRET).err(),
            Some(FakeTlsError::PacketTooLarge)
        );

        let mut packet = Vec::new();
        let first_data = [0x02_u8; 38];
        encode_record(
            TlsRecordType::Handshake,
            TlsVersion::V12,
            &first_data,
            &mut packet,
        )?;
        for _ in 0..=MAX_FAKE_TLS_HANDSHAKE_RECORDS {
            encode_record(
                TlsRecordType::Handshake,
                TlsVersion::V12,
                &[0x0b],
                &mut packet,
            )?;
        }
        encode_record(
            TlsRecordType::ChangeCipherSpec,
            TlsVersion::V12,
            &[1],
            &mut packet,
        )?;
        encode_record(
            TlsRecordType::Application,
            TlsVersion::V12,
            &[0x14],
            &mut packet,
        )?;
        assert!(verify_server_hello(&packet, [0_u8; 32], SECRET).is_err());

        let unknown = [0x99, 0x03, 0x03, 0, 0];
        let (record, _) = decode_record(&unknown)?.expect("unknown type remains typed");
        assert_eq!(record.record_type, TlsRecordType::Unknown(0x99));
        assert_eq!(
            encode_record(
                record.record_type,
                record.version,
                record.data,
                &mut Vec::new()
            )
            .err(),
            Some(FakeTlsError::UnsupportedRecordType)
        );
        Ok(())
    }
}
