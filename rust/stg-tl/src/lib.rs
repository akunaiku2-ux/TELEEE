#![no_std]
#![forbid(unsafe_code)]

//! Bounded TL primitive codec. The schema generator is a separate host crate.
//!
//! This module deliberately performs no I/O and no allocation based on an
//! unchecked network length. G1 adds generated constructors on top of these primitives.

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

pub const MAX_TL_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_VECTOR_ELEMENTS: usize = 1_000_000;
const MAX_THREE_BYTE_LENGTH: usize = 0x00ff_ffff;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TlError {
    UnexpectedEof,
    InvalidLength,
    LengthOverflow,
    AllocationTooLarge,
    AllocationFailed,
    TrailingBytes,
    NegativeVectorLength,
    TooManyVectorElements,
    NonZeroPadding,
    DepthExceeded,
}

impl fmt::Display for TlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::UnexpectedEof => "truncated TL value",
            Self::InvalidLength => "invalid TL length",
            Self::LengthOverflow => "TL length overflow",
            Self::AllocationTooLarge => "TL allocation exceeds the configured limit",
            Self::AllocationFailed => "TL allocation failed",
            Self::TrailingBytes => "trailing bytes after TL value",
            Self::NegativeVectorLength => "negative TL vector length",
            Self::TooManyVectorElements => "TL vector element limit exceeded",
            Self::NonZeroPadding => "non-zero TL padding",
            Self::DepthExceeded => "TL nesting depth limit exceeded",
        };
        f.write_str(text)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TlString<'a> {
    bytes: &'a [u8],
}

impl<'a> TlString<'a> {
    pub const fn as_bytes(self) -> &'a [u8] {
        self.bytes
    }

    /// Returns a lossy display view without discarding the original bytes.
    pub fn to_string_lossy(self) -> String {
        String::from_utf8_lossy(self.bytes).into_owned()
    }
}

pub struct Reader<'a> {
    input: &'a [u8],
    position: usize,
    max_bytes: usize,
    depth: usize,
    max_depth: usize,
}

impl<'a> Reader<'a> {
    pub const fn new(input: &'a [u8]) -> Self {
        Self::with_limits(input, MAX_TL_BYTES, 64)
    }

    pub const fn with_limits(input: &'a [u8], max_bytes: usize, max_depth: usize) -> Self {
        Self {
            input,
            position: 0,
            max_bytes: if max_bytes > MAX_TL_BYTES {
                MAX_TL_BYTES
            } else {
                max_bytes
            },
            depth: 0,
            max_depth: if max_depth > 64 { 64 } else { max_depth },
        }
    }

    pub const fn remaining(&self) -> usize {
        self.input.len().saturating_sub(self.position)
    }

    pub const fn position(&self) -> usize {
        self.position
    }

    pub fn read_u8(&mut self) -> Result<u8, TlError> {
        let byte = self
            .input
            .get(self.position)
            .copied()
            .ok_or(TlError::UnexpectedEof)?;
        self.position = self
            .position
            .checked_add(1)
            .ok_or(TlError::LengthOverflow)?;
        Ok(byte)
    }

    pub fn read_i32(&mut self) -> Result<i32, TlError> {
        let bytes = self.take_array::<4>()?;
        Ok(i32::from_le_bytes(bytes))
    }

    pub fn read_i64(&mut self) -> Result<i64, TlError> {
        let bytes = self.take_array::<8>()?;
        Ok(i64::from_le_bytes(bytes))
    }

    pub fn read_f64(&mut self) -> Result<f64, TlError> {
        let bytes = self.take_array::<8>()?;
        Ok(f64::from_le_bytes(bytes))
    }

    pub fn read_int128(&mut self) -> Result<[u8; 16], TlError> {
        self.take_array::<16>()
    }

    pub fn read_int256(&mut self) -> Result<[u8; 32], TlError> {
        self.take_array::<32>()
    }

    fn take_array<const N: usize>(&mut self) -> Result<[u8; N], TlError> {
        let end = self
            .position
            .checked_add(N)
            .ok_or(TlError::LengthOverflow)?;
        let slice = self
            .input
            .get(self.position..end)
            .ok_or(TlError::UnexpectedEof)?;
        let mut output = [0_u8; N];
        output.copy_from_slice(slice);
        self.position = end;
        Ok(output)
    }

    fn length_prefix(&self) -> Result<(usize, usize), TlError> {
        let first = *self
            .input
            .get(self.position)
            .ok_or(TlError::UnexpectedEof)?;
        if first == 0xff {
            return Err(TlError::InvalidLength);
        }
        if first != 0xfe {
            return Ok((1, usize::from(first)));
        }
        let header_end = self
            .position
            .checked_add(4)
            .ok_or(TlError::LengthOverflow)?;
        let header = self
            .input
            .get(self.position..header_end)
            .ok_or(TlError::UnexpectedEof)?;
        let length = usize::from(header[1])
            .checked_add(usize::from(header[2]) << 8)
            .and_then(|value| value.checked_add(usize::from(header[3]) << 16))
            .ok_or(TlError::LengthOverflow)?;
        if length < 254 {
            return Err(TlError::InvalidLength);
        }
        Ok((4, length))
    }

    pub fn read_bytes(&mut self) -> Result<&'a [u8], TlError> {
        let (header_len, length) = self.length_prefix()?;
        if length > self.max_bytes || length > MAX_THREE_BYTE_LENGTH {
            return Err(TlError::AllocationTooLarge);
        }
        let data_start = self
            .position
            .checked_add(header_len)
            .ok_or(TlError::LengthOverflow)?;
        let data_end = data_start
            .checked_add(length)
            .ok_or(TlError::LengthOverflow)?;
        // TL padding is relative to the start of this bytes value, not to the
        // absolute position of the enclosing message.
        let encoded_len = header_len
            .checked_add(length)
            .ok_or(TlError::LengthOverflow)?;
        let padded_len = encoded_len
            .checked_add(3)
            .map(|value| value & !3)
            .ok_or(TlError::LengthOverflow)?;
        let padded_end = self
            .position
            .checked_add(padded_len)
            .ok_or(TlError::LengthOverflow)?;
        let data = self
            .input
            .get(data_start..data_end)
            .ok_or(TlError::UnexpectedEof)?;
        let padding = self
            .input
            .get(data_end..padded_end)
            .ok_or(TlError::UnexpectedEof)?;
        if padding.iter().any(|byte| *byte != 0) {
            return Err(TlError::NonZeroPadding);
        }
        self.position = padded_end;
        Ok(data)
    }

    pub fn read_string(&mut self) -> Result<TlString<'a>, TlError> {
        self.read_bytes().map(|bytes| TlString { bytes })
    }

    /// Reads a vector count without pre-allocating attacker-controlled capacity.
    pub fn read_vector_length(&mut self) -> Result<usize, TlError> {
        let length = self.read_i32()?;
        if length < 0 {
            return Err(TlError::NegativeVectorLength);
        }
        let count = usize::try_from(length).map_err(|_| TlError::InvalidLength)?;
        if count > MAX_VECTOR_ELEMENTS || count > self.remaining() {
            return Err(TlError::TooManyVectorElements);
        }
        Ok(count)
    }

    pub fn enter(&mut self) -> Result<(), TlError> {
        if self.depth >= self.max_depth {
            return Err(TlError::DepthExceeded);
        }
        self.depth = self.depth.checked_add(1).ok_or(TlError::DepthExceeded)?;
        Ok(())
    }

    pub fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    pub fn finish(self) -> Result<(), TlError> {
        if self.remaining() == 0 {
            Ok(())
        } else {
            Err(TlError::TrailingBytes)
        }
    }
}

pub struct Writer {
    output: Vec<u8>,
    max_bytes: usize,
}

impl Writer {
    pub fn new() -> Self {
        Self::with_limit(MAX_TL_BYTES)
    }

    pub fn with_limit(max_bytes: usize) -> Self {
        Self {
            output: Vec::new(),
            max_bytes: max_bytes.min(MAX_TL_BYTES),
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.output
    }

    pub fn into_inner(self) -> Vec<u8> {
        self.output
    }

    fn reserve(&mut self, additional: usize) -> Result<(), TlError> {
        let new_len = self
            .output
            .len()
            .checked_add(additional)
            .ok_or(TlError::LengthOverflow)?;
        if new_len > self.max_bytes {
            return Err(TlError::AllocationTooLarge);
        }
        self.output
            .try_reserve(additional)
            .map_err(|_| TlError::AllocationFailed)?;
        Ok(())
    }

    pub fn write_u8(&mut self, value: u8) -> Result<(), TlError> {
        self.reserve(1)?;
        self.output.push(value);
        Ok(())
    }

    pub fn write_i32(&mut self, value: i32) -> Result<(), TlError> {
        self.reserve(4)?;
        self.output.extend_from_slice(&value.to_le_bytes());
        Ok(())
    }

    pub fn write_i64(&mut self, value: i64) -> Result<(), TlError> {
        self.reserve(8)?;
        self.output.extend_from_slice(&value.to_le_bytes());
        Ok(())
    }

    pub fn write_f64(&mut self, value: f64) -> Result<(), TlError> {
        self.reserve(8)?;
        self.output.extend_from_slice(&value.to_le_bytes());
        Ok(())
    }

    pub fn write_int128(&mut self, value: &[u8; 16]) -> Result<(), TlError> {
        self.reserve(16)?;
        self.output.extend_from_slice(value);
        Ok(())
    }

    pub fn write_int256(&mut self, value: &[u8; 32]) -> Result<(), TlError> {
        self.reserve(32)?;
        self.output.extend_from_slice(value);
        Ok(())
    }

    pub fn write_bytes(&mut self, value: &[u8]) -> Result<(), TlError> {
        if value.len() > MAX_THREE_BYTE_LENGTH {
            return Err(TlError::LengthOverflow);
        }
        let header_len = if value.len() <= 253 { 1 } else { 4 };
        let padded_len = value
            .len()
            .checked_add(header_len)
            .and_then(|length| length.checked_add(3))
            .map(|length| length & !3)
            .ok_or(TlError::LengthOverflow)?;
        self.reserve(padded_len)?;
        if value.len() <= 253 {
            self.output.push(value.len() as u8);
        } else {
            self.output.push(0xfe);
            self.output.push(value.len() as u8);
            self.output.push((value.len() >> 8) as u8);
            self.output.push((value.len() >> 16) as u8);
        }
        self.output.extend_from_slice(value);
        let padding = padded_len - header_len - value.len();
        for _ in 0..padding {
            self.output.push(0);
        }
        Ok(())
    }

    pub fn write_string(&mut self, value: &str) -> Result<(), TlError> {
        self.write_bytes(value.as_bytes())
    }

    pub fn write_vector_length(&mut self, count: usize) -> Result<(), TlError> {
        if count > MAX_VECTOR_ELEMENTS || count > i32::MAX as usize {
            return Err(TlError::TooManyVectorElements);
        }
        self.write_i32(count as i32)
    }
}

impl Default for Writer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn primitive_round_trip() -> Result<(), TlError> {
        let mut writer = Writer::new();
        writer.write_i32(-42)?;
        writer.write_i64(0x0102_0304_0506_0708)?;
        writer.write_string("Telegram")?;
        let bytes = writer.into_inner();
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.read_i32()?, -42);
        assert_eq!(reader.read_i64()?, 0x0102_0304_0506_0708);
        assert_eq!(reader.read_string()?.to_string_lossy(), "Telegram");
        reader.finish()
    }

    #[test]
    fn long_string_uses_three_byte_length() -> Result<(), TlError> {
        let input = vec![7_u8; 254];
        let mut writer = Writer::new();
        writer.write_bytes(&input)?;
        let bytes = writer.into_inner();
        assert_eq!(bytes.first(), Some(&0xfe));
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.read_bytes()?, input.as_slice());
        reader.finish()
    }

    #[test]
    fn truncated_and_trailing_inputs_are_rejected() -> Result<(), TlError> {
        let mut reader = Reader::new(&[0xfe, 1, 0]);
        assert_eq!(reader.read_bytes(), Err(TlError::UnexpectedEof));
        let bytes = [1, b'x', 0, 0, 9];
        let mut reader = Reader::new(&bytes);
        let _ = reader.read_bytes()?;
        assert_eq!(reader.finish(), Err(TlError::TrailingBytes));
        Ok(())
    }

    #[test]
    fn vector_count_is_bounded_before_allocation() {
        let negative = (-1_i32).to_le_bytes();
        let mut reader = Reader::new(&negative);
        assert_eq!(
            reader.read_vector_length(),
            Err(TlError::NegativeVectorLength)
        );
        let too_many = i32::MAX.to_le_bytes();
        let mut reader = Reader::new(&too_many);
        assert_eq!(
            reader.read_vector_length(),
            Err(TlError::TooManyVectorElements)
        );
    }

    #[test]
    fn writer_limit_is_enforced() -> Result<(), TlError> {
        let mut writer = Writer::with_limit(4);
        assert_eq!(writer.write_i64(1), Err(TlError::AllocationTooLarge));
        Ok(())
    }

    #[test]
    fn string_padding_is_relative_to_the_value() -> Result<(), TlError> {
        let mut writer = Writer::new();
        writer.write_u8(9)?;
        writer.write_bytes(b"abc")?;
        let bytes = writer.into_inner();
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.read_u8()?, 9);
        assert_eq!(reader.read_bytes()?, b"abc");
        reader.finish()
    }

    #[test]
    fn reserved_and_non_canonical_lengths_are_rejected() {
        let mut reserved = Reader::new(&[0xff]);
        assert_eq!(reserved.read_bytes(), Err(TlError::InvalidLength));
        let mut non_canonical = Reader::new(&[0xfe, 1, 0, 0, b'x', 0, 0, 0]);
        assert_eq!(non_canonical.read_bytes(), Err(TlError::InvalidLength));
    }
}
