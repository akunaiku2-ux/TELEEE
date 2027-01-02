#![forbid(unsafe_code)]

//! Sans-I/O MTProto 2.0 encrypted record layer.
//!
//! This module implements the authenticated encryption envelope, not a socket
//! or an authorization-key handshake. The caller supplies the 256-byte auth
//! key, its wire-format key identifier, the direction of the record, and all
//! random padding. No randomness or clock is hidden in this module.
//!
//! The external header is `auth_key_id || msg_key`. The encrypted plaintext is
//! `salt || session_id || msg_id || seq_no || message_data_length || body ||
//! padding`. MTProto 2.0 includes the padding in `msg_key`; decryption therefore
//! verifies the key before interpreting any inner field. AES-256-IGE uses the
//! 32-byte IV derived by the MTProto KDF as two initial 16-byte blocks. Body
//! bytes are not dispatched here; constructor-aware callers must run the existing
//! fail-closed manual/service policy before using a decrypted `Object`.

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;

use aes::cipher::{Array, BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::{Aes256, Block};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use zeroize::Zeroize;

use crate::message_id::MessageIdError;
use crate::mtproto::{
    MAX_MESSAGE_BODY_BYTES, MtprotoError, ReceiveOutcome, ReplayDecision, ReplayTracker,
    is_content_related,
};

pub use crate::message_id::{SERVER_TIME_FUTURE_WINDOW_SECONDS, SERVER_TIME_PAST_WINDOW_SECONDS};

pub const AUTH_KEY_BYTES: usize = 256;
pub const AUTH_KEY_ID_BYTES: usize = 8;
pub const RECORD_HEADER_BYTES: usize = 24;
pub const RECORD_INNER_HEADER_BYTES: usize = 32;
pub const AES_BLOCK_BYTES: usize = 16;
pub const MIN_PADDING_BYTES: usize = 12;
pub const MAX_PADDING_BYTES: usize = 1024;
pub const MIN_RECORD_PLAINTEXT_BYTES: usize = RECORD_INNER_HEADER_BYTES + 4 + MIN_PADDING_BYTES;
/// Includes the inner header, the largest body, and the largest permitted
/// padding. Both the maximum body and the maximum padding are block-aligned.
pub const MAX_RECORD_PLAINTEXT_BYTES: usize =
    MAX_MESSAGE_BODY_BYTES + RECORD_INNER_HEADER_BYTES + MAX_PADDING_BYTES;
pub const MAX_RECORD_ENVELOPE_BYTES: usize = RECORD_HEADER_BYTES + MAX_RECORD_PLAINTEXT_BYTES;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordDirection {
    /// Client to server: KDF `x = 0`, and client msg_id is divisible by four.
    ClientToServer,
    /// Server to client: KDF `x = 8`, and server msg_id is odd.
    ServerToClient,
}

impl RecordDirection {
    const fn x(self) -> usize {
        match self {
            Self::ClientToServer => 0,
            Self::ServerToClient => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordError {
    InvalidAuthKey,
    InvalidAuthKeyId,
    InvalidEnvelopeLength,
    InvalidCiphertextLength,
    InvalidPlaintextLength,
    MessageKeyMismatch,
    InvalidMessageId,
    InvalidSeqNo,
    InvalidSession,
    InvalidBodyLength,
    BodyTooLarge,
    InvalidPadding,
    MessageOutsideTimeWindow,
    TimeNotSynchronized,
    TimeOverflow,
    RandomSourceFailed,
    ReplayTooOld,
    AllocationFailed,
    Protocol(MtprotoError),
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::InvalidAuthKey => "invalid or empty authorization key",
            Self::InvalidAuthKeyId => "unknown authorization key identifier",
            Self::InvalidEnvelopeLength => "invalid encrypted record envelope length",
            Self::InvalidCiphertextLength => {
                "encrypted record is not a bounded whole-block sequence"
            }
            Self::InvalidPlaintextLength => "invalid decrypted record plaintext length",
            Self::MessageKeyMismatch => "MTProto message key verification failed",
            Self::InvalidMessageId => "invalid record message identifier or direction parity",
            Self::InvalidSeqNo => "invalid record sequence number",
            Self::InvalidSession => "record session identifier does not match",
            Self::InvalidBodyLength => {
                "record body length must be at least four bytes and a multiple of four"
            }
            Self::BodyTooLarge => "record body exceeds its local limit",
            Self::InvalidPadding => "record padding length or alignment is invalid",
            Self::MessageOutsideTimeWindow => {
                "record msg_id is outside the synchronized time window"
            }
            Self::TimeNotSynchronized => "encrypted records require a synchronized server clock",
            Self::TimeOverflow => "record time-window arithmetic overflowed",
            Self::RandomSourceFailed => "injected random source failed",
            Self::ReplayTooOld => "record msg_id is older than the bounded replay window",
            Self::AllocationFailed => "record allocation failed",
            Self::Protocol(error) => return write!(f, "record protocol error: {error}"),
        };
        f.write_str(text)
    }
}

impl From<MtprotoError> for RecordError {
    fn from(error: MtprotoError) -> Self {
        Self::Protocol(error)
    }
}

impl From<MessageIdError> for RecordError {
    fn from(error: MessageIdError) -> Self {
        match error {
            MessageIdError::InvalidMessageId
            | MessageIdError::InvalidMessageType
            | MessageIdError::UnknownYield(_)
            | MessageIdError::MessageIdOverflow
            | MessageIdError::MessageIdExhausted => Self::InvalidMessageId,
            MessageIdError::InvalidTime | MessageIdError::TimeNotInitialized => {
                Self::TimeNotSynchronized
            }
            MessageIdError::TimeOverflow => Self::TimeOverflow,
            MessageIdError::MessageOutsideTimeWindow => Self::MessageOutsideTimeWindow,
        }
    }
}

/// A unit error returned by an injected random source. Details are deliberately
/// not propagated into record errors or logs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RandomSourceError;

impl fmt::Display for RandomSourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("random source failed")
    }
}

impl From<RandomSourceError> for RecordError {
    fn from(_error: RandomSourceError) -> Self {
        Self::RandomSourceFailed
    }
}

/// A caller-provided CSPRNG adapter. Implementations must provide
/// cryptographically secure random bytes; this trait does not select an OS RNG.
pub trait RandomSource {
    fn fill_bytes(&mut self, output: &mut [u8]) -> Result<(), RandomSourceError>;

    fn next_u8(&mut self) -> Result<u8, RandomSourceError> {
        let mut byte = [0_u8; 1];
        self.fill_bytes(&mut byte)?;
        Ok(byte[0])
    }
}

/// An owned authorization key with redacted debugging and zeroization on drop.
/// The identifier is supplied by the handshake layer; deriving it with SHA-1
/// is deliberately separate from this MTProto 2.0 record increment.
pub struct AuthKey {
    value: [u8; AUTH_KEY_BYTES],
    id: [u8; AUTH_KEY_ID_BYTES],
}

impl AuthKey {
    pub fn new(
        mut value: [u8; AUTH_KEY_BYTES],
        mut id: [u8; AUTH_KEY_ID_BYTES],
    ) -> Result<Self, RecordError> {
        if value.iter().all(|byte| *byte == 0) || id.iter().all(|byte| *byte == 0) {
            value.as_mut_slice().zeroize();
            id.as_mut_slice().zeroize();
            return Err(RecordError::InvalidAuthKey);
        }
        Ok(Self { value, id })
    }

    pub fn from_u64(value: [u8; AUTH_KEY_BYTES], id: u64) -> Result<Self, RecordError> {
        Self::new(value, id.to_le_bytes())
    }

    /// Returns the public wire-format identifier, never the secret key value.
    pub fn id(&self) -> [u8; AUTH_KEY_ID_BYTES] {
        self.id
    }
}

impl fmt::Debug for AuthKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AuthKey(REDACTED)")
    }
}

impl Drop for AuthKey {
    fn drop(&mut self) {
        self.value.as_mut_slice().zeroize();
        self.id.as_mut_slice().zeroize();
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub struct RecordMessage<'a> {
    pub salt: i64,
    pub session_id: i64,
    pub msg_id: i64,
    pub seqno: i32,
    pub body: &'a [u8],
}

impl<'a> RecordMessage<'a> {
    pub const fn new(salt: i64, session_id: i64, msg_id: i64, seqno: i32, body: &'a [u8]) -> Self {
        Self {
            salt,
            session_id,
            msg_id,
            seqno,
            body,
        }
    }
}

impl fmt::Debug for RecordMessage<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecordMessage")
            .field("salt", &self.salt)
            .field("session_id", &self.session_id)
            .field("msg_id", &self.msg_id)
            .field("seqno", &self.seqno)
            .field("body_bytes", &self.body.len())
            .finish()
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct DecryptedRecord {
    pub salt: i64,
    pub session_id: i64,
    pub msg_id: i64,
    pub seqno: i32,
    pub body: Vec<u8>,
    pub padding_len: usize,
}

impl fmt::Debug for DecryptedRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DecryptedRecord")
            .field("salt", &self.salt)
            .field("session_id", &self.session_id)
            .field("msg_id", &self.msg_id)
            .field("seqno", &self.seqno)
            .field("body_bytes", &self.body.len())
            .field("padding_len", &self.padding_len)
            .finish()
    }
}

/// Clock state for receive-side validation. `server_now_unix_seconds` must be
/// derived by the session owner from its synchronized server offset. While the
/// offset is unknown, encrypted records fail closed; unencrypted handshake
/// messages are a separate protocol path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordTime {
    Synchronized { server_now_unix_seconds: i64 },
    Unsynchronized,
}

struct ZeroizingBuffer(Vec<u8>);

impl ZeroizingBuffer {
    fn new(len: usize) -> Result<Self, RecordError> {
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(len)
            .map_err(|_| RecordError::AllocationFailed)?;
        bytes.resize(len, 0);
        Ok(Self(bytes))
    }
}

impl Drop for ZeroizingBuffer {
    fn drop(&mut self) {
        self.0.as_mut_slice().zeroize();
    }
}

struct IgeMaterial {
    key: [u8; 32],
    iv: [u8; 32],
}

impl Drop for IgeMaterial {
    fn drop(&mut self) {
        self.key.as_mut_slice().zeroize();
        self.iv.as_mut_slice().zeroize();
    }
}

fn allocate(len: usize) -> Result<Vec<u8>, RecordError> {
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(len)
        .map_err(|_| RecordError::AllocationFailed)?;
    bytes.resize(len, 0);
    Ok(bytes)
}

fn copy_bytes(input: &[u8]) -> Result<Vec<u8>, RecordError> {
    let mut output = Vec::new();
    output
        .try_reserve_exact(input.len())
        .map_err(|_| RecordError::AllocationFailed)?;
    output.extend_from_slice(input);
    Ok(output)
}

fn put(output: &mut [u8], start: usize, bytes: &[u8]) -> Result<(), RecordError> {
    let end = start
        .checked_add(bytes.len())
        .ok_or(RecordError::InvalidPlaintextLength)?;
    output
        .get_mut(start..end)
        .ok_or(RecordError::InvalidPlaintextLength)?
        .copy_from_slice(bytes);
    Ok(())
}

fn read_i64(input: &[u8], start: usize) -> Result<i64, RecordError> {
    let end = start
        .checked_add(8)
        .ok_or(RecordError::InvalidPlaintextLength)?;
    let bytes = input
        .get(start..end)
        .ok_or(RecordError::InvalidPlaintextLength)?;
    let mut raw = [0_u8; 8];
    raw.copy_from_slice(bytes);
    Ok(i64::from_le_bytes(raw))
}

fn read_i32(input: &[u8], start: usize) -> Result<i32, RecordError> {
    let end = start
        .checked_add(4)
        .ok_or(RecordError::InvalidPlaintextLength)?;
    let bytes = input
        .get(start..end)
        .ok_or(RecordError::InvalidPlaintextLength)?;
    let mut raw = [0_u8; 4];
    raw.copy_from_slice(bytes);
    Ok(i32::from_le_bytes(raw))
}

fn validate_body(body_len: usize) -> Result<(), RecordError> {
    if body_len > MAX_MESSAGE_BODY_BYTES {
        return Err(RecordError::BodyTooLarge);
    }
    if body_len < 4 || body_len % 4 != 0 {
        return Err(RecordError::InvalidBodyLength);
    }
    Ok(())
}

fn validate_message_parts(
    direction: RecordDirection,
    msg_id: i64,
    seqno: i32,
    session_id: i64,
    body_len: usize,
    padding_len: usize,
) -> Result<usize, RecordError> {
    if session_id == 0 {
        return Err(RecordError::InvalidSession);
    }
    if msg_id <= 0 {
        return Err(RecordError::InvalidMessageId);
    }
    match direction {
        RecordDirection::ClientToServer => {
            if msg_id & 3 != 0 || msg_id as u32 == 0 {
                return Err(RecordError::InvalidMessageId);
            }
        }
        RecordDirection::ServerToClient => {
            if msg_id & 1 != 1 {
                return Err(RecordError::InvalidMessageId);
            }
        }
    }
    if seqno < 0 {
        return Err(RecordError::InvalidSeqNo);
    }
    validate_body(body_len)?;
    if !(MIN_PADDING_BYTES..=MAX_PADDING_BYTES).contains(&padding_len) {
        return Err(RecordError::InvalidPadding);
    }
    let total = RECORD_INNER_HEADER_BYTES
        .checked_add(body_len)
        .and_then(|length| length.checked_add(padding_len))
        .ok_or(RecordError::InvalidPadding)?;
    if total % AES_BLOCK_BYTES != 0 || total > MAX_RECORD_PLAINTEXT_BYTES {
        return Err(RecordError::InvalidPadding);
    }
    Ok(total)
}

/// Computes the MTProto 2.0 padding length for a body and an optional number
/// of additional 16-byte blocks. The caller remains responsible for supplying
/// random padding bytes of exactly this length.
pub fn padding_len_for(body_len: usize, extra_blocks: usize) -> Result<usize, RecordError> {
    validate_body(body_len)?;
    let unpadded = RECORD_INNER_HEADER_BYTES
        .checked_add(body_len)
        .ok_or(RecordError::InvalidPadding)?;
    let mut base = (AES_BLOCK_BYTES - (unpadded % AES_BLOCK_BYTES)) % AES_BLOCK_BYTES;
    if base < MIN_PADDING_BYTES {
        base += AES_BLOCK_BYTES;
    }
    let extra = extra_blocks
        .checked_mul(AES_BLOCK_BYTES)
        .ok_or(RecordError::InvalidPadding)?;
    let padding = base.checked_add(extra).ok_or(RecordError::InvalidPadding)?;
    if padding > MAX_PADDING_BYTES {
        return Err(RecordError::InvalidPadding);
    }
    let total = unpadded
        .checked_add(padding)
        .ok_or(RecordError::InvalidPadding)?;
    if total % AES_BLOCK_BYTES != 0 || total > MAX_RECORD_PLAINTEXT_BYTES {
        return Err(RecordError::InvalidPadding);
    }
    Ok(padding)
}

fn sha256_parts(parts: &[&[u8]]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(*part);
    }
    let mut digest = hasher.finalize();
    let mut output = [0_u8; 32];
    output.copy_from_slice(digest.as_slice());
    digest.as_mut_slice().zeroize();
    output
}

fn compute_msg_key(
    key: &AuthKey,
    direction: RecordDirection,
    plaintext: &[u8],
) -> Result<[u8; 16], RecordError> {
    let x = direction.x();
    let fragment = key
        .value
        .get(88 + x..120 + x)
        .ok_or(RecordError::InvalidAuthKey)?;
    let mut large = sha256_parts(&[fragment, plaintext]);
    let mut msg_key = [0_u8; 16];
    msg_key.copy_from_slice(&large[8..24]);
    large.zeroize();
    Ok(msg_key)
}

fn derive_ige_material(
    key: &AuthKey,
    msg_key: &[u8; 16],
    direction: RecordDirection,
) -> Result<IgeMaterial, RecordError> {
    let x = direction.x();
    let key_a = key
        .value
        .get(x..x + 36)
        .ok_or(RecordError::InvalidAuthKey)?;
    let key_b = key
        .value
        .get(40 + x..76 + x)
        .ok_or(RecordError::InvalidAuthKey)?;
    let mut sha256_a = sha256_parts(&[msg_key.as_slice(), key_a]);
    let mut sha256_b = sha256_parts(&[key_b, msg_key.as_slice()]);
    let mut aes_key = [0_u8; 32];
    aes_key[..8].copy_from_slice(&sha256_a[..8]);
    aes_key[8..24].copy_from_slice(&sha256_b[8..24]);
    aes_key[24..].copy_from_slice(&sha256_a[24..]);
    let mut aes_iv = [0_u8; 32];
    aes_iv[..8].copy_from_slice(&sha256_b[..8]);
    aes_iv[8..24].copy_from_slice(&sha256_a[8..24]);
    aes_iv[24..].copy_from_slice(&sha256_b[24..]);
    sha256_a.zeroize();
    sha256_b.zeroize();
    Ok(IgeMaterial {
        key: aes_key,
        iv: aes_iv,
    })
}

fn aes256(material: &IgeMaterial) -> Aes256 {
    let mut key = Array::from(material.key);
    let cipher = Aes256::new(&key);
    key.as_mut_slice().zeroize();
    cipher
}

/// Encrypts whole blocks with the two-block IGE initialization vector used by
/// MTProto. The input and output must have identical nonzero block-aligned
/// lengths; no padding is added implicitly.
fn ige_encrypt(material: &IgeMaterial, input: &[u8], output: &mut [u8]) -> Result<(), RecordError> {
    if input.is_empty() || input.len() != output.len() || input.len() % AES_BLOCK_BYTES != 0 {
        return Err(RecordError::InvalidPlaintextLength);
    }
    let cipher = aes256(material);
    let mut previous_ciphertext = [0_u8; AES_BLOCK_BYTES];
    let mut previous_plaintext = [0_u8; AES_BLOCK_BYTES];
    previous_ciphertext.copy_from_slice(&material.iv[..AES_BLOCK_BYTES]);
    previous_plaintext.copy_from_slice(&material.iv[AES_BLOCK_BYTES..]);

    for (input_block, output_block) in input
        .chunks_exact(AES_BLOCK_BYTES)
        .zip(output.chunks_exact_mut(AES_BLOCK_BYTES))
    {
        let mut plain_block = [0_u8; AES_BLOCK_BYTES];
        plain_block.copy_from_slice(input_block);
        let mut block = Block::from([0_u8; AES_BLOCK_BYTES]);
        for index in 0..AES_BLOCK_BYTES {
            block.as_mut_slice()[index] = plain_block[index] ^ previous_ciphertext[index];
        }
        cipher.encrypt_block(&mut block);
        let mut ciphertext_block: [u8; AES_BLOCK_BYTES] = block.into();
        for index in 0..AES_BLOCK_BYTES {
            ciphertext_block[index] ^= previous_plaintext[index];
        }
        output_block.copy_from_slice(&ciphertext_block);
        previous_plaintext = plain_block;
        previous_ciphertext = ciphertext_block;
        plain_block.zeroize();
        ciphertext_block.zeroize();
    }
    previous_plaintext.zeroize();
    previous_ciphertext.zeroize();
    Ok(())
}

/// Internal handshake wrapper around the same AES-256-IGE primitive used by
/// encrypted records. The key and IV are copied into a zeroizing material
/// owner; no socket, random source, or record authentication is implied.
pub(crate) fn ige_encrypt_exchange(
    key: &[u8; 32],
    iv: &[u8; 32],
    input: &[u8],
    output: &mut [u8],
) -> Result<(), RecordError> {
    let material = IgeMaterial { key: *key, iv: *iv };
    ige_encrypt(&material, input, output)
}

/// Internal handshake decryption wrapper. Authentication of the resulting
/// `data_with_hash` is performed by the handshake codec, not by this function.
pub(crate) fn ige_decrypt_exchange(
    key: &[u8; 32],
    iv: &[u8; 32],
    input: &[u8],
    output: &mut [u8],
) -> Result<(), RecordError> {
    let material = IgeMaterial { key: *key, iv: *iv };
    ige_decrypt(&material, input, output)
}

/// Decrypts whole blocks with AES-256-IGE. Authentication of the resulting
/// plaintext is deliberately performed by `decrypt_record`, not here.
fn ige_decrypt(material: &IgeMaterial, input: &[u8], output: &mut [u8]) -> Result<(), RecordError> {
    if input.is_empty() || input.len() != output.len() || input.len() % AES_BLOCK_BYTES != 0 {
        return Err(RecordError::InvalidCiphertextLength);
    }
    let cipher = aes256(material);
    let mut previous_ciphertext = [0_u8; AES_BLOCK_BYTES];
    let mut previous_plaintext = [0_u8; AES_BLOCK_BYTES];
    previous_ciphertext.copy_from_slice(&material.iv[..AES_BLOCK_BYTES]);
    previous_plaintext.copy_from_slice(&material.iv[AES_BLOCK_BYTES..]);

    for (input_block, output_block) in input
        .chunks_exact(AES_BLOCK_BYTES)
        .zip(output.chunks_exact_mut(AES_BLOCK_BYTES))
    {
        let mut ciphertext_block = [0_u8; AES_BLOCK_BYTES];
        ciphertext_block.copy_from_slice(input_block);
        let mut block = Block::from([0_u8; AES_BLOCK_BYTES]);
        for index in 0..AES_BLOCK_BYTES {
            block.as_mut_slice()[index] = ciphertext_block[index] ^ previous_plaintext[index];
        }
        cipher.decrypt_block(&mut block);
        let mut plain_block: [u8; AES_BLOCK_BYTES] = block.into();
        for index in 0..AES_BLOCK_BYTES {
            plain_block[index] ^= previous_ciphertext[index];
        }
        output_block.copy_from_slice(&plain_block);
        previous_plaintext = plain_block;
        previous_ciphertext = ciphertext_block;
        plain_block.zeroize();
        ciphertext_block.zeroize();
    }
    previous_plaintext.zeroize();
    previous_ciphertext.zeroize();
    Ok(())
}

/// Encrypts one complete MTProto 2.0 record. `padding` must contain exactly
/// the caller-selected random bytes and satisfy `padding_len_for` alignment.
/// Production callers should prefer `encrypt_record_random` so the CSPRNG also
/// selects the extra padding blocks.
pub fn encrypt_record(
    key: &AuthKey,
    direction: RecordDirection,
    message: &RecordMessage<'_>,
    padding: &[u8],
) -> Result<Vec<u8>, RecordError> {
    let total = validate_message_parts(
        direction,
        message.msg_id,
        message.seqno,
        message.session_id,
        message.body.len(),
        padding.len(),
    )?;
    let body_len = i32::try_from(message.body.len()).map_err(|_| RecordError::BodyTooLarge)?;
    let mut plaintext = ZeroizingBuffer::new(total)?;
    put(&mut plaintext.0, 0, &message.salt.to_le_bytes())?;
    put(&mut plaintext.0, 8, &message.session_id.to_le_bytes())?;
    put(&mut plaintext.0, 16, &message.msg_id.to_le_bytes())?;
    put(&mut plaintext.0, 24, &message.seqno.to_le_bytes())?;
    put(&mut plaintext.0, 28, &body_len.to_le_bytes())?;
    put(&mut plaintext.0, RECORD_INNER_HEADER_BYTES, message.body)?;
    let padding_start = RECORD_INNER_HEADER_BYTES
        .checked_add(message.body.len())
        .ok_or(RecordError::InvalidPlaintextLength)?;
    put(&mut plaintext.0, padding_start, padding)?;

    let msg_key = compute_msg_key(key, direction, &plaintext.0)?;
    let material = derive_ige_material(key, &msg_key, direction)?;
    let mut encrypted = ZeroizingBuffer::new(total)?;
    ige_encrypt(&material, &plaintext.0, &mut encrypted.0)?;

    let envelope_len = RECORD_HEADER_BYTES
        .checked_add(total)
        .ok_or(RecordError::InvalidEnvelopeLength)?;
    if envelope_len > MAX_RECORD_ENVELOPE_BYTES {
        return Err(RecordError::InvalidEnvelopeLength);
    }
    let mut envelope = allocate(envelope_len)?;
    let id = key.id();
    put(&mut envelope, 0, &id)?;
    put(&mut envelope, 8, &msg_key)?;
    put(&mut envelope, RECORD_HEADER_BYTES, &encrypted.0)?;
    Ok(envelope)
}

/// Encrypts a record with an injected CSPRNG. One random byte selects 0–15
/// extra AES blocks; the random source then fills all padding bytes. This keeps
/// random-number generation out of the `no_std` core while making the random
/// input explicit and testable.
pub fn encrypt_record_random<R: RandomSource + ?Sized>(
    key: &AuthKey,
    direction: RecordDirection,
    message: &RecordMessage<'_>,
    random: &mut R,
) -> Result<Vec<u8>, RecordError> {
    validate_body(message.body.len())?;
    let selector = random.next_u8()?;
    let extra_blocks = usize::from(selector & 0x0f);
    let padding_len = padding_len_for(message.body.len(), extra_blocks)?;
    let mut padding = Vec::new();
    padding
        .try_reserve_exact(padding_len)
        .map_err(|_| RecordError::AllocationFailed)?;
    padding.resize(padding_len, 0);
    random.fill_bytes(&mut padding)?;
    encrypt_record(key, direction, message, &padding)
}

/// Decrypts and authenticates one complete MTProto 2.0 record. `direction` is
/// the direction of the sender (normally `ServerToClient` for a client), and
/// `expected_session_id` is mandatory. The `msg_key` comparison is constant
/// time and occurs before any inner field is trusted or body bytes are copied.
pub fn decrypt_record(
    key: &AuthKey,
    direction: RecordDirection,
    envelope: &[u8],
    expected_session_id: i64,
) -> Result<DecryptedRecord, RecordError> {
    if expected_session_id == 0 {
        return Err(RecordError::InvalidSession);
    }
    if envelope.len() < RECORD_HEADER_BYTES || envelope.len() > MAX_RECORD_ENVELOPE_BYTES {
        return Err(RecordError::InvalidEnvelopeLength);
    }
    let expected_id = key.id();
    let actual_id = envelope
        .get(..AUTH_KEY_ID_BYTES)
        .ok_or(RecordError::InvalidEnvelopeLength)?;
    if !bool::from(expected_id.as_slice().ct_eq(actual_id)) {
        return Err(RecordError::InvalidAuthKeyId);
    }
    let ciphertext = envelope
        .get(RECORD_HEADER_BYTES..)
        .ok_or(RecordError::InvalidEnvelopeLength)?;
    if ciphertext.len() < MIN_RECORD_PLAINTEXT_BYTES
        || ciphertext.len() > MAX_RECORD_PLAINTEXT_BYTES
        || ciphertext.len() % AES_BLOCK_BYTES != 0
    {
        return Err(RecordError::InvalidCiphertextLength);
    }
    let mut supplied_msg_key = [0_u8; 16];
    supplied_msg_key.copy_from_slice(
        envelope
            .get(AUTH_KEY_ID_BYTES..RECORD_HEADER_BYTES)
            .ok_or(RecordError::InvalidEnvelopeLength)?,
    );
    let material = derive_ige_material(key, &supplied_msg_key, direction)?;
    let mut plaintext = ZeroizingBuffer::new(ciphertext.len())?;
    ige_decrypt(&material, ciphertext, &mut plaintext.0)?;
    let mut expected_msg_key = compute_msg_key(key, direction, &plaintext.0)?;
    let verified = bool::from(
        expected_msg_key
            .as_slice()
            .ct_eq(supplied_msg_key.as_slice()),
    );
    expected_msg_key.zeroize();
    supplied_msg_key.zeroize();
    if !verified {
        return Err(RecordError::MessageKeyMismatch);
    }

    let salt = read_i64(&plaintext.0, 0)?;
    let session_id = read_i64(&plaintext.0, 8)?;
    let msg_id = read_i64(&plaintext.0, 16)?;
    let seqno = read_i32(&plaintext.0, 24)?;
    if session_id != expected_session_id {
        return Err(RecordError::InvalidSession);
    }
    let body_len_signed = read_i32(&plaintext.0, 28)?;
    if body_len_signed < 0 {
        return Err(RecordError::InvalidBodyLength);
    }
    let body_len = usize::try_from(body_len_signed).map_err(|_| RecordError::InvalidBodyLength)?;
    let body_end = RECORD_INNER_HEADER_BYTES
        .checked_add(body_len)
        .ok_or(RecordError::InvalidBodyLength)?;
    if body_end > plaintext.0.len() {
        return Err(RecordError::InvalidBodyLength);
    }
    let padding_len = plaintext
        .0
        .len()
        .checked_sub(body_end)
        .ok_or(RecordError::InvalidPadding)?;
    validate_message_parts(direction, msg_id, seqno, session_id, body_len, padding_len)?;
    let body = copy_bytes(
        plaintext
            .0
            .get(RECORD_INNER_HEADER_BYTES..body_end)
            .ok_or(RecordError::InvalidBodyLength)?,
    )?;
    Ok(DecryptedRecord {
        salt,
        session_id,
        msg_id,
        seqno,
        body,
        padding_len,
    })
}

/// Validates record metadata needed before a session owner may observe its
/// server timestamp.
///
/// This checks the expected nonzero session, server direction, message ID,
/// sequence number, body length, and padding shape. It does **not** authenticate
/// the record: callers must supply a `DecryptedRecord` produced by the verified
/// record decryption path. Replay and ACK state are deliberately untouched.
pub fn validate_received_record_metadata(
    record: &DecryptedRecord,
    expected_session_id: i64,
) -> Result<(), RecordError> {
    if expected_session_id == 0 || record.session_id != expected_session_id {
        return Err(RecordError::InvalidSession);
    }
    validate_message_parts(
        RecordDirection::ServerToClient,
        record.msg_id,
        record.seqno,
        record.session_id,
        record.body.len(),
        record.padding_len,
    )?;
    Ok(())
}

/// Validates an incoming server record's session, synchronized time window,
/// and replay state, then returns the ordinary record-layer ACK decision.
/// Duplicate records are not dispatched again, but retain the protocol's
/// parity-based ACK decision so a lost ACK can be repaired. `TooOld` is an
/// error and must cause the packet to be discarded by the connection owner.
/// Service wrappers with special ACK rules must use `AckBatcher::push_service`
/// after their constructor has been validated separately.
///
/// This seconds-based entry point is retained for existing callers. A session
/// owner with a nanosecond `ServerTime` should use
/// `validate_received_record_at_nanos` to avoid truncating the clock.
pub fn validate_received_record(
    record: &DecryptedRecord,
    expected_session_id: i64,
    time: RecordTime,
    tracker: &mut ReplayTracker,
) -> Result<ReceiveOutcome, RecordError> {
    validate_received_record_metadata(record, expected_session_id)?;
    let server_now = match time {
        RecordTime::Synchronized {
            server_now_unix_seconds,
        } => server_now_unix_seconds,
        RecordTime::Unsynchronized => return Err(RecordError::TimeNotSynchronized),
    };
    if server_now < 0 {
        return Err(RecordError::TimeNotSynchronized);
    }
    crate::message_id::validate_server_message_id(record.msg_id, server_now)?;
    observe_received_record(record, tracker)
}

/// Nanosecond-precision variant of `validate_received_record`.
///
/// The caller must derive `server_now_unix_nanos` from a synchronized server
/// clock. Metadata is checked before the time window or replay state; duplicate
/// records still return their independent parity-based ACK decision.
pub fn validate_received_record_at_nanos(
    record: &DecryptedRecord,
    expected_session_id: i64,
    server_now_unix_nanos: i64,
    tracker: &mut ReplayTracker,
) -> Result<ReceiveOutcome, RecordError> {
    validate_received_record_metadata(record, expected_session_id)?;
    if server_now_unix_nanos < 0 {
        return Err(RecordError::TimeNotSynchronized);
    }
    crate::message_id::validate_server_message_id_nanos(record.msg_id, server_now_unix_nanos)?;
    observe_received_record(record, tracker)
}

fn observe_received_record(
    record: &DecryptedRecord,
    tracker: &mut ReplayTracker,
) -> Result<ReceiveOutcome, RecordError> {
    let replay = tracker.observe(record.msg_id)?;
    if replay == ReplayDecision::TooOld {
        return Err(RecordError::ReplayTooOld);
    }
    Ok(ReceiveOutcome {
        replay,
        acknowledge: is_content_related(record.seqno),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn test_key() -> Result<AuthKey, RecordError> {
        let mut value = [0_u8; AUTH_KEY_BYTES];
        for (index, byte) in value.iter_mut().enumerate() {
            *byte = index as u8;
        }
        AuthKey::new(value, [50, 209, 88, 110, 164, 87, 223, 200])
    }

    fn array<const N: usize>(input: &[u8]) -> Result<[u8; N], RecordError> {
        input
            .try_into()
            .map_err(|_| RecordError::InvalidPlaintextLength)
    }

    #[test]
    fn kdf_matches_independent_gotd_vectors() -> Result<(), RecordError> {
        let key = test_key()?;
        let msg_key = array::<16>(&(0_u8..16).collect::<Vec<_>>())?;
        let client = derive_ige_material(&key, &msg_key, RecordDirection::ClientToServer)?;
        assert_eq!(
            client.key,
            [
                112, 78, 208, 156, 139, 65, 102, 138, 232, 249, 157, 36, 71, 56, 247, 29, 189, 220,
                68, 70, 155, 107, 189, 74, 168, 87, 61, 208, 66, 189, 5, 158,
            ]
        );
        assert_eq!(
            client.iv,
            [
                77, 38, 96, 0, 165, 80, 237, 171, 191, 76, 124, 228, 15, 208, 4, 60, 201, 34, 48,
                24, 76, 211, 23, 165, 204, 156, 36, 130, 253, 59, 147, 24,
            ]
        );
        let server = derive_ige_material(&key, &msg_key, RecordDirection::ServerToClient)?;
        assert_eq!(
            server.key,
            [
                33, 119, 37, 121, 155, 36, 88, 6, 69, 129, 116, 161, 252, 251, 200, 131, 144, 104,
                7, 177, 80, 51, 253, 208, 234, 43, 77, 105, 207, 156, 54, 78,
            ]
        );
        assert_eq!(
            server.iv,
            [
                102, 154, 101, 56, 145, 122, 79, 165, 108, 163, 35, 96, 164, 49, 201, 22, 11, 228,
                173, 136, 113, 64, 152, 13, 171, 145, 206, 123, 220, 71, 255, 188,
            ]
        );
        Ok(())
    }

    #[test]
    fn aes256_ige_matches_independent_openssl_vector() -> Result<(), RecordError> {
        // key[0..32], IV[32..64], plaintext[64..112], ciphertext[112..160].
        // Ciphertext was generated with OpenSSL AES-256-ECB and the gotd IGE
        // composition, independently of this Rust implementation.
        let vector = include_bytes!("../tests/fixtures/record-ige-aes256.bin");
        let material = IgeMaterial {
            key: array::<32>(&vector[..32])?,
            iv: array::<32>(&vector[32..64])?,
        };
        let plaintext = &vector[64..112];
        let expected = &vector[112..160];
        let mut encrypted = allocate(plaintext.len())?;
        ige_encrypt(&material, plaintext, &mut encrypted)?;
        assert_eq!(encrypted.as_slice(), expected);
        let mut decrypted = allocate(expected.len())?;
        ige_decrypt(&material, expected, &mut decrypted)?;
        assert_eq!(decrypted.as_slice(), plaintext);
        Ok(())
    }

    #[test]
    fn ige_rejects_partial_blocks_without_implicit_padding() -> Result<(), RecordError> {
        let material = IgeMaterial {
            key: [1; 32],
            iv: [2; 32],
        };
        let mut output = allocate(AES_BLOCK_BYTES)?;
        assert_eq!(
            ige_encrypt(&material, &[0_u8; 15], &mut output),
            Err(RecordError::InvalidPlaintextLength)
        );
        assert_eq!(
            ige_decrypt(&material, &[0_u8; 15], &mut output),
            Err(RecordError::InvalidCiphertextLength)
        );
        assert_eq!(
            ige_encrypt(&material, &[0_u8; 16], &mut output[..15]),
            Err(RecordError::InvalidPlaintextLength)
        );
        Ok(())
    }

    #[test]
    fn mtproto2_envelopes_match_independent_vectors() -> Result<(), RecordError> {
        let key = test_key()?;
        let session_id = 2_345_512_351;
        let client_body = [0x11, 0x22, 0x33, 0x44];
        let client_padding: [u8; 12] = core::array::from_fn(|index| 0x80 + index as u8);
        let client_message =
            RecordMessage::new(1_034, session_id, 0x6553_f100_0000_0004, 1, &client_body);
        let client_expected =
            include_bytes!("../tests/fixtures/record-mtproto2-client-envelope.bin");
        let client_envelope = encrypt_record(
            &key,
            RecordDirection::ClientToServer,
            &client_message,
            &client_padding,
        )?;
        assert_eq!(client_envelope.as_slice(), &client_expected[..]);
        let client_decoded = decrypt_record(
            &key,
            RecordDirection::ClientToServer,
            &client_envelope,
            session_id,
        )?;
        assert_eq!(client_decoded.salt, 1_034);
        assert_eq!(client_decoded.session_id, session_id);
        assert_eq!(client_decoded.msg_id, client_message.msg_id);
        assert_eq!(client_decoded.seqno, 1);
        assert_eq!(client_decoded.body.as_slice(), &client_body[..]);
        assert_eq!(client_decoded.padding_len, client_padding.len());

        let server_body = [0x55; 8];
        let server_padding: [u8; 24] = core::array::from_fn(|index| 0x40 + index as u8);
        let server_message =
            RecordMessage::new(1_034, session_id, 0x6553_f100_0000_0001, 2, &server_body);
        let server_expected =
            include_bytes!("../tests/fixtures/record-mtproto2-server-envelope.bin");
        let server_envelope = encrypt_record(
            &key,
            RecordDirection::ServerToClient,
            &server_message,
            &server_padding,
        )?;
        assert_eq!(server_envelope.as_slice(), &server_expected[..]);
        let server_decoded = decrypt_record(
            &key,
            RecordDirection::ServerToClient,
            &server_envelope,
            session_id,
        )?;
        assert_eq!(server_decoded.body.as_slice(), &server_body[..]);
        assert_eq!(server_decoded.seqno, 2);
        assert_eq!(server_decoded.padding_len, server_padding.len());
        Ok(())
    }

    #[test]
    fn record_tamper_direction_and_session_are_fail_closed() -> Result<(), RecordError> {
        let key = test_key()?;
        let session_id = 2_345_512_351;
        let body = [0x11, 0x22, 0x33, 0x44];
        let message = RecordMessage::new(1_034, session_id, 0x6553_f100_0000_0004, 1, &body);
        let padding = [0xa5; 12];
        let envelope = encrypt_record(&key, RecordDirection::ClientToServer, &message, &padding)?;

        let mut ciphertext_tamper = envelope.clone();
        ciphertext_tamper[RECORD_HEADER_BYTES + 28] ^= 1;
        assert_eq!(
            decrypt_record(
                &key,
                RecordDirection::ClientToServer,
                &ciphertext_tamper,
                session_id,
            ),
            Err(RecordError::MessageKeyMismatch)
        );
        let mut key_tamper = envelope.clone();
        key_tamper[AUTH_KEY_ID_BYTES] ^= 1;
        assert_eq!(
            decrypt_record(
                &key,
                RecordDirection::ClientToServer,
                &key_tamper,
                session_id,
            ),
            Err(RecordError::MessageKeyMismatch)
        );
        let mut id_tamper = envelope.clone();
        id_tamper[0] ^= 1;
        assert_eq!(
            decrypt_record(
                &key,
                RecordDirection::ClientToServer,
                &id_tamper,
                session_id,
            ),
            Err(RecordError::InvalidAuthKeyId)
        );
        assert_eq!(
            decrypt_record(&key, RecordDirection::ServerToClient, &envelope, session_id,),
            Err(RecordError::MessageKeyMismatch)
        );
        assert_eq!(
            decrypt_record(
                &key,
                RecordDirection::ClientToServer,
                &envelope,
                session_id + 1,
            ),
            Err(RecordError::InvalidSession)
        );
        let mut short = envelope;
        short.pop();
        assert_eq!(
            decrypt_record(&key, RecordDirection::ClientToServer, &short, session_id,),
            Err(RecordError::InvalidCiphertextLength)
        );
        Ok(())
    }

    fn raw_plaintext(
        session_id: i64,
        msg_id: i64,
        seqno: i32,
        declared_body_len: i32,
        body: &[u8],
        padding: &[u8],
    ) -> Vec<u8> {
        let mut plaintext = vec![0_u8; RECORD_INNER_HEADER_BYTES + body.len() + padding.len()];
        plaintext[0..8].copy_from_slice(&1_034_i64.to_le_bytes());
        plaintext[8..16].copy_from_slice(&session_id.to_le_bytes());
        plaintext[16..24].copy_from_slice(&msg_id.to_le_bytes());
        plaintext[24..28].copy_from_slice(&seqno.to_le_bytes());
        plaintext[28..32].copy_from_slice(&declared_body_len.to_le_bytes());
        plaintext[RECORD_INNER_HEADER_BYTES..RECORD_INNER_HEADER_BYTES + body.len()]
            .copy_from_slice(body);
        plaintext[RECORD_INNER_HEADER_BYTES + body.len()..].copy_from_slice(padding);
        plaintext
    }

    fn encrypt_raw_for_test(
        key: &AuthKey,
        direction: RecordDirection,
        plaintext: &[u8],
    ) -> Result<Vec<u8>, RecordError> {
        let msg_key = compute_msg_key(key, direction, plaintext)?;
        let material = derive_ige_material(key, &msg_key, direction)?;
        let mut encrypted = allocate(plaintext.len())?;
        ige_encrypt(&material, plaintext, &mut encrypted)?;
        let mut envelope = allocate(RECORD_HEADER_BYTES + plaintext.len())?;
        put(&mut envelope, 0, &key.id())?;
        put(&mut envelope, 8, &msg_key)?;
        put(&mut envelope, RECORD_HEADER_BYTES, &encrypted)?;
        Ok(envelope)
    }

    #[test]
    fn authenticated_inner_lengths_sessions_and_padding_are_checked() -> Result<(), RecordError> {
        let key = test_key()?;
        let session_id = 42;
        let msg_id = 0x6553_f100_0000_0004;
        let body = [0x11; 4];
        let padding = [0x22; 12];

        let invalid_session = raw_plaintext(0, msg_id, 1, 4, &body, &padding);
        let envelope =
            encrypt_raw_for_test(&key, RecordDirection::ClientToServer, &invalid_session)?;
        assert_eq!(
            decrypt_record(&key, RecordDirection::ClientToServer, &envelope, session_id),
            Err(RecordError::InvalidSession)
        );

        let negative_length = raw_plaintext(session_id, msg_id, 1, -1, &body, &padding);
        let envelope =
            encrypt_raw_for_test(&key, RecordDirection::ClientToServer, &negative_length)?;
        assert_eq!(
            decrypt_record(&key, RecordDirection::ClientToServer, &envelope, session_id),
            Err(RecordError::InvalidBodyLength)
        );

        let excessive_length = raw_plaintext(session_id, msg_id, 1, 60, &body, &padding);
        let envelope =
            encrypt_raw_for_test(&key, RecordDirection::ClientToServer, &excessive_length)?;
        assert_eq!(
            decrypt_record(&key, RecordDirection::ClientToServer, &envelope, session_id),
            Err(RecordError::InvalidBodyLength)
        );

        let short_padding_body = [0x33; 8];
        let short_padding = [0x44; 8];
        let invalid_padding = raw_plaintext(
            session_id,
            msg_id,
            1,
            8,
            &short_padding_body,
            &short_padding,
        );
        let envelope =
            encrypt_raw_for_test(&key, RecordDirection::ClientToServer, &invalid_padding)?;
        assert_eq!(
            decrypt_record(&key, RecordDirection::ClientToServer, &envelope, session_id),
            Err(RecordError::InvalidPadding)
        );
        Ok(())
    }

    #[test]
    fn outgoing_metadata_and_padding_are_fail_closed() -> Result<(), RecordError> {
        let key = test_key()?;
        let body = [0x11; 4];
        assert_eq!(padding_len_for(body.len(), 0)?, 12);
        assert_eq!(padding_len_for(body.len(), 1)?, 28);
        assert_eq!(padding_len_for(body.len(), 63)?, 1_020);
        assert_eq!(
            padding_len_for(body.len(), 64),
            Err(RecordError::InvalidPadding)
        );
        assert_eq!(padding_len_for(MAX_MESSAGE_BODY_BYTES, 0)?, 16);
        assert_eq!(padding_len_for(MAX_MESSAGE_BODY_BYTES, 63)?, 1_024);
        assert_eq!(
            padding_len_for(MAX_MESSAGE_BODY_BYTES, 64),
            Err(RecordError::InvalidPadding)
        );
        for body_len in [0, 3, 5] {
            assert_eq!(
                padding_len_for(body_len, 0),
                Err(RecordError::InvalidBodyLength)
            );
        }
        let valid_padding = [0x5a; 12];
        for msg_id in [1, 2, 3] {
            let message = RecordMessage::new(1, 2, msg_id, 1, &body);
            assert_eq!(
                encrypt_record(
                    &key,
                    RecordDirection::ClientToServer,
                    &message,
                    &valid_padding,
                ),
                Err(RecordError::InvalidMessageId)
            );
        }
        let zero_fraction = RecordMessage::new(1, 2, 0x6553_f100_0000_0000, 1, &body);
        assert_eq!(
            encrypt_record(
                &key,
                RecordDirection::ClientToServer,
                &zero_fraction,
                &valid_padding,
            ),
            Err(RecordError::InvalidMessageId)
        );
        let even_server_id = RecordMessage::new(1, 2, 4, 1, &body);
        assert_eq!(
            encrypt_record(
                &key,
                RecordDirection::ServerToClient,
                &even_server_id,
                &valid_padding,
            ),
            Err(RecordError::InvalidMessageId)
        );
        let message = RecordMessage::new(1, 0, 4, 1, &body);
        assert_eq!(
            encrypt_record(
                &key,
                RecordDirection::ClientToServer,
                &message,
                &valid_padding,
            ),
            Err(RecordError::InvalidSession)
        );
        let message = RecordMessage::new(1, 2, 4, -1, &body);
        assert_eq!(
            encrypt_record(
                &key,
                RecordDirection::ClientToServer,
                &message,
                &valid_padding,
            ),
            Err(RecordError::InvalidSeqNo)
        );
        for padding_len in [0, 11, 13, 1_024, 1_025] {
            let message = RecordMessage::new(1, 2, 4, 1, &body);
            let padding = vec![0; padding_len];
            assert!(
                encrypt_record(&key, RecordDirection::ClientToServer, &message, &padding,).is_err()
            );
        }
        Ok(())
    }

    struct ZeroRandom;

    impl RandomSource for ZeroRandom {
        fn fill_bytes(&mut self, output: &mut [u8]) -> Result<(), RandomSourceError> {
            output.fill(0);
            Ok(())
        }
    }

    struct OnesRandom;

    impl RandomSource for OnesRandom {
        fn fill_bytes(&mut self, output: &mut [u8]) -> Result<(), RandomSourceError> {
            output.fill(0xff);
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
    fn randomness_is_injected_and_fail_closed() -> Result<(), RecordError> {
        let key = test_key()?;
        let body = [0x11; 4];
        let message = RecordMessage::new(1, 2, 4, 1, &body);
        let mut zero = ZeroRandom;
        let zero_envelope =
            encrypt_record_random(&key, RecordDirection::ClientToServer, &message, &mut zero)?;
        let mut ones = OnesRandom;
        let ones_envelope =
            encrypt_record_random(&key, RecordDirection::ClientToServer, &message, &mut ones)?;
        assert_ne!(zero_envelope, ones_envelope);
        assert_ne!(zero_envelope.len(), ones_envelope.len());
        let mut failing = FailingRandom;
        assert_eq!(
            encrypt_record_random(
                &key,
                RecordDirection::ClientToServer,
                &message,
                &mut failing,
            ),
            Err(RecordError::RandomSourceFailed)
        );
        Ok(())
    }

    fn server_record(msg_id: i64) -> DecryptedRecord {
        DecryptedRecord {
            salt: 1,
            session_id: 42,
            msg_id,
            seqno: 1,
            body: vec![0x11; 4],
            padding_len: 12,
        }
    }

    #[test]
    fn receive_time_session_and_replay_are_checked_before_ack() -> Result<(), RecordError> {
        let server_now = 1_700_000_000_i64;
        let high = (server_now as u64) << 32;
        let msg_id = (high | 1) as i64;
        let record = server_record(msg_id);
        let mut unsynchronized = ReplayTracker::new()?;
        assert_eq!(
            validate_received_record(&record, 42, RecordTime::Unsynchronized, &mut unsynchronized,),
            Err(RecordError::TimeNotSynchronized)
        );
        assert!(unsynchronized.is_empty());
        let mut tracker = ReplayTracker::new()?;
        assert_eq!(
            validate_received_record(
                &record,
                41,
                RecordTime::Synchronized {
                    server_now_unix_seconds: server_now,
                },
                &mut tracker,
            ),
            Err(RecordError::InvalidSession)
        );
        assert!(tracker.is_empty());
        let first = validate_received_record(
            &record,
            42,
            RecordTime::Synchronized {
                server_now_unix_seconds: server_now,
            },
            &mut tracker,
        )?;
        assert!(first.acknowledge);
        assert_eq!(first.replay, ReplayDecision::Accepted);
        let duplicate = validate_received_record(
            &record,
            42,
            RecordTime::Synchronized {
                server_now_unix_seconds: server_now,
            },
            &mut tracker,
        )?;
        assert!(duplicate.acknowledge);
        assert_eq!(duplicate.replay, ReplayDecision::Duplicate);

        // Both server yield values are accepted by the shared message-id gate.
        let from_server = server_record((high | 3) as i64);
        let mut from_server_tracker = ReplayTracker::new()?;
        assert!(
            validate_received_record(
                &from_server,
                42,
                RecordTime::Synchronized {
                    server_now_unix_seconds: server_now,
                },
                &mut from_server_tracker,
            )
            .is_ok()
        );

        for (delta, accepted) in [(-300, true), (-301, false), (30, true), (31, false)] {
            let mut boundary_tracker = ReplayTracker::new()?;
            let boundary_id = ((((server_now + delta) as u64) << 32) | 1) as i64;
            let boundary = server_record(boundary_id);
            let result = validate_received_record(
                &boundary,
                42,
                RecordTime::Synchronized {
                    server_now_unix_seconds: server_now,
                },
                &mut boundary_tracker,
            );
            assert_eq!(result.is_ok(), accepted, "delta={delta}");
            if !accepted {
                assert_eq!(result, Err(RecordError::MessageOutsideTimeWindow));
            }
        }
        Ok(())
    }

    #[test]
    fn replay_window_rejects_ids_older_than_its_oldest_entry() -> Result<(), RecordError> {
        let server_now = 1_700_000_000_i64;
        let high = (server_now as u64) << 32;
        let first_low = 10_001_u64;
        let mut tracker = ReplayTracker::new()?;
        for index in 0..1_001_u64 {
            let msg_id = (high | (first_low + index * 2)) as i64;
            let record = server_record(msg_id);
            validate_received_record(
                &record,
                42,
                RecordTime::Synchronized {
                    server_now_unix_seconds: server_now,
                },
                &mut tracker,
            )?;
        }
        let old = server_record((high | first_low) as i64);
        assert_eq!(
            validate_received_record(
                &old,
                42,
                RecordTime::Synchronized {
                    server_now_unix_seconds: server_now,
                },
                &mut tracker,
            ),
            Err(RecordError::ReplayTooOld)
        );
        Ok(())
    }

    #[test]
    fn nanosecond_receive_clock_preserves_the_fractional_window() -> Result<(), RecordError> {
        let server_now = 1_700_000_000_500_000_000;
        // This ID is inside the window produced by truncating server_now to
        // whole seconds, but 250 ms before the actual nanosecond boundary.
        let created = 1_699_999_700_250_000_000;
        let msg_id = crate::message_id::ServerMessageIdAllocator::new().next(
            created,
            0,
            crate::message_id::MessageType::FromServer,
        )?;
        let record = server_record(msg_id);
        let mut tracker = ReplayTracker::new()?;
        assert_eq!(
            validate_received_record_at_nanos(&record, 42, server_now, &mut tracker),
            Err(RecordError::MessageOutsideTimeWindow)
        );
        assert!(tracker.is_empty());
        Ok(())
    }

    #[test]
    fn invalid_keys_and_oversized_envelopes_fail_closed() -> Result<(), RecordError> {
        assert_eq!(
            AuthKey::new([0; AUTH_KEY_BYTES], [1; AUTH_KEY_ID_BYTES]).err(),
            Some(RecordError::InvalidAuthKey)
        );
        assert_eq!(
            AuthKey::new([1; AUTH_KEY_BYTES], [0; AUTH_KEY_ID_BYTES]).err(),
            Some(RecordError::InvalidAuthKey)
        );
        let key = test_key()?;
        let oversized = vec![0; MAX_RECORD_ENVELOPE_BYTES + 1];
        assert_eq!(
            decrypt_record(&key, RecordDirection::ServerToClient, &oversized, 42),
            Err(RecordError::InvalidEnvelopeLength)
        );
        Ok(())
    }
}
