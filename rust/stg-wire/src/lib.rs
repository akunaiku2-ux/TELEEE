#![no_std]
#![forbid(unsafe_code)]

//! Sans-I/O MTProto transport framing.
//!
//! The decoder owns no socket and performs no I/O. It accepts arbitrary
//! fragmentation and multiple complete frames in one input chunk. Each declared
//! packet is bounded by the configured limit; the aggregate incomplete-input
//! buffer has a separate 16 MiB cap. Padded Intermediate and encrypted records
//! return `UnsupportedTransport` rather than being guessed.

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;

pub const MAX_PACKET_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_DECODER_BUFFER_BYTES: usize = MAX_PACKET_BYTES;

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
        };
        f.write_str(text)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Header {
    header_len: usize,
    packet_len: usize,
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
            let packet_len =
                usize::try_from(i32::from_le_bytes([input[0], input[1], input[2], input[3]]))
                    .map_err(|_| WireError::InvalidLength)?;
            if packet_len < 4 {
                return Err(WireError::InvalidLength);
            }
            Ok(Some(Header {
                header_len: 4,
                packet_len,
            }))
        }
        Transport::PaddedIntermediate => Err(WireError::UnsupportedTransport),
    }
}

pub struct Decoder {
    transport: Transport,
    buffer: Vec<u8>,
    max_packet: usize,
}

impl Decoder {
    pub fn new(transport: Transport) -> Self {
        Self::with_limit(transport, MAX_PACKET_BYTES)
    }

    pub fn with_limit(transport: Transport, max_packet: usize) -> Self {
        Self {
            transport,
            buffer: Vec::new(),
            max_packet: max_packet.min(MAX_PACKET_BYTES),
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
        if new_len > MAX_DECODER_BUFFER_BYTES {
            return Err(WireError::BufferOverflow);
        }
        self.buffer
            .try_reserve(bytes.len())
            .map_err(|_| WireError::BufferOverflow)?;
        self.buffer.extend_from_slice(bytes);
        // Fail as soon as a complete header declares an oversized packet; do
        // not wait for the declared body to arrive.
        if let Some(parsed) = header(&self.buffer, self.transport)? {
            if parsed.packet_len > self.max_packet {
                return Err(WireError::PacketTooLarge);
            }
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
        let payload_len = payload_slice.len();
        let mut payload = Vec::new();
        payload
            .try_reserve(payload_len)
            .map_err(|_| WireError::BufferOverflow)?;
        payload.extend_from_slice(payload_slice);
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
    if units >= 0x7f && units > 0x00ff_ffff {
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

pub fn encode_intermediate(payload: &[u8]) -> Result<Vec<u8>, WireError> {
    let packet_len = payload
        .len()
        .checked_add(4)
        .ok_or(WireError::LengthOverflow)?;
    if packet_len > MAX_PACKET_BYTES || packet_len > i32::MAX as usize {
        return Err(WireError::PacketTooLarge);
    }
    let mut output = Vec::new();
    output
        .try_reserve(packet_len)
        .map_err(|_| WireError::BufferOverflow)?;
    output.extend_from_slice(&(packet_len as i32).to_le_bytes());
    output.extend_from_slice(payload);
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
    fn invalid_and_oversized_packets_fail_closed() -> Result<(), WireError> {
        let mut decoder = Decoder::with_limit(Transport::Intermediate, 16);
        assert_eq!(
            decoder.push(&17_i32.to_le_bytes()),
            Err(WireError::PacketTooLarge)
        );
        let mut decoder = Decoder::new(Transport::PaddedIntermediate);
        assert_eq!(decoder.push(&[0; 4]), Err(WireError::UnsupportedTransport));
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
