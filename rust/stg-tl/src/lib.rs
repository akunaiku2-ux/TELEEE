#![no_std]
#![forbid(unsafe_code)]

//! Bounded TL primitive codec. The schema generator is a separate host crate.
//!
//! This module deliberately performs no I/O and no allocation based on an
//! unchecked network length. G1 adds generated constructors on top of these primitives.

extern crate alloc;

/// Constructor identity generated from the pinned schemas during the host build.
/// Field-level typed serialization is deliberately a separate runtime increment.
pub mod generated {
    include!(concat!(env!("OUT_DIR"), "/tl_constructors.rs"));
}

mod typed;

pub use generated::{
    GENERATED_SCHEMA_LAYER, GeneratedCategory, GeneratedConstructor, GeneratedParameter,
    GeneratedParameterKind, GeneratedType, GeneratedTypeKind, GeneratedWireKind,
    generated_constructor_by_id, generated_constructor_by_name, generated_type,
};
pub use typed::{TlField, TlGenerics, TlObject};

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

pub const MAX_TL_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_VECTOR_ELEMENTS: usize = 1_000_000;
pub const TL_VECTOR_CONSTRUCTOR_ID: u32 = 0x1cb5_c415;
pub const TL_BOOL_TRUE_CONSTRUCTOR_ID: u32 = 0x9972_75b5;
pub const TL_BOOL_FALSE_CONSTRUCTOR_ID: u32 = 0xbc79_9737;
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
    InvalidConstructor,
    TypeMismatch,
    MissingField,
    UnknownField,
    DuplicateField,
    MissingGeneric,
    InvalidGeneric,
    FlagMismatch,
    IncompleteFlagGroup,
    UnknownFlagBits,
    InvalidRepeatLength,
    InvalidResultType,
    UnsupportedType,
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
            Self::InvalidConstructor => "unexpected TL constructor ID",
            Self::TypeMismatch => "TL value does not match the requested type",
            Self::MissingField => "required TL constructor field is missing",
            Self::UnknownField => "unknown TL constructor field",
            Self::DuplicateField => "duplicate TL constructor field",
            Self::MissingGeneric => "TL generic type binding is missing",
            Self::InvalidGeneric => "TL generic type binding is invalid",
            Self::FlagMismatch => "TL conditional field has no matching flags word",
            Self::IncompleteFlagGroup => "TL flag presence group is incomplete",
            Self::UnknownFlagBits => "TL flags word contains undeclared bits",
            Self::InvalidRepeatLength => "TL repeated value has the wrong length",
            Self::InvalidResultType => "TL constructor result does not match the requested type",
            Self::UnsupportedType => "TL type is not supported by this codec",
        };
        f.write_str(text)
    }
}

/// Primitive and vector types understood by the bounded TL codec.
///
/// `Vector` writes the boxed `vector#1cb5c415` constructor; `BareVector`
/// writes only the element count. Generated constructor types can build on this
/// codec without changing these wire rules.
#[derive(Clone, Debug, PartialEq)]
pub enum TlType {
    Int,
    Long,
    Double,
    Int128,
    Int256,
    Bool,
    /// Void-like bare lowercase `true`; use `Named("True")` for boxed `True`.
    True,
    String,
    Bytes,
    Vector(Box<TlType>),
    BareVector(Box<TlType>),
    Named(String),
    Generic(String),
    Repeat(usize, Box<TlType>),
    /// Any generated constructor. Dynamic scalar values use their boxed
    /// constructor IDs; dynamic vectors use constructor-valued elements unless
    /// a `t` binding explicitly supplies the element type.
    Object,
}

impl TlType {
    pub fn vector(element: Self) -> Self {
        Self::Vector(Box::new(element))
    }

    pub fn bare_vector(element: Self) -> Self {
        Self::BareVector(Box::new(element))
    }

    pub fn named(name: impl Into<String>) -> Self {
        Self::Named(name.into())
    }

    pub fn generic(name: impl Into<String>) -> Self {
        Self::Generic(name.into())
    }

    pub fn repeat(count: usize, element: Self) -> Self {
        Self::Repeat(count, Box::new(element))
    }
}

/// A typed value used by `Reader::read_value` and `Writer::write_value`.
/// Strings retain their original bytes, including non-UTF-8 input.
#[derive(Clone, PartialEq)]
pub enum TlValue<'a> {
    Int(i32),
    Long(i64),
    Double(f64),
    Int128([u8; 16]),
    Int256([u8; 32]),
    Bool(bool),
    /// Bare lowercase `true`, or the boxed `true#3fedd339` constructor when
    /// used through the `True`/constructor APIs.
    True,
    /// The boxed `null#56730bcc` constructor.
    Null,
    String(TlString<'a>),
    Bytes(&'a [u8]),
    Vector(Vec<TlValue<'a>>),
    Object(TlObject<'a>),
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub struct TlString<'a> {
    bytes: &'a [u8],
}

impl fmt::Debug for TlString<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TlString(<redacted>)")
    }
}

impl fmt::Debug for TlValue<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(value) => formatter.debug_tuple("Int").field(value).finish(),
            Self::Long(value) => formatter.debug_tuple("Long").field(value).finish(),
            Self::Double(value) => formatter.debug_tuple("Double").field(value).finish(),
            Self::Int128(_) => formatter.write_str("Int128(<redacted>)"),
            Self::Int256(_) => formatter.write_str("Int256(<redacted>)"),
            Self::Bool(value) => formatter.debug_tuple("Bool").field(value).finish(),
            Self::True => formatter.write_str("True"),
            Self::Null => formatter.write_str("Null"),
            Self::String(_) => formatter.write_str("String(<redacted>)"),
            Self::Bytes(_) => formatter.write_str("Bytes(<redacted>)"),
            Self::Vector(values) => formatter.debug_tuple("Vector").field(values).finish(),
            Self::Object(object) => formatter.debug_tuple("Object").field(object).finish(),
        }
    }
}

impl<'a> TlString<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    pub fn from_text(value: &'a str) -> Self {
        Self {
            bytes: value.as_bytes(),
        }
    }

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
        let len = if self.input.len() < self.max_bytes {
            self.input.len()
        } else {
            self.max_bytes
        };
        len.saturating_sub(self.position)
    }

    pub const fn position(&self) -> usize {
        self.position
    }

    pub fn read_u8(&mut self) -> Result<u8, TlError> {
        if self.position >= self.max_bytes {
            return Err(TlError::AllocationTooLarge);
        }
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

    pub fn read_u32(&mut self) -> Result<u32, TlError> {
        let bytes = self.take_array::<4>()?;
        Ok(u32::from_le_bytes(bytes))
    }

    /// Reads a constructor ID using only the generated pinned-schema registry.
    /// Unknown or ambiguous IDs are rejected; field decoding is not implied.
    pub fn read_constructor(&mut self) -> Result<&'static GeneratedConstructor, TlError> {
        let id = self.read_u32()?;
        generated_constructor_by_id(id).ok_or(TlError::InvalidConstructor)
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
        if end > self.max_bytes {
            return Err(TlError::AllocationTooLarge);
        }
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
        if self.position >= self.max_bytes {
            return Err(TlError::AllocationTooLarge);
        }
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
        if header_end > self.max_bytes {
            return Err(TlError::AllocationTooLarge);
        }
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

    /// Reads exactly `length` bytes without interpreting a TL string/bytes
    /// length prefix. This is for already length-delimited protocol fields such
    /// as `message.bytes`; it does not add padding or copy the input.
    pub fn read_raw(&mut self, length: usize) -> Result<&'a [u8], TlError> {
        let end = self
            .position
            .checked_add(length)
            .ok_or(TlError::LengthOverflow)?;
        if end > self.max_bytes {
            return Err(TlError::AllocationTooLarge);
        }
        let slice = self
            .input
            .get(self.position..end)
            .ok_or(TlError::UnexpectedEof)?;
        self.position = end;
        Ok(slice)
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
        if padded_end > self.max_bytes {
            return Err(TlError::AllocationTooLarge);
        }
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

    /// Decodes one value according to its TL type. Boxed vectors consume the
    /// vector constructor ID; bare vectors do not. Nested vectors are depth-bound.
    pub fn read_value(&mut self, ty: &TlType) -> Result<TlValue<'a>, TlError> {
        self.read_value_with_generics(ty, &TlGenerics::new())
    }

    /// Reads a vector count without pre-allocating attacker-controlled capacity.
    pub fn read_vector_length(&mut self) -> Result<usize, TlError> {
        let length = self.read_i32()?;
        if length < 0 {
            return Err(TlError::NegativeVectorLength);
        }
        let count = usize::try_from(length).map_err(|_| TlError::InvalidLength)?;
        if count > MAX_VECTOR_ELEMENTS {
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
        if self.input.len() > self.max_bytes {
            Err(TlError::AllocationTooLarge)
        } else if self.remaining() == 0 {
            Ok(())
        } else {
            Err(TlError::TrailingBytes)
        }
    }
}

pub struct Writer {
    output: Vec<u8>,
    max_bytes: usize,
    depth: usize,
    max_depth: usize,
}

impl Writer {
    pub fn new() -> Self {
        Self::with_limit(MAX_TL_BYTES)
    }

    pub fn with_limit(max_bytes: usize) -> Self {
        Self::with_limits(max_bytes, 64)
    }

    pub fn with_limits(max_bytes: usize, max_depth: usize) -> Self {
        Self {
            output: Vec::new(),
            max_bytes: max_bytes.min(MAX_TL_BYTES),
            depth: 0,
            max_depth: max_depth.min(64),
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.output
    }

    pub fn into_inner(self) -> Vec<u8> {
        self.output
    }

    pub(crate) fn truncate(&mut self, len: usize) {
        self.output.truncate(len);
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

    pub fn write_u32(&mut self, value: u32) -> Result<(), TlError> {
        self.reserve(4)?;
        self.output.extend_from_slice(&value.to_le_bytes());
        Ok(())
    }

    /// Writes a constructor ID looked up in the generated pinned-schema registry.
    pub fn write_constructor(&mut self, name: &str) -> Result<(), TlError> {
        let constructor = generated_constructor_by_name(name).ok_or(TlError::InvalidConstructor)?;
        self.write_u32(constructor.id)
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

    /// Appends already encoded bytes without adding a TL length prefix or
    /// padding. The writer's aggregate byte limit still applies.
    pub fn write_raw(&mut self, value: &[u8]) -> Result<(), TlError> {
        self.reserve(value.len())?;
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

    /// Encodes one value according to its TL type. The value variant must match
    /// the requested type; vector nesting uses the same depth bound as decoding.
    pub fn write_value(&mut self, ty: &TlType, value: &TlValue<'_>) -> Result<(), TlError> {
        self.write_value_with_generics(ty, value, &TlGenerics::new())
    }

    pub(crate) fn enter(&mut self) -> Result<(), TlError> {
        if self.depth >= self.max_depth {
            return Err(TlError::DepthExceeded);
        }
        self.depth = self.depth.checked_add(1).ok_or(TlError::DepthExceeded)?;
        Ok(())
    }

    pub(crate) fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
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
    fn raw_slices_are_bounded_and_do_not_add_a_length_prefix() -> Result<(), TlError> {
        let mut writer = Writer::with_limit(8);
        writer.write_u32(0x1122_3344)?;
        writer.write_raw(&[0xaa, 0xbb])?;
        assert_eq!(writer.as_slice(), &[0x44, 0x33, 0x22, 0x11, 0xaa, 0xbb]);
        assert_eq!(writer.write_raw(&[0; 3]), Err(TlError::AllocationTooLarge));

        let bytes = writer.into_inner();
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.read_u32()?, 0x1122_3344);
        assert_eq!(reader.read_raw(2)?, &[0xaa, 0xbb]);
        assert_eq!(reader.read_raw(1), Err(TlError::UnexpectedEof));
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

    #[test]
    fn typed_primitives_round_trip() -> Result<(), TlError> {
        let mut writer = Writer::new();
        writer.write_value(&TlType::Int, &TlValue::Int(-42))?;
        writer.write_value(&TlType::Long, &TlValue::Long(0x0102_0304_0506_0708))?;
        writer.write_value(&TlType::Double, &TlValue::Double(1.5))?;
        writer.write_value(&TlType::Int128, &TlValue::Int128([3; 16]))?;
        writer.write_value(&TlType::Int256, &TlValue::Int256([4; 32]))?;
        writer.write_value(&TlType::Bool, &TlValue::Bool(true))?;
        writer.write_value(&TlType::Bool, &TlValue::Bool(false))?;
        writer.write_value(
            &TlType::String,
            &TlValue::String(TlString::from_text("Telegram")),
        )?;
        writer.write_value(&TlType::Bytes, &TlValue::Bytes(b"raw"))?;
        let bytes = writer.into_inner();
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.read_value(&TlType::Int)?, TlValue::Int(-42));
        assert_eq!(
            reader.read_value(&TlType::Long)?,
            TlValue::Long(0x0102_0304_0506_0708)
        );
        assert_eq!(reader.read_value(&TlType::Double)?, TlValue::Double(1.5));
        assert_eq!(
            reader.read_value(&TlType::Int128)?,
            TlValue::Int128([3; 16])
        );
        assert_eq!(
            reader.read_value(&TlType::Int256)?,
            TlValue::Int256([4; 32])
        );
        assert_eq!(reader.read_value(&TlType::Bool)?, TlValue::Bool(true));
        assert_eq!(reader.read_value(&TlType::Bool)?, TlValue::Bool(false));
        assert_eq!(
            reader.read_value(&TlType::String)?,
            TlValue::String(TlString::from_text("Telegram"))
        );
        assert_eq!(reader.read_value(&TlType::Bytes)?, TlValue::Bytes(b"raw"));
        reader.finish()
    }

    #[test]
    fn boxed_and_bare_vectors_have_distinct_wire_forms() -> Result<(), TlError> {
        let value = TlValue::Vector(vec![TlValue::Int(1), TlValue::Int(-2)]);
        let boxed_type = TlType::vector(TlType::Int);
        let bare_type = TlType::bare_vector(TlType::Int);
        let mut boxed_writer = Writer::new();
        boxed_writer.write_value(&boxed_type, &value)?;
        let boxed = boxed_writer.into_inner();
        assert_eq!(&boxed[..4], &TL_VECTOR_CONSTRUCTOR_ID.to_le_bytes());
        assert_eq!(&boxed[4..8], &2_i32.to_le_bytes());

        let mut bare_writer = Writer::new();
        bare_writer.write_value(&bare_type, &value)?;
        let bare = bare_writer.into_inner();
        assert_eq!(&bare[..4], &2_i32.to_le_bytes());
        assert_ne!(&bare[..4], &TL_VECTOR_CONSTRUCTOR_ID.to_le_bytes());

        let mut boxed_reader = Reader::new(&boxed);
        assert_eq!(boxed_reader.read_value(&boxed_type)?, value);
        boxed_reader.finish()?;
        let mut bare_reader = Reader::new(&bare);
        assert_eq!(bare_reader.read_value(&bare_type)?, value);
        bare_reader.finish()
    }

    #[test]
    fn bool_and_type_errors_fail_closed() -> Result<(), TlError> {
        let mut writer = Writer::new();
        writer.write_value(&TlType::Bool, &TlValue::Bool(true))?;
        writer.write_value(&TlType::Bool, &TlValue::Bool(false))?;
        let bytes = writer.into_inner();
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.read_value(&TlType::Bool)?, TlValue::Bool(true));
        assert_eq!(reader.read_value(&TlType::Bool)?, TlValue::Bool(false));
        reader.finish()?;

        let invalid = 0x1234_5678_u32.to_le_bytes();
        let mut invalid_reader = Reader::new(&invalid);
        assert_eq!(
            invalid_reader.read_value(&TlType::Bool),
            Err(TlError::InvalidConstructor)
        );
        let mut writer = Writer::new();
        assert_eq!(
            writer.write_value(&TlType::Int, &TlValue::Long(1)),
            Err(TlError::TypeMismatch)
        );
        Ok(())
    }

    #[test]
    fn non_utf8_string_bytes_are_preserved() -> Result<(), TlError> {
        let input = [0xff, b'a'];
        let value = TlValue::String(TlString::new(&input));
        let mut writer = Writer::new();
        writer.write_value(&TlType::String, &value)?;
        let bytes = writer.into_inner();
        let mut reader = Reader::new(&bytes);
        let decoded = reader.read_value(&TlType::String)?;
        assert_eq!(decoded, value);
        if let TlValue::String(string) = decoded {
            assert_eq!(string.as_bytes(), &input);
            assert_eq!(string.to_string_lossy(), "\u{fffd}a");
        }
        reader.finish()
    }

    #[test]
    fn typed_vectors_enforce_depth_on_both_sides() -> Result<(), TlError> {
        let nested_type = TlType::vector(TlType::vector(TlType::Int));
        let value = TlValue::Vector(vec![TlValue::Vector(vec![TlValue::Int(1)])]);
        let mut limited_writer = Writer::with_limits(1024, 1);
        assert_eq!(
            limited_writer.write_value(&nested_type, &value),
            Err(TlError::DepthExceeded)
        );

        let mut writer = Writer::new();
        writer.write_value(&nested_type, &value)?;
        let bytes = writer.into_inner();
        let mut limited_reader = Reader::with_limits(&bytes, 1024, 1);
        assert_eq!(
            limited_reader.read_value(&nested_type),
            Err(TlError::DepthExceeded)
        );
        Ok(())
    }

    #[test]
    fn generated_constructor_ids_round_trip_and_reject_unknown_names() -> Result<(), TlError> {
        let expected =
            generated_constructor_by_name("boolTrue").ok_or(TlError::InvalidConstructor)?;
        let mut writer = Writer::new();
        writer.write_constructor("boolTrue")?;
        assert_eq!(writer.as_slice(), &0x9972_75b5_u32.to_le_bytes());
        let bytes = writer.into_inner();
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.read_constructor()?, expected);
        reader.finish()?;

        let mut writer = Writer::new();
        assert_eq!(
            writer.write_constructor("not.aConstructor"),
            Err(TlError::InvalidConstructor)
        );
        let unknown = 0x1234_5678_u32.to_le_bytes();
        let mut reader = Reader::new(&unknown);
        assert_eq!(reader.read_constructor(), Err(TlError::InvalidConstructor));

        #[cfg(feature = "bot-worker")]
        assert!(generated_constructor_by_name("upload.getFile").is_some());
        #[cfg(feature = "drive-only")]
        assert!(generated_constructor_by_name("auth.signIn").is_some());
        #[cfg(feature = "chat-full")]
        assert!(generated_constructor_by_name("messages.getDialogs").is_some());
        #[cfg(all(feature = "bot-worker", feature = "drive-only"))]
        assert!(
            generated_constructor_by_name("upload.getFile").is_some()
                && generated_constructor_by_name("auth.signIn").is_some()
        );
        Ok(())
    }

    #[cfg(feature = "bot-worker")]
    #[test]
    fn auth_key_handshake_constructor_ids_match_pinned_schema() -> Result<(), TlError> {
        let request = generated_constructor_by_name("req_pq_multi")
            .ok_or(TlError::InvalidConstructor)?;
        let response = generated_constructor_by_name("resPQ")
            .ok_or(TlError::InvalidConstructor)?;
        assert_eq!(request.id, 0xbe7e_8ef1);
        assert_eq!(response.id, 0x0516_2463);
        Ok(())
    }
}
