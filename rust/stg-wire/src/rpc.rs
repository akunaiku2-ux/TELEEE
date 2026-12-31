#![forbid(unsafe_code)]

//! Bounded Sans-I/O decoding and typed classification for `rpc_error`.
//!
//! `rpc_error` is an RPC response object, not an outgoing top-level service
//! constructor. This module deliberately does not add it to the outgoing
//! `seq_no` policy table or change nested application dispatch. The raw TL
//! string is retained for callers, while known numeric suffixes are parsed
//! without allocating from attacker-controlled input.

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;

use stg_tl::{Reader, TlString, Writer};

use crate::mtproto::MAX_MESSAGE_BODY_BYTES;
use crate::service::ServiceError;

/// Constructor ID from the pinned `rpc_error#2144ca19` declaration.
pub const RPC_ERROR_CONSTRUCTOR_ID: u32 = 0x2144_ca19;

const FLOOD_WAIT_PREFIX: &[u8] = b"FLOOD_WAIT_";
const MIGRATE_MARKER: &[u8] = b"_MIGRATE_";

/// Typed interpretation of the RPC error name and its optional numeric suffix.
///
/// `Other` retains no separate copy of the name: the original bytes remain
/// available through [`RpcError::error_message`] and [`RpcError::name_bytes`].
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum RpcErrorKind<'a> {
    FloodWait(u32),
    Migrate { name: &'a [u8], parameter: u32 },
    Other,
}

impl fmt::Debug for RpcErrorKind<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FloodWait(parameter) => {
                formatter.debug_tuple("FloodWait").field(parameter).finish()
            }
            Self::Migrate { parameter, .. } => formatter
                .debug_struct("Migrate")
                .field("parameter", parameter)
                .finish(),
            Self::Other => formatter.write_str("Other"),
        }
    }
}

/// One complete `rpc_error` value. The message is borrowed from the input and
/// its original bytes are never discarded, including non-UTF-8 input.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct RpcError<'a> {
    error_code: i32,
    error_message: TlString<'a>,
    kind: RpcErrorKind<'a>,
}

impl<'a> RpcError<'a> {
    pub fn new(error_code: i32, error_message: TlString<'a>) -> Self {
        let kind = classify(error_message.as_bytes());
        Self {
            error_code,
            error_message,
            kind,
        }
    }

    pub const fn error_code(&self) -> i32 {
        self.error_code
    }

    pub fn error_message(&self) -> TlString<'a> {
        self.error_message
    }

    pub const fn kind(&self) -> RpcErrorKind<'a> {
        self.kind
    }

    /// Returns the parsed base name for recognized forms, or the complete raw
    /// message for an unrecognized form.
    pub fn name_bytes(&self) -> &'a [u8] {
        match self.kind {
            RpcErrorKind::FloodWait(_) => b"FLOOD_WAIT",
            RpcErrorKind::Migrate { name, .. } => name,
            RpcErrorKind::Other => self.error_message.as_bytes(),
        }
    }

    /// Returns the numeric suffix for recognized forms, if present.
    pub fn parameter(&self) -> Option<u32> {
        match self.kind {
            RpcErrorKind::FloodWait(parameter) | RpcErrorKind::Migrate { parameter, .. } => {
                Some(parameter)
            }
            RpcErrorKind::Other => None,
        }
    }
}

impl fmt::Debug for RpcError<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RpcError")
            .field("error_code", &self.error_code)
            .field("parameter", &self.parameter())
            .field("error_message", &"<redacted>")
            .finish()
    }
}

fn parse_decimal(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || !bytes.iter().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let mut value = 0_u32;
    for &byte in bytes {
        value = value.checked_mul(10)?.checked_add(u32::from(byte - b'0'))?;
    }
    Some(value)
}

fn parse_migrate(bytes: &[u8]) -> Option<RpcErrorKind<'_>> {
    let index = bytes
        .windows(MIGRATE_MARKER.len())
        .rposition(|window| window == MIGRATE_MARKER)?;
    let name = &bytes[..index];
    // Only an ASCII graphic token can be a recognized migration name. A
    // non-UTF-8 prefix remains `Other` with its original bytes intact.
    if name.is_empty() || !name.iter().all(|byte| byte.is_ascii_graphic()) {
        return None;
    }
    let parameter = parse_decimal(&bytes[index + MIGRATE_MARKER.len()..])?;
    Some(RpcErrorKind::Migrate { name, parameter })
}

fn classify(bytes: &[u8]) -> RpcErrorKind<'_> {
    if let Some(parameter) = bytes
        .strip_prefix(FLOOD_WAIT_PREFIX)
        .and_then(parse_decimal)
    {
        return RpcErrorKind::FloodWait(parameter);
    }
    parse_migrate(bytes).unwrap_or(RpcErrorKind::Other)
}

/// Encodes one complete `rpc_error` without truncating or allocating beyond the
/// MTProto message-body bound. TL `string` and `bytes` share this wire layout;
/// `write_bytes` therefore preserves the original string bytes exactly.
pub fn encode_rpc_error(error: &RpcError<'_>) -> Result<Vec<u8>, ServiceError> {
    if error.error_message.as_bytes().len() > MAX_MESSAGE_BODY_BYTES {
        return Err(ServiceError::BodyTooLarge);
    }
    let mut writer = Writer::with_limit(MAX_MESSAGE_BODY_BYTES);
    writer.write_u32(RPC_ERROR_CONSTRUCTOR_ID)?;
    writer.write_i32(error.error_code)?;
    writer.write_bytes(error.error_message.as_bytes())?;
    Ok(writer.into_inner())
}

/// Decodes exactly one complete `rpc_error`, requiring constructor identity,
/// all fields, zero padding, and exact input consumption.
pub fn decode_rpc_error(input: &[u8]) -> Result<RpcError<'_>, ServiceError> {
    if input.len() > MAX_MESSAGE_BODY_BYTES {
        return Err(ServiceError::BodyTooLarge);
    }
    if input.len() < 4 || input.len() % 4 != 0 {
        return Err(ServiceError::InvalidBody);
    }
    let mut reader = Reader::with_limits(input, MAX_MESSAGE_BODY_BYTES, 64);
    let actual = reader.read_u32()?;
    if actual != RPC_ERROR_CONSTRUCTOR_ID {
        return Err(ServiceError::InvalidConstructor {
            expected: RPC_ERROR_CONSTRUCTOR_ID,
            actual,
        });
    }
    let error_code = reader.read_i32()?;
    let error_message = reader.read_string()?;
    reader.finish()?;
    Ok(RpcError::new(error_code, error_message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use stg_tl::{TlError, generated_constructor_by_name};

    fn text_error(code: i32, message: &'static str) -> RpcError<'static> {
        RpcError::new(code, TlString::from_text(message))
    }

    #[test]
    fn flood_wait_round_trip_preserves_typed_fields() -> Result<(), ServiceError> {
        let error = text_error(429, "FLOOD_WAIT_17");
        assert_eq!(error.error_code(), 429);
        assert_eq!(error.name_bytes(), b"FLOOD_WAIT");
        assert_eq!(error.parameter(), Some(17));
        assert_eq!(error.kind(), RpcErrorKind::FloodWait(17));

        let encoded = encode_rpc_error(&error)?;
        let decoded = decode_rpc_error(&encoded)?;
        assert_eq!(decoded, error);
        assert_eq!(decoded.error_message().as_bytes(), b"FLOOD_WAIT_17");
        Ok(())
    }

    #[test]
    fn migrate_and_unknown_names_remain_available() -> Result<(), ServiceError> {
        let migrate = text_error(400, "PHONE_MIGRATE_5");
        assert_eq!(migrate.name_bytes(), b"PHONE");
        assert_eq!(migrate.parameter(), Some(5));
        assert!(matches!(
            migrate.kind(),
            RpcErrorKind::Migrate { name, parameter: 5 } if name == b"PHONE"
        ));

        let unknown = text_error(400, "CUSTOM_ERROR_7");
        assert_eq!(unknown.kind(), RpcErrorKind::Other);
        assert_eq!(unknown.name_bytes(), b"CUSTOM_ERROR_7");
        assert_eq!(unknown.parameter(), None);
        let encoded = encode_rpc_error(&unknown)?;
        let decoded = decode_rpc_error(&encoded)?;
        assert_eq!(decoded, unknown);
        Ok(())
    }

    #[test]
    fn non_utf8_message_bytes_survive_round_trip() -> Result<(), ServiceError> {
        let raw = [
            0xff, 0xfe, b'_', b'M', b'I', b'G', b'R', b'A', b'T', b'E', b'_', b'2',
        ];
        let error = RpcError::new(400, TlString::new(&raw));
        let encoded = encode_rpc_error(&error)?;
        let decoded = decode_rpc_error(&encoded)?;
        assert_eq!(decoded.error_message().as_bytes(), raw.as_slice());
        assert_eq!(decoded.name_bytes(), raw.as_slice());
        Ok(())
    }

    #[test]
    fn malformed_constructor_fields_and_trailing_bytes_fail_closed() -> Result<(), ServiceError> {
        let encoded = encode_rpc_error(&text_error(400, "AUTH_KEY_UNREGISTERED"))?;

        let mut wrong_constructor = encoded.clone();
        wrong_constructor[..4].copy_from_slice(&0x1122_3344_u32.to_le_bytes());
        assert!(matches!(
            decode_rpc_error(&wrong_constructor),
            Err(ServiceError::InvalidConstructor { .. })
        ));

        let mut trailing = encoded.clone();
        trailing.extend_from_slice(&[0; 4]);
        assert!(matches!(
            decode_rpc_error(&trailing),
            Err(ServiceError::Tl(TlError::TrailingBytes))
        ));

        assert!(decode_rpc_error(&encoded[..encoded.len() - 1]).is_err());
        assert!(decode_rpc_error(&[]).is_err());
        Ok(())
    }

    #[test]
    fn oversized_input_and_numeric_overflow_are_handled_without_truncation() {
        let oversized = vec![0; MAX_MESSAGE_BODY_BYTES + 1];
        assert_eq!(
            decode_rpc_error(&oversized).err(),
            Some(ServiceError::BodyTooLarge)
        );

        let overflow = text_error(400, "FLOOD_WAIT_4294967296");
        assert_eq!(overflow.kind(), RpcErrorKind::Other);
        assert_eq!(overflow.parameter(), None);
        assert_eq!(overflow.name_bytes(), b"FLOOD_WAIT_4294967296");
    }

    #[test]
    fn debug_redacts_the_error_message() {
        let rendered = alloc::format!("{:?}", text_error(400, "PRIVATE_ERROR_DETAIL"));
        assert!(!rendered.contains("PRIVATE_ERROR_DETAIL"));
        assert!(rendered.contains("redacted"));
    }

    #[test]
    fn rpc_error_and_future_salt_keep_distinct_constructor_boundaries() {
        let rpc_error = generated_constructor_by_name("rpc_error").expect("pinned rpc_error");
        let future_salt = generated_constructor_by_name("future_salt").expect("pinned future_salt");
        assert_eq!(rpc_error.id, RPC_ERROR_CONSTRUCTOR_ID);
        assert_ne!(future_salt.id, RPC_ERROR_CONSTRUCTOR_ID);

        // `future_salt` is a bare vector element in `future_salts`; it is not
        // silently promoted to a standalone RPC error or outgoing service RPC.
        let mut bare_element = Vec::new();
        bare_element.extend_from_slice(&future_salt.id.to_le_bytes());
        bare_element.extend_from_slice(&[0; 12]);
        assert!(matches!(
            decode_rpc_error(&bare_element),
            Err(ServiceError::InvalidConstructor { .. })
        ));
    }
}
