#![no_std]
#![forbid(unsafe_code)]

//! Sans-I/O MTProto transport framing.
//!
//! The decoder owns no socket and performs no I/O. It accepts arbitrary
//! fragmentation and multiple complete frames in one input chunk. Each declared
//! packet is bounded by the configured limit; the aggregate buffered input has
//! a separate 16 MiB hard cap. Padded Intermediate implements the
//! MTProxy/gotd randomized-intermediate form with 0–3 padding bytes. Quick ACK
//! packets are rejected rather than guessed; encrypted records require a separate
//! verified layer.

extern crate alloc;

pub mod auth_key;
pub mod dh;
pub mod dispatch;
pub mod faketls;
pub mod faketls_transport;
pub mod handshake;
pub mod message_id;
pub mod mtproto;
pub mod mtproxy;
pub mod nested;
pub mod obfuscated2;
pub mod pq;
pub mod reconcile;
pub mod record;
pub mod request;
pub mod response;
pub mod rpc;
pub mod rsa_pad;
pub mod service;
pub mod service_body;
pub mod session;
pub mod srp;

use alloc::vec::Vec;
use core::fmt;

pub const MAX_PACKET_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_DECODER_BUFFER_BYTES: usize = MAX_PACKET_BYTES;
pub const PADDED_INTERMEDIATE_CLIENT_START: [u8; 4] = [0xdd; 4];
pub const MAX_PADDED_INTERMEDIATE_PADDING: usize = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Transport {
    Abridged,
    Intermediate,
    PaddedIntermediate,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WireError {
    UnexpectedEof,
    InvalidLength,
    LengthOverflow,
    PacketTooLarge,
    BufferOverflow,
    UnsupportedTransport,
    InvalidPadding,
    QuickAck,
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::UnexpectedEof => "truncated transport packet",
            Self::InvalidLength => "invalid transport packet length",
            Self::LengthOverflow => "transport length overflow",
            Self::PacketTooLarge => "transport packet exceeds the configured limit",
            Self::BufferOverflow => "decoder aggregate input exceeds its bound",
            Self::UnsupportedTransport => "transport is not implemented or verified",
            Self::InvalidPadding => "invalid padded intermediate padding length",
            Self::QuickAck => "quick ACK packets are not supported by this decoder",
        };
        f.write_str(text)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Header {
    header_len: usize,
    packet_len: usize,
}

/// The original MTProxy payload is 4-byte aligned. The remaining 0–3 bytes
/// are padding and can therefore be removed using the total body length.
fn padded_payload_len(body_len: usize) -> Result<usize, WireError> {
    if body_len < 4 {
        return Err(WireError::InvalidLength);
    }
    let payload_len = body_len - (body_len % 4);
    if payload_len == 0 {
        return Err(WireError::InvalidLength);
    }
    Ok(payload_len)
}

fn is_quick_ack(body: &[u8]) -> bool {
    (8..=16).contains(&body.len()) && body[..4].iter().all(|byte| *byte == 0xff)
}

fn header(input: &[u8], transport: Transport) -> Result<Option<Header>, WireError> {
    if input.is_empty() {
        return Ok(None);
    }
    match transport {
        Transport::Abridged => {
            let first = input[0];
            if first != 0x7f {
                let payload_len = usize::from(first)
                    .checked_mul(4)
                    .ok_or(WireError::LengthOverflow)?;
                if payload_len == 0 {
                    return Err(WireError::InvalidLength);
                }
                return Ok(Some(Header {
                    header_len: 1,
                    packet_len: payload_len
                        .checked_add(1)
                        .ok_or(WireError::LengthOverflow)?,
                }));
            }
            if input.len() < 4 {
                return Ok(None);
            }
            let units = usize::from(input[1])
                .checked_add(usize::from(input[2]) << 8)
                .and_then(|value| value.checked_add(usize::from(input[3]) << 16))
                .ok_or(WireError::LengthOverflow)?;
            // Long form is canonical only for 127 or more 4-byte units.
            if units < 0x7f {
                return Err(WireError::InvalidLength);
            }
            let payload_len = units.checked_mul(4).ok_or(WireError::LengthOverflow)?;
            Ok(Some(Header {
                header_len: 4,
                packet_len: payload_len
                    .checked_add(4)
                    .ok_or(WireError::LengthOverflow)?,
            }))
        }
        Transport::Intermediate => {
            if input.len() < 4 {
                return Ok(None);
            }
            let body_len =
                usize::try_from(i32::from_le_bytes([input[0], input[1], input[2], input[3]]))
                    .map_err(|_| WireError::InvalidLength)?;
            if body_len < 4 || body_len % 4 != 0 {
                return Err(WireError::InvalidLength);
            }
            let packet_len = body_len.checked_add(4).ok_or(WireError::LengthOverflow)?;
            Ok(Some(Header {
                header_len: 4,
                packet_len,
            }))
        }
        Transport::PaddedIntermediate => {
            if input.len() < 4 {
                return Ok(None);
            }
            let body_len =
                usize::try_from(i32::from_le_bytes([input[0], input[1], input[2], input[3]]))
                    .map_err(|_| WireError::InvalidLength)?;
            // Validate the removable padding as soon as the header arrives;
            // never wait for an invalid body to be buffered in full.
            padded_payload_len(body_len)?;
            let packet_len = body_len.checked_add(4).ok_or(WireError::LengthOverflow)?;
            Ok(Some(Header {
                header_len: 4,
                packet_len,
            }))
        }
    }
}

pub struct Decoder {
    transport: Transport,
    buffer: Vec<u8>,
    max_packet: usize,
    max_buffer: usize,
}

impl Decoder {
    pub fn new(transport: Transport) -> Self {
        Self::with_limit(transport, MAX_PACKET_BYTES)
    }

    pub fn with_limit(transport: Transport, max_packet: usize) -> Self {
        Self::with_limits(transport, max_packet, MAX_DECODER_BUFFER_BYTES)
    }

    /// Configures both the per-packet and aggregate buffered-input limits.
    /// The aggregate limit can never exceed the global 16 MiB hard cap.
    pub fn with_limits(transport: Transport, max_packet: usize, max_buffer: usize) -> Self {
        Self {
            transport,
            buffer: Vec::new(),
            max_packet: max_packet.min(MAX_PACKET_BYTES),
            max_buffer: max_buffer.min(MAX_DECODER_BUFFER_BYTES),
        }
    }

    /// Appends input without allocating the entire chunk beyond the aggregate
    /// bound. Complete frames remain buffered until `next_frame` drains them.
    pub fn push(&mut self, bytes: &[u8]) -> Result<(), WireError> {
        let new_len = self
            .buffer
            .len()
            .checked_add(bytes.len())
            .ok_or(WireError::LengthOverflow)?;
        if new_len > self.max_buffer {
            return Err(WireError::BufferOverflow);
        }
        self.buffer
            .try_reserve(bytes.len())
            .map_err(|_| WireError::BufferOverflow)?;
        self.buffer.extend_from_slice(bytes);
        // Fail as soon as a complete header declares an oversized packet; do
        // not wait for the declared body to arrive.
        if header(&self.buffer, self.transport)?
            .is_some_and(|parsed| parsed.packet_len > self.max_packet)
        {
            return Err(WireError::PacketTooLarge);
        }
        Ok(())
    }

    pub fn next_frame(&mut self) -> Result<Option<Vec<u8>>, WireError> {
        let Some(parsed) = header(&self.buffer, self.transport)? else {
            return Ok(None);
        };
        if parsed.packet_len > self.max_packet {
            return Err(WireError::PacketTooLarge);
        }
        if self.buffer.len() < parsed.packet_len {
            return Ok(None);
        }
        let payload_start = parsed.header_len;
        let payload_end = parsed.packet_len;
        let payload_slice = self
            .buffer
            .get(payload_start..payload_end)
            .ok_or(WireError::UnexpectedEof)?;
        let body_len = payload_slice.len();
        if self.transport == Transport::PaddedIntermediate && is_quick_ack(payload_slice) {
            return Err(WireError::QuickAck);
        }
        let decoded_len = if self.transport == Transport::PaddedIntermediate {
            padded_payload_len(body_len)?
        } else {
            body_len
        };
        let mut payload = Vec::new();
        payload
            .try_reserve(decoded_len)
            .map_err(|_| WireError::BufferOverflow)?;
        payload.extend_from_slice(&payload_slice[..decoded_len]);
        self.buffer.drain(..parsed.packet_len);
        Ok(Some(payload))
    }

    /// Number of bytes not yet returned by `next_frame`.
    pub fn buffered_len(&self) -> usize {
        self.buffer.len()
    }
}

pub fn encode_abridged(payload: &[u8]) -> Result<Vec<u8>, WireError> {
    if payload.is_empty() || payload.len() % 4 != 0 {
        return Err(WireError::InvalidLength);
    }
    let units = payload.len() / 4;
    let header_len = if units < 0x7f { 1 } else { 4 };
    if units > 0x00ff_ffff {
        return Err(WireError::PacketTooLarge);
    }
    let packet_len = payload
        .len()
        .checked_add(header_len)
        .ok_or(WireError::LengthOverflow)?;
    if packet_len > MAX_PACKET_BYTES {
        return Err(WireError::PacketTooLarge);
    }
    let mut output = Vec::new();
    output
        .try_reserve(packet_len)
        .map_err(|_| WireError::BufferOverflow)?;
    if header_len == 1 {
        output.push(units as u8);
    } else {
        output.push(0x7f);
        output.push(units as u8);
        output.push((units >> 8) as u8);
        output.push((units >> 16) as u8);
    }
    output.extend_from_slice(payload);
    Ok(output)
}

/// Encodes an Intermediate frame with a body-length prefix and 4-byte-aligned
/// payload. The connection tag `0xeeeeeeee` is intentionally not included.
pub fn encode_intermediate(payload: &[u8]) -> Result<Vec<u8>, WireError> {
    if payload.is_empty() || payload.len() % 4 != 0 {
        return Err(WireError::InvalidLength);
    }
    let body_len = payload.len();
    let packet_len = body_len.checked_add(4).ok_or(WireError::LengthOverflow)?;
    if packet_len > MAX_PACKET_BYTES || body_len > i32::MAX as usize {
        return Err(WireError::PacketTooLarge);
    }
    let mut output = Vec::new();
    output
        .try_reserve(packet_len)
        .map_err(|_| WireError::BufferOverflow)?;
    // Intermediate stores the body length, not the length including its header.
    output.extend_from_slice(&(body_len as i32).to_le_bytes());
    output.extend_from_slice(payload);
    Ok(output)
}

/// Encodes the MTProxy randomized-intermediate form. `padding` must contain
/// caller-generated CSPRNG bytes of at most three bytes; this function does not
/// implement or substitute a random-number generator.
pub fn encode_padded_intermediate(payload: &[u8], padding: &[u8]) -> Result<Vec<u8>, WireError> {
    if payload.is_empty() || payload.len() % 4 != 0 {
        return Err(WireError::InvalidLength);
    }
    if padding.len() > MAX_PADDED_INTERMEDIATE_PADDING {
        return Err(WireError::InvalidPadding);
    }
    let body_len = payload
        .len()
        .checked_add(padding.len())
        .ok_or(WireError::LengthOverflow)?;
    let packet_len = body_len.checked_add(4).ok_or(WireError::LengthOverflow)?;
    if packet_len > MAX_PACKET_BYTES || body_len > i32::MAX as usize {
        return Err(WireError::PacketTooLarge);
    }
    let mut output = Vec::new();
    output
        .try_reserve(packet_len)
        .map_err(|_| WireError::BufferOverflow)?;
    output.extend_from_slice(&(body_len as i32).to_le_bytes());
    output.extend_from_slice(payload);
    output.extend_from_slice(padding);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn abridged_fragmentation_round_trip() -> Result<(), WireError> {
        let payload = vec![0x11_u8; 32];
        let encoded = encode_abridged(&payload)?;
        let mut decoder = Decoder::new(Transport::Abridged);
        let mut decoded = None;
        for byte in encoded {
            decoder.push(&[byte])?;
            if let Some(frame) = decoder.next_frame()? {
                decoded = Some(frame);
            }
        }
        assert_eq!(decoded.as_deref(), Some(payload.as_slice()));
        assert_eq!(decoder.buffered_len(), 0);
        Ok(())
    }

    #[test]
    fn abridged_long_length_round_trip() -> Result<(), WireError> {
        let payload = vec![0x22_u8; 1024];
        let encoded = encode_abridged(&payload)?;
        assert_eq!(encoded.first(), Some(&0x7f));
        let mut decoder = Decoder::new(Transport::Abridged);
        decoder.push(&encoded)?;
        assert_eq!(decoder.next_frame()?.as_deref(), Some(payload.as_slice()));
        Ok(())
    }

    #[test]
    fn intermediate_round_trip() -> Result<(), WireError> {
        let payload = vec![0x33_u8; 16];
        let encoded = encode_intermediate(&payload)?;
        let mut decoder = Decoder::new(Transport::Intermediate);
        decoder.push(&encoded)?;
        assert_eq!(decoder.next_frame()?.as_deref(), Some(payload.as_slice()));
        Ok(())
    }

    #[test]
    fn intermediate_length_field_contains_only_the_body() -> Result<(), WireError> {
        let payload = vec![0x33_u8; 16];
        let encoded = encode_intermediate(&payload)?;
        assert_eq!(&encoded[..4], &16_i32.to_le_bytes());
        assert_eq!(encoded.len(), payload.len() + 4);
        Ok(())
    }

    #[test]
    fn padded_intermediate_all_padding_lengths_round_trip() -> Result<(), WireError> {
        for padding_len in 0..=MAX_PADDED_INTERMEDIATE_PADDING {
            let payload = vec![0x11_u8; 8];
            let padding = vec![0xa5_u8; padding_len];
            let encoded = encode_padded_intermediate(&payload, &padding)?;
            let body_len = payload.len() + padding.len();
            assert_eq!(&encoded[..4], &(body_len as i32).to_le_bytes());
            assert_eq!(&encoded[4..4 + payload.len()], payload.as_slice());
            assert_eq!(&encoded[4 + payload.len()..], padding.as_slice());

            let mut decoder = Decoder::new(Transport::PaddedIntermediate);
            let mut decoded = None;
            for byte in encoded {
                decoder.push(&[byte])?;
                if let Some(frame) = decoder.next_frame()? {
                    decoded = Some(frame);
                }
            }
            assert_eq!(decoded.as_deref(), Some(payload.as_slice()));
            assert_eq!(decoder.buffered_len(), 0);
        }
        Ok(())
    }

    #[test]
    fn padded_intermediate_wire_vector_is_stable() -> Result<(), WireError> {
        assert_eq!(PADDED_INTERMEDIATE_CLIENT_START, [0xdd; 4]);
        let payload = [1_u8, 2, 3, 5];
        let encoded = encode_padded_intermediate(&payload, &[0xaa])?;
        assert_eq!(encoded.as_slice(), &[5_u8, 0, 0, 0, 1, 2, 3, 5, 0xaa][..]);
        let mut decoder = Decoder::new(Transport::PaddedIntermediate);
        decoder.push(&encoded)?;
        assert_eq!(decoder.next_frame()?.as_deref(), Some(payload.as_slice()));
        Ok(())
    }

    #[test]
    fn padded_intermediate_multiple_frames_drain_padding() -> Result<(), WireError> {
        let first = vec![0x44_u8; 8];
        let second = vec![0x55_u8; 12];
        let mut encoded = encode_padded_intermediate(&first, &[0xaa])?;
        encoded.extend_from_slice(&encode_padded_intermediate(&second, &[0xbb, 0xcc])?);
        let mut decoder = Decoder::new(Transport::PaddedIntermediate);
        decoder.push(&encoded)?;
        assert_eq!(decoder.next_frame()?.as_deref(), Some(first.as_slice()));
        assert_eq!(decoder.next_frame()?.as_deref(), Some(second.as_slice()));
        assert_eq!(decoder.next_frame()?, None);
        assert_eq!(decoder.buffered_len(), 0);
        Ok(())
    }

    #[test]
    fn padded_intermediate_rejects_quick_ack_without_draining_it() -> Result<(), WireError> {
        let mut body = vec![0xff_u8; 4];
        body.extend_from_slice(&[0xab_u8; 8]);
        let mut encoded = (body.len() as i32).to_le_bytes().to_vec();
        encoded.extend_from_slice(&body);
        let mut decoder = Decoder::new(Transport::PaddedIntermediate);
        decoder.push(&encoded)?;
        assert_eq!(decoder.next_frame(), Err(WireError::QuickAck));
        assert_eq!(decoder.buffered_len(), encoded.len());
        Ok(())
    }

    #[test]
    fn multiple_frames_in_one_push_are_bounded_per_packet() -> Result<(), WireError> {
        let first = vec![0x44_u8; 8];
        let second = vec![0x55_u8; 8];
        let mut encoded = encode_intermediate(&first)?;
        encoded.extend_from_slice(&encode_intermediate(&second)?);
        // 24 bytes is valid even though it exceeds max_packet + 4.
        let mut decoder = Decoder::with_limit(Transport::Intermediate, 16);
        decoder.push(&encoded)?;
        assert_eq!(decoder.next_frame()?.as_deref(), Some(first.as_slice()));
        assert_eq!(decoder.next_frame()?.as_deref(), Some(second.as_slice()));
        assert_eq!(decoder.next_frame()?, None);
        assert_eq!(decoder.buffered_len(), 0);
        Ok(())
    }

    #[test]
    fn aggregate_buffer_limit_rejects_without_appending() -> Result<(), WireError> {
        let payload = [0x66_u8; 4];
        let frame = encode_intermediate(&payload)?;
        let mut decoder = Decoder::with_limits(Transport::Intermediate, 16, 20);
        decoder.push(&frame)?;
        assert_eq!(decoder.buffered_len(), frame.len());
        assert_eq!(decoder.push(&[0_u8; 13]), Err(WireError::BufferOverflow));
        assert_eq!(decoder.buffered_len(), frame.len());
        assert_eq!(decoder.next_frame()?.as_deref(), Some(payload.as_slice()));
        Ok(())
    }

    #[test]
    fn invalid_and_oversized_packets_fail_closed() -> Result<(), WireError> {
        let mut decoder = Decoder::with_limit(Transport::Intermediate, 16);
        assert_eq!(
            decoder.push(&20_i32.to_le_bytes()),
            Err(WireError::PacketTooLarge)
        );
        for body_len in 0_i32..4 {
            let mut decoder = Decoder::new(Transport::PaddedIntermediate);
            assert_eq!(
                decoder.push(&body_len.to_le_bytes()),
                Err(WireError::InvalidLength)
            );
        }
        let mut decoder = Decoder::new(Transport::PaddedIntermediate);
        assert_eq!(
            decoder.push(&(-1_i32).to_le_bytes()),
            Err(WireError::InvalidLength)
        );
        let mut decoder = Decoder::new(Transport::Intermediate);
        assert_eq!(
            decoder.push(&5_i32.to_le_bytes()),
            Err(WireError::InvalidLength)
        );
        assert_eq!(encode_intermediate(&[]), Err(WireError::InvalidLength));
        assert_eq!(encode_intermediate(&[0; 3]), Err(WireError::InvalidLength));
        assert_eq!(
            encode_padded_intermediate(&[0; 3], &[]),
            Err(WireError::InvalidLength)
        );
        assert_eq!(
            encode_padded_intermediate(&[0; 4], &[0; 4]),
            Err(WireError::InvalidPadding)
        );
        let mut decoder = Decoder::with_limit(Transport::PaddedIntermediate, 16);
        assert_eq!(
            decoder.push(&13_i32.to_le_bytes()),
            Err(WireError::PacketTooLarge)
        );
        Ok(())
    }

    #[test]
    fn empty_and_non_canonical_abridged_packets_are_rejected() -> Result<(), WireError> {
        assert_eq!(encode_abridged(&[]), Err(WireError::InvalidLength));
        let mut decoder = Decoder::new(Transport::Abridged);
        assert_eq!(
            decoder.push(&[0x7f, 1, 0, 0]),
            Err(WireError::InvalidLength)
        );
        Ok(())
    }
}
