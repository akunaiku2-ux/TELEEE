//! Pure DC wire-ID transformations.
//!
//! This module does not select addresses, open sockets, or contact a Test DC.
//! The transformations are deliberately named after the gotd path that defines
//! them; they are not a universal policy for every Telegram connection mode.

use core::fmt;

use crate::TEST_DC_OFFSET;

const MIN_WIRE_DC: i32 = i16::MIN as i32;
const MAX_WIRE_DC: i32 = i16::MAX as i32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DcWireError {
    /// Zero and values outside the signed 16-bit Obfuscated2 DC field are invalid.
    InvalidDataCenter,
    /// A tested transformation exceeds the signed 16-bit wire range.
    Overflow,
}

impl fmt::Display for DcWireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::InvalidDataCenter => {
                "DC wire ID must be a nonzero signed 16-bit value"
            }
            Self::Overflow => {
                "DC wire ID transformation exceeds the signed 16-bit wire range"
            }
        };
        f.write_str(text)
    }
}

/// A signed DC identifier suitable for the Obfuscated2 handshake wire field.
///
/// The logical/account DC remains a separate concept. This type rejects zero and
/// values outside the signed 16-bit field instead of wrapping them to `uint16`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DcWireId(i32);

impl DcWireId {
    pub fn new(value: i32) -> Result<Self, DcWireError> {
        if value == 0 || value < MIN_WIRE_DC || value > MAX_WIRE_DC {
            return Err(DcWireError::InvalidDataCenter);
        }
        Ok(Self(value))
    }

    pub const fn get(self) -> i32 {
        self.0
    }

    /// Returns the signed value expected by the Obfuscated2 `i16` API.
    pub const fn as_i16(self) -> i16 {
        self.0 as i16
    }

    /// Applies gotd `mtProxy.MediaOnly`: positive DC IDs are negated, while an
    /// already-negative ID is left unchanged. This is specific to the MTProxy
    /// resolver path and is not a claim about plain-resolver candidate selection.
    pub fn mtproxy_media_only(self) -> Result<Self, DcWireError> {
        if self.0 > 0 {
            Self::new(-self.0)
        } else {
            Ok(self)
        }
    }

    /// Applies gotd `plain.dialTransport` Test/Obfuscated2 offset behavior:
    /// negative IDs subtract 10000 and nonnegative IDs add 10000. When `test`
    /// is false the original signed ID is returned unchanged. The caller must
    /// invoke this transformation only for an obfuscated handshake.
    pub fn plain_obfuscated_handshake(self, test: bool) -> Result<Self, DcWireError> {
        if !test {
            return Ok(self);
        }
        let adjusted = if self.0 < 0 {
            self.0
                .checked_sub(TEST_DC_OFFSET)
                .ok_or(DcWireError::Overflow)?
        } else {
            self.0
                .checked_add(TEST_DC_OFFSET)
                .ok_or(DcWireError::Overflow)?
        };
        if adjusted == 0 {
            return Err(DcWireError::InvalidDataCenter);
        }
        if adjusted < MIN_WIRE_DC || adjusted > MAX_WIRE_DC {
            return Err(DcWireError::Overflow);
        }
        Ok(Self(adjusted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mtproxy_media_only_negates_only_positive_ids() {
        let positive = DcWireId::new(2).unwrap();
        assert_eq!(positive.mtproxy_media_only().unwrap().get(), -2);

        let negative = DcWireId::new(-2).unwrap();
        assert_eq!(negative.mtproxy_media_only().unwrap().get(), -2);

        let encoded_negative = DcWireId::new(-10_002).unwrap();
        assert_eq!(
            encoded_negative.mtproxy_media_only().unwrap().get(),
            -10_002
        );
    }

    #[test]
    fn plain_obfuscated_test_offset_is_sign_aware() {
        let positive = DcWireId::new(2).unwrap();
        let encoded = positive.plain_obfuscated_handshake(true).unwrap();
        assert_eq!(encoded.get(), 10_002);
        assert_eq!(encoded.as_i16(), 10_002);

        let negative = DcWireId::new(-2).unwrap();
        let encoded = negative.plain_obfuscated_handshake(true).unwrap();
        assert_eq!(encoded.get(), -10_002);
        assert_eq!(encoded.as_i16(), -10_002);

        assert_eq!(
            negative.plain_obfuscated_handshake(false).unwrap().get(),
            -2
        );
        assert_eq!(positive.plain_obfuscated_handshake(false).unwrap().get(), 2);
    }

    #[test]
    fn invalid_and_overflowing_ids_fail_closed() {
        assert_eq!(DcWireId::new(0), Err(DcWireError::InvalidDataCenter));
        assert_eq!(
            DcWireId::new(32_768),
            Err(DcWireError::InvalidDataCenter)
        );
        assert_eq!(
            DcWireId::new(-32_769),
            Err(DcWireError::InvalidDataCenter)
        );

        let maximum = DcWireId::new(32_767).unwrap();
        assert_eq!(
            maximum.plain_obfuscated_handshake(true),
            Err(DcWireError::Overflow)
        );
        let minimum = DcWireId::new(-32_768).unwrap();
        assert_eq!(
            minimum.plain_obfuscated_handshake(true),
            Err(DcWireError::Overflow)
        );
    }
}
