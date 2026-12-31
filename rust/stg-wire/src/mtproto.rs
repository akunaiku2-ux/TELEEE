#![forbid(unsafe_code)]

//! Manual MTProto service-object codecs and bounded receive metadata.
//!
//! The API schema and the MTProto service schema are deliberately separate.
//! In particular, the API already has a constructor named `message` with a
//! different ID, so these objects are not merged into the generated API
//! registry. `Object` payloads remain opaque bytes when their wire length is
//! explicit; no unknown constructor is guessed or silently discarded.

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;

use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZFlush, MZStatus};
use stg_tl::{Reader, TlError, Writer};

pub const RPC_RESULT_CONSTRUCTOR_ID: u32 = 0xf35c_6d01;
pub const MESSAGE_CONSTRUCTOR_ID: u32 = 0x5bb8_e511;
pub const MSG_CONTAINER_CONSTRUCTOR_ID: u32 = 0x73f1_f8dc;
pub const MSG_COPY_CONSTRUCTOR_ID: u32 = 0xe060_46b2;
pub const GZIP_PACKED_CONSTRUCTOR_ID: u32 = 0x3072_cfa1;
pub const MSGS_ACK_CONSTRUCTOR_ID: u32 = 0x62d6_b459;

/// Conservative local limit from the G1 master prompt. It is not a claim
/// about a server configuration or a live Test DC result.
pub const MAX_CONTAINER_MESSAGES: usize = 1_020;
pub const MAX_CONTAINER_BYTES: usize = 1024 * 1024;
pub const MAX_MESSAGE_BODY_BYTES: usize = 1024 * 1024;
pub const MAX_GZIP_DECOMPRESSED_BYTES: usize = 32 * 1024 * 1024;
/// Keep at least the 500 identifiers required by the protocol increment.
pub const REPLAY_WINDOW_MESSAGES: usize = 500;
const REPLAY_BUFFER_CAPACITY: usize = REPLAY_WINDOW_MESSAGES * 2;

const MIN_MESSAGE_BYTES: usize = 20;
const MESSAGE_HEADER_BYTES: usize = 16;
const CONSTRUCTOR_BYTES: usize = 4;
const GZIP_FIXED_HEADER_BYTES: usize = 10;
const GZIP_TRAILER_BYTES: usize = 8;
const GZIP_INFLATE_CHUNK_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MtprotoError {
    Tl(TlError),
    InvalidConstructor { expected: u32, actual: u32 },
    InvalidMessageLength,
    MessageTooLarge,
    TooManyMessages,
    ContainerTooLarge,
    NestedContainer,
    InvalidContainerMessageId,
    InvalidContainerSeqNo,
    InvalidSeqNo,
    InvalidMessageId,
    UnsupportedConstructor(u32),
    InvalidGzip,
    GzipTooLarge,
    GzipChecksumMismatch,
}

impl fmt::Display for MtprotoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tl(error) => write!(f, "TL error: {error}"),
            Self::InvalidConstructor { expected, actual } => write!(
                f,
                "unexpected MTProto constructor: expected {expected:#010x}, got {actual:#010x}"
            ),
            Self::InvalidMessageLength => f.write_str("invalid MTProto message body length"),
            Self::MessageTooLarge => f.write_str("MTProto message body exceeds its local limit"),
            Self::TooManyMessages => f.write_str("MTProto container exceeds its message limit"),
            Self::ContainerTooLarge => f.write_str("MTProto container exceeds its byte limit"),
            Self::NestedContainer => f.write_str("nested MTProto containers are not allowed"),
            Self::InvalidContainerMessageId => {
                f.write_str("container msg_id must be greater than every inner msg_id")
            }
            Self::InvalidContainerSeqNo => {
                f.write_str("container seq_no must not be smaller than an inner seq_no")
            }
            Self::InvalidSeqNo => f.write_str("invalid MTProto seq_no"),
            Self::InvalidMessageId => f.write_str("invalid non-positive MTProto msg_id"),
            Self::UnsupportedConstructor(id) => {
                write!(
                    f,
                    "no seq_no policy is registered for constructor {id:#010x}"
                )
            }
            Self::InvalidGzip => f.write_str("invalid or truncated gzip payload"),
            Self::GzipTooLarge => {
                f.write_str("gzip payload exceeds the 32 MiB decompression limit")
            }
            Self::GzipChecksumMismatch => f.write_str("gzip CRC32 or ISIZE checksum mismatch"),
        }
    }
}

impl From<TlError> for MtprotoError {
    fn from(error: TlError) -> Self {
        Self::Tl(error)
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct Message<'a> {
    pub msg_id: i64,
    pub seqno: i32,
    /// Raw serialization of the `Object` body. The TL `bytes` field is derived
    /// from this slice when encoding and checked against it when decoding.
    pub body: &'a [u8],
}

impl<'a> Message<'a> {
    pub const fn new(msg_id: i64, seqno: i32, body: &'a [u8]) -> Self {
        Self {
            msg_id,
            seqno,
            body,
        }
    }

    pub const fn body_len(&self) -> usize {
        self.body.len()
    }
}

impl fmt::Debug for Message<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Message")
            .field("msg_id", &self.msg_id)
            .field("seqno", &self.seqno)
            .field("body_bytes", &self.body.len())
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MessageContainer<'a> {
    pub messages: Vec<Message<'a>>,
}

impl<'a> MessageContainer<'a> {
    pub fn new(messages: Vec<Message<'a>>) -> Self {
        Self { messages }
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct RpcResult<'a> {
    pub req_msg_id: i64,
    /// Raw serialization of the result `Object`. As in gotd's reference
    /// decoder, a top-level rpc_result consumes the remaining input.
    pub result: &'a [u8],
}

impl<'a> RpcResult<'a> {
    pub const fn new(req_msg_id: i64, result: &'a [u8]) -> Self {
        Self { req_msg_id, result }
    }
}

impl fmt::Debug for RpcResult<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RpcResult")
            .field("req_msg_id", &self.req_msg_id)
            .field("result_bytes", &self.result.len())
            .finish()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MessageCopy<'a> {
    pub orig_message: Message<'a>,
}

#[derive(Clone, Eq, PartialEq)]
pub struct GzipPacked<'a> {
    pub packed_data: &'a [u8],
}

impl<'a> GzipPacked<'a> {
    pub const fn new(packed_data: &'a [u8]) -> Self {
        Self { packed_data }
    }
}

impl fmt::Debug for GzipPacked<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GzipPacked")
            .field("packed_bytes", &self.packed_data.len())
            .finish()
    }
}

fn expect_constructor(reader: &mut Reader<'_>, expected: u32) -> Result<(), MtprotoError> {
    let actual = reader.read_u32()?;
    if actual == expected {
        Ok(())
    } else {
        Err(MtprotoError::InvalidConstructor { expected, actual })
    }
}

fn validate_body_length(length: usize) -> Result<(), MtprotoError> {
    // An Object has at least its four-byte constructor ID. Keeping this check
    // here also makes the container feasibility calculation conservative.
    if length < CONSTRUCTOR_BYTES {
        return Err(MtprotoError::InvalidMessageLength);
    }
    if length > MAX_MESSAGE_BODY_BYTES {
        return Err(MtprotoError::MessageTooLarge);
    }
    Ok(())
}

fn validate_message(message: &Message<'_>) -> Result<(), MtprotoError> {
    if message.msg_id <= 0 {
        return Err(MtprotoError::InvalidMessageId);
    }
    if message.seqno < 0 {
        return Err(MtprotoError::InvalidSeqNo);
    }
    validate_body_length(message.body.len())
}

fn body_constructor_id(body: &[u8]) -> Option<u32> {
    if body.len() < CONSTRUCTOR_BYTES {
        return None;
    }
    Some(u32::from_le_bytes([body[0], body[1], body[2], body[3]]))
}

fn is_simple_container(body: &[u8]) -> bool {
    body_constructor_id(body) == Some(MSG_CONTAINER_CONSTRUCTOR_ID)
}

fn container_encoded_len(container: &MessageContainer<'_>) -> Result<usize, MtprotoError> {
    if container.messages.len() > MAX_CONTAINER_MESSAGES {
        return Err(MtprotoError::TooManyMessages);
    }
    // Constructor ID and the bare vector count.
    let mut encoded_len = CONSTRUCTOR_BYTES + 4;
    for message in &container.messages {
        validate_message(message)?;
        // The protocol forbids another simple container. A msg_copy is only
        // preserved here; its hidden payload is not recursively inspected.
        if is_simple_container(message.body) {
            return Err(MtprotoError::NestedContainer);
        }
        encoded_len = encoded_len
            .checked_add(MESSAGE_HEADER_BYTES)
            .and_then(|length| length.checked_add(message.body.len()))
            .ok_or(MtprotoError::ContainerTooLarge)?;
        if encoded_len > MAX_CONTAINER_BYTES {
            return Err(MtprotoError::ContainerTooLarge);
        }
    }
    Ok(encoded_len)
}

/// Validates a caller-created container without performing I/O.
pub fn validate_container(container: &MessageContainer<'_>) -> Result<(), MtprotoError> {
    container_encoded_len(container).map(|_| ())
}

fn write_message_body(writer: &mut Writer, message: &Message<'_>) -> Result<(), MtprotoError> {
    validate_message(message)?;
    let body_len = i32::try_from(message.body.len()).map_err(|_| MtprotoError::MessageTooLarge)?;
    writer.write_i64(message.msg_id)?;
    writer.write_i32(message.seqno)?;
    writer.write_i32(body_len)?;
    writer.write_raw(message.body)?;
    Ok(())
}

/// Encodes a bare container element (without the `message` constructor ID).
pub fn encode_message(message: &Message<'_>) -> Result<Vec<u8>, MtprotoError> {
    let mut writer = Writer::new();
    write_message_body(&mut writer, message)?;
    Ok(writer.into_inner())
}

/// Encodes a complete boxed `message` constructor.
pub fn encode_boxed_message(message: &Message<'_>) -> Result<Vec<u8>, MtprotoError> {
    let mut writer = Writer::new();
    writer.write_u32(MESSAGE_CONSTRUCTOR_ID)?;
    write_message_body(&mut writer, message)?;
    Ok(writer.into_inner())
}

fn write_container_body(
    writer: &mut Writer,
    container: &MessageContainer<'_>,
) -> Result<(), MtprotoError> {
    writer.write_vector_length(container.messages.len())?;
    for message in &container.messages {
        write_message_body(writer, message)?;
    }
    Ok(())
}

/// Encodes a complete `msg_container`. Its vector is bare: there is no boxed
/// `vector#1cb5c415` constructor before the element count.
pub fn encode_message_container(container: &MessageContainer<'_>) -> Result<Vec<u8>, MtprotoError> {
    container_encoded_len(container)?;
    let mut writer = Writer::with_limit(MAX_CONTAINER_BYTES);
    writer.write_u32(MSG_CONTAINER_CONSTRUCTOR_ID)?;
    write_container_body(&mut writer, container)?;
    Ok(writer.into_inner())
}

/// Encodes a complete `rpc_result`. `result` is appended as an opaque Object;
/// callers must not confuse it with a TL `bytes` field.
pub fn encode_rpc_result(result: &RpcResult<'_>) -> Result<Vec<u8>, MtprotoError> {
    if result.result.len() < CONSTRUCTOR_BYTES {
        return Err(MtprotoError::InvalidMessageLength);
    }
    let mut writer = Writer::new();
    writer.write_u32(RPC_RESULT_CONSTRUCTOR_ID)?;
    writer.write_i64(result.req_msg_id)?;
    writer.write_raw(result.result)?;
    Ok(writer.into_inner())
}

/// Encodes a complete `msg_copy`, including the boxed original `message`.
/// This is a preservation codec, not a recursive message dispatcher.
pub fn encode_message_copy(copy: &MessageCopy<'_>) -> Result<Vec<u8>, MtprotoError> {
    let mut writer = Writer::new();
    writer.write_u32(MSG_COPY_CONSTRUCTOR_ID)?;
    writer.write_u32(MESSAGE_CONSTRUCTOR_ID)?;
    write_message_body(&mut writer, &copy.orig_message)?;
    Ok(writer.into_inner())
}

/// Encodes a complete `gzip_packed` object. Compression/decompression is a
/// separate operation; this function only preserves the packed bytes.
pub fn encode_gzip_packed(packed: &GzipPacked<'_>) -> Result<Vec<u8>, MtprotoError> {
    let mut writer = Writer::new();
    writer.write_u32(GZIP_PACKED_CONSTRUCTOR_ID)?;
    writer.write_bytes(packed.packed_data)?;
    Ok(writer.into_inner())
}

/// Reads a bare container element after its fields have been requested by the
/// caller. The `bytes` field, not a guessed Object length, delimits the body.
pub fn read_message_body<'a>(reader: &mut Reader<'a>) -> Result<Message<'a>, MtprotoError> {
    let msg_id = reader.read_i64()?;
    let seqno = reader.read_i32()?;
    let body_len = reader.read_i32()?;
    if body_len < 0 {
        return Err(MtprotoError::InvalidMessageLength);
    }
    let body_len = usize::try_from(body_len).map_err(|_| MtprotoError::InvalidMessageLength)?;
    validate_body_length(body_len)?;
    let body = reader.read_raw(body_len)?;
    let message = Message::new(msg_id, seqno, body);
    validate_message(&message)?;
    Ok(message)
}

/// Reads a complete boxed `message` constructor.
pub fn read_message<'a>(reader: &mut Reader<'a>) -> Result<Message<'a>, MtprotoError> {
    expect_constructor(reader, MESSAGE_CONSTRUCTOR_ID)?;
    read_message_body(reader)
}

fn read_container_body<'a>(reader: &mut Reader<'a>) -> Result<MessageContainer<'a>, MtprotoError> {
    // The caller has consumed the constructor ID. Rewind the local start by
    // four bytes so the byte budget includes the constructor exactly once.
    let start = reader.position().saturating_sub(CONSTRUCTOR_BYTES);
    let count = reader.read_vector_length()?;
    if count > MAX_CONTAINER_MESSAGES {
        return Err(MtprotoError::TooManyMessages);
    }
    if count > reader.remaining() / MIN_MESSAGE_BYTES {
        return Err(TlError::UnexpectedEof.into());
    }
    let mut messages = Vec::new();
    for _ in 0..count {
        let message = read_message_body(reader)?;
        if is_simple_container(message.body) {
            return Err(MtprotoError::NestedContainer);
        }
        messages
            .try_reserve(1)
            .map_err(|_| TlError::AllocationFailed)?;
        messages.push(message);
        let used = reader.position().saturating_sub(start);
        // `start` includes the constructor and the current position already
        // includes the bare vector count, so `used` is the exact container
        // length without an additional header adjustment.
        if used > MAX_CONTAINER_BYTES {
            return Err(MtprotoError::ContainerTooLarge);
        }
    }
    Ok(MessageContainer::new(messages))
}

/// Reads a complete `msg_container`, leaving any following outer fields for
/// the caller. Use `decode_message_container` for a whole-input decode.
pub fn read_message_container<'a>(
    reader: &mut Reader<'a>,
) -> Result<MessageContainer<'a>, MtprotoError> {
    expect_constructor(reader, MSG_CONTAINER_CONSTRUCTOR_ID)?;
    read_container_body(reader)
}

/// Reads a complete top-level `rpc_result`. The result Object is opaque and
/// consumes the remainder, matching the wire reference implementation. This is
/// private so a nested caller cannot accidentally swallow following fields.
fn read_rpc_result<'a>(reader: &mut Reader<'a>) -> Result<RpcResult<'a>, MtprotoError> {
    expect_constructor(reader, RPC_RESULT_CONSTRUCTOR_ID)?;
    let req_msg_id = reader.read_i64()?;
    let result_len = reader.remaining();
    let result = reader.read_raw(result_len)?;
    if result.len() < CONSTRUCTOR_BYTES {
        return Err(MtprotoError::InvalidMessageLength);
    }
    Ok(RpcResult::new(req_msg_id, result))
}

/// Reads a complete `msg_copy`, including its boxed original message.
pub fn read_message_copy<'a>(reader: &mut Reader<'a>) -> Result<MessageCopy<'a>, MtprotoError> {
    expect_constructor(reader, MSG_COPY_CONSTRUCTOR_ID)?;
    expect_constructor(reader, MESSAGE_CONSTRUCTOR_ID)?;
    let orig_message = read_message_body(reader)?;
    Ok(MessageCopy { orig_message })
}

/// Reads a complete `gzip_packed` object without decompressing its payload.
pub fn read_gzip_packed<'a>(reader: &mut Reader<'a>) -> Result<GzipPacked<'a>, MtprotoError> {
    expect_constructor(reader, GZIP_PACKED_CONSTRUCTOR_ID)?;
    let packed_data = reader.read_bytes()?;
    Ok(GzipPacked::new(packed_data))
}

pub fn decode_message(input: &[u8]) -> Result<Message<'_>, MtprotoError> {
    let mut reader = Reader::new(input);
    let message = read_message(&mut reader)?;
    reader.finish()?;
    Ok(message)
}

pub fn decode_message_container(input: &[u8]) -> Result<MessageContainer<'_>, MtprotoError> {
    if input.len() > MAX_CONTAINER_BYTES {
        return Err(MtprotoError::ContainerTooLarge);
    }
    let mut reader = Reader::new(input);
    let container = read_message_container(&mut reader)?;
    reader.finish()?;
    Ok(container)
}

pub fn decode_rpc_result(input: &[u8]) -> Result<RpcResult<'_>, MtprotoError> {
    let mut reader = Reader::new(input);
    let result = read_rpc_result(&mut reader)?;
    reader.finish()?;
    Ok(result)
}

pub fn decode_message_copy(input: &[u8]) -> Result<MessageCopy<'_>, MtprotoError> {
    let mut reader = Reader::new(input);
    let copy = read_message_copy(&mut reader)?;
    reader.finish()?;
    Ok(copy)
}

pub fn decode_gzip_packed(input: &[u8]) -> Result<GzipPacked<'_>, MtprotoError> {
    let mut reader = Reader::new(input);
    let packed = read_gzip_packed(&mut reader)?;
    reader.finish()?;
    Ok(packed)
}

fn gzip_slice(input: &[u8], start: usize, length: usize) -> Result<&[u8], MtprotoError> {
    let end = start.checked_add(length).ok_or(MtprotoError::InvalidGzip)?;
    input.get(start..end).ok_or(MtprotoError::InvalidGzip)
}

fn gzip_u16(input: &[u8], position: usize) -> Result<u16, MtprotoError> {
    let bytes = gzip_slice(input, position, 2)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

/// Returns the first byte of the raw DEFLATE stream after validating the
/// gzip header. Optional fields are skipped without allocating their contents.
fn gzip_deflate_start(input: &[u8]) -> Result<usize, MtprotoError> {
    if input.len() < GZIP_FIXED_HEADER_BYTES
        || input[0] != 0x1f
        || input[1] != 0x8b
        || input[2] != 8
    {
        return Err(MtprotoError::InvalidGzip);
    }
    let flags = input[3];
    if flags & 0xe0 != 0 {
        return Err(MtprotoError::InvalidGzip);
    }
    let mut position = GZIP_FIXED_HEADER_BYTES;

    if flags & 0x04 != 0 {
        let extra_len = usize::from(gzip_u16(input, position)?);
        position = position.checked_add(2).ok_or(MtprotoError::InvalidGzip)?;
        position = position
            .checked_add(extra_len)
            .ok_or(MtprotoError::InvalidGzip)?;
        gzip_slice(input, position, 0)?;
    }
    for flag in [0x08, 0x10] {
        if flags & flag != 0 {
            let tail = input.get(position..).ok_or(MtprotoError::InvalidGzip)?;
            let relative_end = tail
                .iter()
                .position(|byte| *byte == 0)
                .ok_or(MtprotoError::InvalidGzip)?;
            position = position
                .checked_add(relative_end + 1)
                .ok_or(MtprotoError::InvalidGzip)?;
        }
    }
    if flags & 0x02 != 0 {
        let expected = gzip_u16(input, position)?;
        let actual = (crc32fast::hash(&input[..position]) & 0xffff) as u16;
        if expected != actual {
            return Err(MtprotoError::GzipChecksumMismatch);
        }
        position = position.checked_add(2).ok_or(MtprotoError::InvalidGzip)?;
    }
    Ok(position)
}

/// Decompresses one gzip member with bounded incremental output. The final
/// eight bytes are reserved for the trailer before inflation, so compressed
/// trailing bytes cannot be mistaken for part of the DEFLATE stream.
pub fn decompress_gzip_packed(packed: &GzipPacked<'_>) -> Result<Vec<u8>, MtprotoError> {
    let input = packed.packed_data;
    let deflate_start = gzip_deflate_start(input)?;
    let deflate_end = input
        .len()
        .checked_sub(GZIP_TRAILER_BYTES)
        .ok_or(MtprotoError::InvalidGzip)?;
    if deflate_end <= deflate_start {
        return Err(MtprotoError::InvalidGzip);
    }

    let mut state = InflateState::new_boxed(DataFormat::Raw);
    let mut input_position = deflate_start;
    let mut output = Vec::new();
    let mut checksum = crc32fast::Hasher::new();
    let mut chunk = [0_u8; GZIP_INFLATE_CHUNK_BYTES];
    let mut probe = [0_u8; 1];

    loop {
        let at_limit = output.len() == MAX_GZIP_DECOMPRESSED_BYTES;
        let output_buffer = if at_limit {
            &mut probe[..]
        } else {
            let capacity =
                (MAX_GZIP_DECOMPRESSED_BYTES - output.len()).min(GZIP_INFLATE_CHUNK_BYTES);
            &mut chunk[..capacity]
        };
        let result = inflate(
            &mut state,
            &input[input_position..deflate_end],
            output_buffer,
            MZFlush::None,
        );
        let consumed = result.bytes_consumed;
        let written = result.bytes_written;
        let status = result.status;
        if consumed > deflate_end - input_position || written > output_buffer.len() {
            return Err(MtprotoError::InvalidGzip);
        }
        input_position = input_position
            .checked_add(consumed)
            .ok_or(MtprotoError::InvalidGzip)?;
        if input_position > deflate_end {
            return Err(MtprotoError::InvalidGzip);
        }

        if at_limit {
            // A one-byte probe distinguishes an exact-limit stream from one
            // additional decompressed byte without growing the output Vec.
            if written != 0 {
                return Err(MtprotoError::GzipTooLarge);
            }
        } else {
            let new_len = output
                .len()
                .checked_add(written)
                .ok_or(MtprotoError::GzipTooLarge)?;
            if new_len > MAX_GZIP_DECOMPRESSED_BYTES {
                return Err(MtprotoError::GzipTooLarge);
            }
            output
                .try_reserve_exact(written)
                .map_err(|_| MtprotoError::Tl(TlError::AllocationFailed))?;
            output.extend_from_slice(&output_buffer[..written]);
            checksum.update(&output_buffer[..written]);
        }

        match status {
            Ok(MZStatus::StreamEnd) => break,
            Ok(MZStatus::Ok) => {}
            Ok(_) | Err(_) => return Err(MtprotoError::InvalidGzip),
        }
        if consumed == 0 && written == 0 {
            return Err(MtprotoError::InvalidGzip);
        }
    }

    if input_position != deflate_end {
        return Err(MtprotoError::InvalidGzip);
    }
    let trailer = &input[deflate_end..];
    let expected_crc = u32::from_le_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]);
    let expected_size = u32::from_le_bytes([trailer[4], trailer[5], trailer[6], trailer[7]]);
    if checksum.finalize() != expected_crc || output.len() as u32 != expected_size {
        return Err(MtprotoError::GzipChecksumMismatch);
    }
    Ok(output)
}

/// Decompresses and validates a complete container Object. The outer header
/// values are supplied by the encrypted-message decoder; this function does
/// not invent them or impose global monotonicity on receipt.
pub fn validate_gzip_message_container(
    packed: &GzipPacked<'_>,
    container_msg_id: i64,
    container_seqno: i32,
) -> Result<(), MtprotoError> {
    let decoded = decompress_gzip_packed(packed)?;
    let container = decode_message_container(&decoded)?;
    validate_container_message_ids(container_msg_id, &container)?;
    validate_container_seq_no(container_seqno, &container)
}

/// The low bit of seq_no is the content-related/acknowledgment bit.
pub const fn is_content_related(seqno: i32) -> bool {
    seqno >= 0 && seqno & 1 == 1
}

/// Validates the four constructors for which the MTProto description explicitly
/// forbids content-related marking on the client. Other constructors are not
/// silently assigned a policy; callers must supply one deliberately.
pub fn validate_non_content_seq_no(constructor_id: u32, seqno: i32) -> Result<(), MtprotoError> {
    if seqno < 0 {
        return Err(MtprotoError::InvalidSeqNo);
    }
    if !matches!(
        constructor_id,
        MSGS_ACK_CONSTRUCTOR_ID
            | MSG_CONTAINER_CONSTRUCTOR_ID
            | MSG_COPY_CONSTRUCTOR_ID
            | GZIP_PACKED_CONSTRUCTOR_ID
    ) {
        return Err(MtprotoError::UnsupportedConstructor(constructor_id));
    }
    if is_content_related(seqno) {
        Err(MtprotoError::InvalidSeqNo)
    } else {
        Ok(())
    }
}

/// Checks the container header's msg_id against every direct inner message.
pub fn validate_container_message_ids(
    container_msg_id: i64,
    container: &MessageContainer<'_>,
) -> Result<(), MtprotoError> {
    if container_msg_id <= 0 {
        return Err(MtprotoError::InvalidMessageId);
    }
    if container
        .messages
        .iter()
        .any(|message| message.msg_id >= container_msg_id)
    {
        Err(MtprotoError::InvalidContainerMessageId)
    } else {
        Ok(())
    }
}

/// Checks the container header's seq_no against every direct inner message.
pub fn validate_container_seq_no(
    container_seqno: i32,
    container: &MessageContainer<'_>,
) -> Result<(), MtprotoError> {
    if container_seqno < 0
        || container
            .messages
            .iter()
            .any(|message| message.seqno < 0 || message.seqno > container_seqno)
    {
        Err(MtprotoError::InvalidContainerSeqNo)
    } else {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplayDecision {
    Accepted,
    Duplicate,
    TooOld,
}

/// Bounded sorted replay window. It deliberately does not require arrival
/// order: an unseen ID inside the retained window is accepted once, while an
/// exact replay or an ID below the window minimum is discarded.
#[derive(Clone)]
pub struct ReplayTracker {
    ids: Vec<i64>,
}

impl ReplayTracker {
    pub fn new() -> Result<Self, MtprotoError> {
        let mut ids = Vec::new();
        ids.try_reserve(REPLAY_BUFFER_CAPACITY)
            .map_err(|_| MtprotoError::Tl(TlError::AllocationFailed))?;
        Ok(Self { ids })
    }

    pub fn reset(&mut self) {
        self.ids.clear();
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub fn observe(&mut self, msg_id: i64) -> Result<ReplayDecision, MtprotoError> {
        if msg_id <= 0 {
            return Err(MtprotoError::InvalidMessageId);
        }
        if self.ids.len() == REPLAY_BUFFER_CAPACITY {
            self.ids
                .drain(..REPLAY_WINDOW_MESSAGES)
                .for_each(core::mem::drop);
        }
        if self.ids.last().is_none_or(|last| msg_id > *last) {
            self.ids
                .try_reserve(1)
                .map_err(|_| MtprotoError::Tl(TlError::AllocationFailed))?;
            self.ids.push(msg_id);
            return Ok(ReplayDecision::Accepted);
        }
        if self.ids.len() >= REPLAY_WINDOW_MESSAGES && msg_id < self.ids[0] {
            return Ok(ReplayDecision::TooOld);
        }

        let mut low = 0;
        let mut high = self.ids.len();
        while low < high {
            let middle = low + (high - low) / 2;
            if self.ids[middle] < msg_id {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        if self.ids.get(low) == Some(&msg_id) {
            return Ok(ReplayDecision::Duplicate);
        }
        self.ids
            .try_reserve(1)
            .map_err(|_| MtprotoError::Tl(TlError::AllocationFailed))?;
        self.ids.insert(low, msg_id);
        Ok(ReplayDecision::Accepted)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReceiveOutcome {
    pub replay: ReplayDecision,
    /// Acknowledgment is based on parity even when the duplicate is ignored.
    pub acknowledge: bool,
}

/// Applies the receive-side duplicate policy and returns the independent ACK
/// decision. No global msg_id/seq_no monotonicity is imposed here.
pub fn receive_message(
    tracker: &mut ReplayTracker,
    msg_id: i64,
    seqno: i32,
) -> Result<ReceiveOutcome, MtprotoError> {
    if seqno < 0 {
        return Err(MtprotoError::InvalidSeqNo);
    }
    let replay = tracker.observe(msg_id)?;
    Ok(ReceiveOutcome {
        replay,
        acknowledge: is_content_related(seqno),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn boxed_and_bare_messages_round_trip_without_changing_body_bytes() -> Result<(), MtprotoError>
    {
        let body = [0x11, 0x22, 0x33, 0x44];
        let message = Message::new(0x0102_0304_0506_0708, 1, &body);
        let bare = encode_message(&message)?;
        assert_eq!(bare.len(), MESSAGE_HEADER_BYTES + body.len());
        let mut reader = Reader::new(&bare);
        assert_eq!(read_message_body(&mut reader)?, message);
        reader.finish()?;

        let boxed = encode_boxed_message(&message)?;
        assert_eq!(&boxed[..4], &MESSAGE_CONSTRUCTOR_ID.to_le_bytes());
        assert_eq!(decode_message(&boxed)?, message);
        Ok(())
    }

    #[test]
    fn container_uses_a_bare_vector_and_round_trips() -> Result<(), MtprotoError> {
        let first_body = [0x11; 4];
        let second_body = [0x22; 8];
        let container = MessageContainer::new(vec![
            Message::new(10, 1, &first_body),
            Message::new(11, 2, &second_body),
        ]);
        let encoded = encode_message_container(&container)?;
        assert_eq!(&encoded[..4], &MSG_CONTAINER_CONSTRUCTOR_ID.to_le_bytes());
        assert_eq!(&encoded[4..8], &2_i32.to_le_bytes());
        assert_ne!(&encoded[4..8], &0x1cb5_c415_u32.to_le_bytes());
        assert_eq!(decode_message_container(&encoded)?, container);
        Ok(())
    }

    #[test]
    fn container_rejects_nested_simple_containers_and_excess_count() -> Result<(), MtprotoError> {
        let nested_body = MSG_CONTAINER_CONSTRUCTOR_ID.to_le_bytes();
        let nested = MessageContainer::new(vec![Message::new(1, 1, &nested_body)]);
        assert_eq!(
            encode_message_container(&nested),
            Err(MtprotoError::NestedContainer)
        );

        let body = [0; 4];
        let too_many =
            MessageContainer::new(vec![Message::new(1, 2, &body); MAX_CONTAINER_MESSAGES + 1]);
        assert_eq!(
            encode_message_container(&too_many),
            Err(MtprotoError::TooManyMessages)
        );

        let at_limit =
            MessageContainer::new(vec![Message::new(1, 2, &body); MAX_CONTAINER_MESSAGES]);
        let encoded = encode_message_container(&at_limit)?;
        assert_eq!(decode_message_container(&encoded)?, at_limit);
        Ok(())
    }

    #[test]
    fn container_byte_budget_counts_the_exact_encoded_length() -> Result<(), MtprotoError> {
        let body_len = MAX_CONTAINER_BYTES - CONSTRUCTOR_BYTES - 4 - MESSAGE_HEADER_BYTES;
        let body = vec![0x44; body_len];
        let container = MessageContainer::new(vec![Message::new(1, 2, &body)]);
        let encoded = encode_message_container(&container)?;
        assert_eq!(encoded.len(), MAX_CONTAINER_BYTES);
        assert_eq!(decode_message_container(&encoded)?.messages.len(), 1);

        // Bypass the encoder to exercise the decoder's own byte budget with
        // a body one byte larger than the exact-boundary container.
        let mut over = encoded;
        over.push(0);
        over[20..24].copy_from_slice(&((body_len + 1) as i32).to_le_bytes());
        let mut reader = Reader::new(&over);
        assert_eq!(
            read_message_container(&mut reader),
            Err(MtprotoError::ContainerTooLarge)
        );
        Ok(())
    }

    #[test]
    fn msg_copy_is_preserved_without_claiming_recursive_validation() -> Result<(), MtprotoError> {
        let body = [0x33; 4];
        let copy = MessageCopy {
            orig_message: Message::new(7, 2, &body),
        };
        let copy_body = encode_message_copy(&copy)?;
        let container = MessageContainer::new(vec![Message::new(8, 2, &copy_body)]);
        let encoded = encode_message_container(&container)?;
        assert_eq!(decode_message_container(&encoded)?, container);
        assert_eq!(decode_message_copy(&copy_body)?, copy);
        Ok(())
    }

    #[test]
    fn container_header_order_and_seq_no_are_checked() -> Result<(), MtprotoError> {
        let empty = MessageContainer::new(Vec::new());
        assert_eq!(
            validate_container_message_ids(0, &empty),
            Err(MtprotoError::InvalidMessageId)
        );
        assert!(validate_container_message_ids(1, &empty).is_ok());

        let body = [0; 4];
        let container = MessageContainer::new(vec![Message::new(10, 3, &body)]);
        assert_eq!(
            validate_container_message_ids(10, &container),
            Err(MtprotoError::InvalidContainerMessageId)
        );
        assert!(validate_container_message_ids(11, &container).is_ok());
        assert_eq!(
            validate_container_seq_no(2, &container),
            Err(MtprotoError::InvalidContainerSeqNo)
        );
        assert!(validate_container_seq_no(3, &container).is_ok());
        Ok(())
    }

    #[test]
    fn rpc_copy_and_gzip_objects_round_trip() -> Result<(), MtprotoError> {
        let result_body = [0xaa; 4];
        let rpc = RpcResult::new(0x0102_0304_0506_0708, &result_body);
        let encoded_rpc = encode_rpc_result(&rpc)?;
        assert_eq!(decode_rpc_result(&encoded_rpc)?, rpc);

        let body = [0x33; 4];
        let copy = MessageCopy {
            orig_message: Message::new(7, 2, &body),
        };
        let encoded_copy = encode_message_copy(&copy)?;
        assert_eq!(decode_message_copy(&encoded_copy)?, copy);

        let packed_bytes = include_bytes!("../tests/fixtures/gzip-hello.bin");
        let packed = GzipPacked::new(packed_bytes);
        let encoded_gzip = encode_gzip_packed(&packed)?;
        assert_eq!(decode_gzip_packed(&encoded_gzip)?, packed);
        Ok(())
    }

    #[test]
    fn gzip_matches_independent_vectors_and_optional_header() -> Result<(), MtprotoError> {
        let plain = GzipPacked::new(include_bytes!("../tests/fixtures/gzip-hello.bin"));
        assert_eq!(
            decompress_gzip_packed(&plain)?.as_slice(),
            &b"hello MTProto"[..]
        );
        let optional = GzipPacked::new(include_bytes!("../tests/fixtures/gzip-hello-optional.bin"));
        assert_eq!(
            decompress_gzip_packed(&optional)?.as_slice(),
            &b"hello MTProto"[..]
        );
        Ok(())
    }

    #[test]
    fn gzip_rejects_bad_framing_checksums_and_truncation() {
        let bad_header = GzipPacked::new(include_bytes!(
            "../tests/fixtures/gzip-hello-bad-header.bin"
        ));
        assert_eq!(
            decompress_gzip_packed(&bad_header),
            Err(MtprotoError::InvalidGzip)
        );
        let bad_header_crc = GzipPacked::new(include_bytes!(
            "../tests/fixtures/gzip-hello-bad-header-crc.bin"
        ));
        assert_eq!(
            decompress_gzip_packed(&bad_header_crc),
            Err(MtprotoError::GzipChecksumMismatch)
        );
        let bad_crc = GzipPacked::new(include_bytes!("../tests/fixtures/gzip-hello-bad-crc.bin"));
        assert_eq!(
            decompress_gzip_packed(&bad_crc),
            Err(MtprotoError::GzipChecksumMismatch)
        );
        let bad_size =
            GzipPacked::new(include_bytes!("../tests/fixtures/gzip-hello-bad-isize.bin"));
        assert_eq!(
            decompress_gzip_packed(&bad_size),
            Err(MtprotoError::GzipChecksumMismatch)
        );
        for bytes in [
            &include_bytes!("../tests/fixtures/gzip-hello-truncated.bin")[..],
            &include_bytes!("../tests/fixtures/gzip-hello-trailing-junk.bin")[..],
        ] {
            assert_eq!(
                decompress_gzip_packed(&GzipPacked::new(bytes)),
                Err(MtprotoError::InvalidGzip)
            );
        }
        // This mutation remains a valid DEFLATE stream but changes its output;
        // the independently generated trailer therefore reports CRC mismatch.
        let bad_deflate = GzipPacked::new(include_bytes!(
            "../tests/fixtures/gzip-hello-bad-deflate.bin"
        ));
        assert_eq!(
            decompress_gzip_packed(&bad_deflate),
            Err(MtprotoError::GzipChecksumMismatch)
        );
    }

    #[test]
    fn gzip_enforces_the_exact_32_mib_boundary() -> Result<(), MtprotoError> {
        let exact = GzipPacked::new(include_bytes!("../tests/fixtures/gzip-32mib-exact.bin"));
        let decoded = decompress_gzip_packed(&exact)?;
        assert_eq!(decoded.len(), MAX_GZIP_DECOMPRESSED_BYTES);
        assert!(decoded.iter().all(|byte| *byte == 0));
        let over = GzipPacked::new(include_bytes!("../tests/fixtures/gzip-32mib-over.bin"));
        assert_eq!(
            decompress_gzip_packed(&over),
            Err(MtprotoError::GzipTooLarge)
        );
        Ok(())
    }

    #[test]
    fn gzip_container_validation_includes_nested_containers() -> Result<(), MtprotoError> {
        let packed = GzipPacked::new(include_bytes!("../tests/fixtures/gzip-container.bin"));
        validate_gzip_message_container(&packed, 11, 2)?;
        let decoded = decompress_gzip_packed(&packed)?;
        assert_eq!(
            decoded.as_slice(),
            &include_bytes!("../tests/fixtures/gzip-container-plain.bin")[..]
        );

        let nested = GzipPacked::new(include_bytes!(
            "../tests/fixtures/gzip-nested-container.bin"
        ));
        assert_eq!(
            validate_gzip_message_container(&nested, 11, 2),
            Err(MtprotoError::NestedContainer)
        );
        Ok(())
    }

    #[test]
    fn malformed_lengths_and_trailing_bytes_fail_closed() -> Result<(), MtprotoError> {
        let mut negative = Writer::new();
        negative.write_i64(1)?;
        negative.write_i32(2)?;
        negative.write_i32(-1)?;
        let negative = negative.into_inner();
        let mut reader = Reader::new(&negative);
        assert_eq!(
            read_message_body(&mut reader),
            Err(MtprotoError::InvalidMessageLength)
        );

        let mut zero_id = Writer::new();
        zero_id.write_i64(0)?;
        zero_id.write_i32(2)?;
        zero_id.write_i32(4)?;
        zero_id.write_u32(0x4444_4444)?;
        let zero_id = zero_id.into_inner();
        let mut reader = Reader::new(&zero_id);
        assert_eq!(
            read_message_body(&mut reader),
            Err(MtprotoError::InvalidMessageId)
        );

        let short_body = [0; 3];
        let short = Message::new(1, 2, &short_body);
        assert_eq!(
            encode_message(&short),
            Err(MtprotoError::InvalidMessageLength)
        );

        let body = [0x44; 4];
        assert_eq!(
            encode_message(&Message::new(0, 2, &body)),
            Err(MtprotoError::InvalidMessageId)
        );
        let message = Message::new(1, 2, &body);
        let mut encoded = encode_boxed_message(&message)?;
        encoded.push(0);
        assert_eq!(
            decode_message(&encoded),
            Err(MtprotoError::Tl(TlError::TrailingBytes))
        );

        let mut truncated = encode_boxed_message(&message)?;
        truncated.pop();
        assert!(matches!(
            decode_message(&truncated),
            Err(MtprotoError::Tl(TlError::UnexpectedEof))
        ));
        Ok(())
    }

    #[test]
    fn seq_no_policy_is_explicit_and_parity_is_not_guessed() -> Result<(), MtprotoError> {
        assert!(is_content_related(1));
        assert!(!is_content_related(2));
        assert!(!is_content_related(-1));
        assert!(validate_non_content_seq_no(MSGS_ACK_CONSTRUCTOR_ID, 2).is_ok());
        assert_eq!(
            validate_non_content_seq_no(MSGS_ACK_CONSTRUCTOR_ID, 1),
            Err(MtprotoError::InvalidSeqNo)
        );
        assert_eq!(
            validate_non_content_seq_no(0x1234_5678, 2),
            Err(MtprotoError::UnsupportedConstructor(0x1234_5678))
        );
        Ok(())
    }

    #[test]
    fn replay_window_allows_reordering_but_not_duplicates() -> Result<(), MtprotoError> {
        let mut tracker = ReplayTracker::new()?;
        for id in [20, 10, 30, 15, 25] {
            assert_eq!(tracker.observe(id)?, ReplayDecision::Accepted);
        }
        for id in [20, 10, 30, 15, 25] {
            assert_eq!(tracker.observe(id)?, ReplayDecision::Duplicate);
        }
        assert_eq!(tracker.observe(12)?, ReplayDecision::Accepted);
        assert_eq!(tracker.observe(12)?, ReplayDecision::Duplicate);
        assert_eq!(tracker.observe(0), Err(MtprotoError::InvalidMessageId));
        Ok(())
    }

    #[test]
    fn replay_window_is_bounded_and_acknowledgment_is_independent() -> Result<(), MtprotoError> {
        let mut tracker = ReplayTracker::new()?;
        for value in 1..=1_001_i64 {
            assert_eq!(tracker.observe(value * 4)?, ReplayDecision::Accepted);
        }
        assert!(tracker.len() <= REPLAY_BUFFER_CAPACITY);
        assert_eq!(tracker.observe(4)?, ReplayDecision::TooOld);
        assert_eq!(tracker.observe(501 * 4)?, ReplayDecision::Duplicate);

        let outcome = receive_message(&mut tracker, 4_008, 1)?;
        assert_eq!(outcome.replay, ReplayDecision::Accepted);
        assert!(outcome.acknowledge);
        let duplicate = receive_message(&mut tracker, 4_008, 1)?;
        assert_eq!(duplicate.replay, ReplayDecision::Duplicate);
        assert!(duplicate.acknowledge);
        let even = receive_message(&mut tracker, 4_012, 2)?;
        assert!(!even.acknowledge);
        Ok(())
    }
}
