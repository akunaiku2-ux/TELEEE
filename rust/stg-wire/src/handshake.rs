#![forbid(unsafe_code)]

//! Bounded Sans-I/O codecs and state transitions for the MTProto DH
//! authorization-key handshake.
//!
//! This module owns no socket and selects no randomness. Callers supply nonce
//! bytes, a CSPRNG through `record::RandomSource`, and (for the explicit
//! validated-parameter entry point) a `ValidatedDhParams` capability. The
//! codecs cover `req_DH_params`, `server_DH_params`, both inner-data objects,
//! `set_client_DH_params`, and `dh_gen_ok/retry/fail`. AES-256-IGE and the
//! `SHA1(data) || data || 0..15 random bytes` framing are shared with the
//! record layer through internal wrappers; no record authentication is
//! implied for handshake plaintext.
//!
//! The state machine is deliberately fail-closed: nonce correlation, the
//! server fail hash, each `dh_gen` nonce hash, TL exact consumption, ciphertext
//! alignment, and retry limits are checked before a transition. A verified
//! `dh_gen_retry` starts a fresh caller-supplied exponent on the next explicit
//! `prepare_client_params` call. A verified `dh_gen_ok` is the only path that
//! returns an authorization key. This is not a live handshake, PFS/SRP
//! implementation, durable session store, or side-channel audit.

extern crate alloc;

use alloc::{boxed::Box, vec::Vec};
use core::fmt;

use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

use stg_tl::{Reader, TlError, Writer};

use crate::auth_key::{
    AUTH_KEY_AUX_HASH_BYTES, AUTH_KEY_ID_BYTES, NEW_NONCE_BYTES, NEW_NONCE_HASH_BYTES,
    SERVER_NONCE_BYTES, derive_temporary_aes_keys, initial_server_salt, new_nonce_hash,
    verify_new_nonce_hash,
};
use crate::dh::{
    DH_MODULUS_BYTES, DhError, DhParams, DhSharedSecret, DhValidationCache, ValidatedDhParams,
};
use crate::mtproto::MAX_MESSAGE_BODY_BYTES;
use crate::record::{AuthKey, RandomSource, RandomSourceError, RecordError};
use crate::rsa_pad::sha1;

pub const NONCE_BYTES: usize = 16;
pub const REQ_DH_PARAMS_CONSTRUCTOR_ID: u32 = 0xd712_e4be;
pub const SET_CLIENT_DH_PARAMS_CONSTRUCTOR_ID: u32 = 0xf504_5f1f;
pub const SERVER_DH_PARAMS_FAIL_CONSTRUCTOR_ID: u32 = 0x79cb_045d;
pub const SERVER_DH_PARAMS_OK_CONSTRUCTOR_ID: u32 = 0xd0e8_075c;
pub const SERVER_DH_INNER_DATA_CONSTRUCTOR_ID: u32 = 0xb589_0dba;
pub const CLIENT_DH_INNER_DATA_CONSTRUCTOR_ID: u32 = 0x6643_b654;
pub const DH_GEN_OK_CONSTRUCTOR_ID: u32 = 0x3bcb_f734;
pub const DH_GEN_RETRY_CONSTRUCTOR_ID: u32 = 0x46dc_1fb9;
pub const DH_GEN_FAIL_CONSTRUCTOR_ID: u32 = 0xa69d_ae02;

/// Local anti-DoS bounds, not Telegram protocol constants.
pub const MAX_HANDSHAKE_INNER_BYTES: usize = 1_024;
pub const MAX_HANDSHAKE_ENCRYPTED_BYTES: usize = 1_024;
pub const MAX_DH_RETRIES: u8 = 3;
pub const MAX_EXPONENT_ATTEMPTS: usize = 16;

const AES_BLOCK_BYTES: usize = 16;
const SHA1_BYTES: usize = 20;
const MAX_TL_STRING_BYTES: usize = DH_MODULUS_BYTES;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HandshakeError {
    Tl(TlError),
    Dh(DhError),
    Record(RecordError),
    AuthKey(crate::auth_key::AuthKeyError),
    UnexpectedConstructor(u32),
    InvalidConstructor { expected: u32, actual: u32 },
    InvalidBody,
    BodyTooLarge,
    InvalidEncryptedLength,
    InvalidPadding,
    HashMismatch,
    NonceMismatch,
    ServerNonceMismatch,
    InvalidState,
    RetryLimitExceeded,
    ServerDhParamsFailed,
    DhGenFailed,
    RandomSourceFailed,
    AllocationFailed,
    InvalidSecretExponent,
    InvalidPublicValue,
}

impl fmt::Display for HandshakeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tl(error) => write!(formatter, "TL error: {error}"),
            Self::Dh(error) => write!(formatter, "DH error: {error}"),
            Self::Record(error) => write!(formatter, "record error: {error}"),
            Self::AuthKey(error) => write!(formatter, "auth-key error: {error}"),
            Self::UnexpectedConstructor(actual) => {
                write!(formatter, "unexpected handshake constructor {actual:#010x}")
            }
            Self::InvalidConstructor { expected, actual } => write!(
                formatter,
                "unexpected handshake constructor: expected {expected:#010x}, got {actual:#010x}"
            ),
            Self::InvalidBody => formatter.write_str("invalid or misaligned handshake body"),
            Self::BodyTooLarge => formatter.write_str("handshake body exceeds its local limit"),
            Self::InvalidEncryptedLength => {
                formatter.write_str("handshake ciphertext must be bounded whole AES blocks")
            }
            Self::InvalidPadding => formatter.write_str("invalid data_with_hash padding"),
            Self::HashMismatch => formatter.write_str("handshake SHA-1/nonce hash mismatch"),
            Self::NonceMismatch => formatter.write_str("handshake nonce mismatch"),
            Self::ServerNonceMismatch => formatter.write_str("handshake server nonce mismatch"),
            Self::InvalidState => {
                formatter.write_str("handshake operation is not valid in this state")
            }
            Self::RetryLimitExceeded => formatter.write_str("DH retry budget exhausted"),
            Self::ServerDhParamsFailed => formatter.write_str("server rejected DH parameters"),
            Self::DhGenFailed => formatter.write_str("server rejected the client DH key"),
            Self::RandomSourceFailed => formatter.write_str("injected random source failed"),
            Self::AllocationFailed => formatter.write_str("handshake allocation failed"),
            Self::InvalidSecretExponent => {
                formatter.write_str("client DH secret exponent must be greater than one")
            }
            Self::InvalidPublicValue => formatter.write_str("invalid DH public value"),
        }
    }
}

impl From<TlError> for HandshakeError {
    fn from(error: TlError) -> Self {
        Self::Tl(error)
    }
}

impl From<DhError> for HandshakeError {
    fn from(error: DhError) -> Self {
        Self::Dh(error)
    }
}

impl From<RecordError> for HandshakeError {
    fn from(error: RecordError) -> Self {
        Self::Record(error)
    }
}

impl From<crate::auth_key::AuthKeyError> for HandshakeError {
    fn from(error: crate::auth_key::AuthKeyError) -> Self {
        Self::AuthKey(error)
    }
}

impl From<RandomSourceError> for HandshakeError {
    fn from(_: RandomSourceError) -> Self {
        Self::RandomSourceFailed
    }
}

fn check_input(input: &[u8]) -> Result<(), HandshakeError> {
    if input.len() > MAX_MESSAGE_BODY_BYTES {
        return Err(HandshakeError::BodyTooLarge);
    }
    if input.len() < 4 || input.len() % 4 != 0 {
        return Err(HandshakeError::InvalidBody);
    }
    Ok(())
}

fn copy_vec(input: &[u8]) -> Result<Vec<u8>, HandshakeError> {
    let mut output = Vec::new();
    output
        .try_reserve_exact(input.len())
        .map_err(|_| HandshakeError::AllocationFailed)?;
    output.extend_from_slice(input);
    Ok(output)
}

fn ensure_nonces(
    actual_nonce: &[u8; NONCE_BYTES],
    expected_nonce: &[u8; NONCE_BYTES],
    actual_server_nonce: &[u8; SERVER_NONCE_BYTES],
    expected_server_nonce: &[u8; SERVER_NONCE_BYTES],
) -> Result<(), HandshakeError> {
    if actual_nonce != expected_nonce {
        return Err(HandshakeError::NonceMismatch);
    }
    if actual_server_nonce != expected_server_nonce {
        return Err(HandshakeError::ServerNonceMismatch);
    }
    Ok(())
}

fn check_encrypted_input(input: &[u8]) -> Result<(), HandshakeError> {
    if input.is_empty()
        || input.len() > MAX_HANDSHAKE_ENCRYPTED_BYTES
        || input.len() % AES_BLOCK_BYTES != 0
    {
        return Err(HandshakeError::InvalidEncryptedLength);
    }
    Ok(())
}

/// Encodes `req_DH_params#d712e4be`. `p`, `q`, and the RSA encrypted payload
/// are supplied by the caller; this function performs no factorization/RSA.
pub fn encode_req_dh_params(
    nonce: &[u8; NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    p: &[u8],
    q: &[u8],
    public_key_fingerprint: i64,
    encrypted_data: &[u8],
) -> Result<Vec<u8>, HandshakeError> {
    if p.is_empty()
        || q.is_empty()
        || p.len() > MAX_TL_STRING_BYTES
        || q.len() > MAX_TL_STRING_BYTES
        || encrypted_data.len() != DH_MODULUS_BYTES
    {
        return Err(HandshakeError::InvalidBody);
    }
    let mut writer = Writer::with_limit(MAX_MESSAGE_BODY_BYTES);
    writer.write_u32(REQ_DH_PARAMS_CONSTRUCTOR_ID)?;
    writer.write_int128(nonce)?;
    writer.write_int128(server_nonce)?;
    writer.write_bytes(p)?;
    writer.write_bytes(q)?;
    writer.write_i64(public_key_fingerprint)?;
    writer.write_bytes(encrypted_data)?;
    Ok(writer.into_inner())
}

/// Decodes one complete `Server_DH_Params` and correlates it with the caller's
/// nonce pair. A fail response is accepted only when its hash is the lower 128
/// bits of `SHA1(new_nonce)`; an OK response still requires subsequent AES
/// authentication through `decrypt_server_dh_inner_data`.
pub fn decode_server_dh_params<'a>(
    input: &'a [u8],
    nonce: &[u8; NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    new_nonce: &[u8; NEW_NONCE_BYTES],
) -> Result<ServerDhParams<'a>, HandshakeError> {
    check_input(input)?;
    let mut reader = Reader::with_limits(input, MAX_MESSAGE_BODY_BYTES, 64);
    let actual = reader.read_u32()?;
    match actual {
        SERVER_DH_PARAMS_FAIL_CONSTRUCTOR_ID => {
            let actual_nonce = reader.read_int128()?;
            let actual_server_nonce = reader.read_int128()?;
            let supplied_hash = reader.read_int128()?;
            ensure_nonces(&actual_nonce, nonce, &actual_server_nonce, server_nonce)?;
            let expected_hash = server_dh_fail_nonce_hash(new_nonce);
            if !bool::from(expected_hash.as_slice().ct_eq(supplied_hash.as_slice())) {
                return Err(HandshakeError::HashMismatch);
            }
            reader.finish()?;
            Ok(ServerDhParams::Fail)
        }
        SERVER_DH_PARAMS_OK_CONSTRUCTOR_ID => {
            let actual_nonce = reader.read_int128()?;
            let actual_server_nonce = reader.read_int128()?;
            let encrypted_answer = reader.read_bytes()?;
            ensure_nonces(&actual_nonce, nonce, &actual_server_nonce, server_nonce)?;
            check_encrypted_input(encrypted_answer)?;
            reader.finish()?;
            Ok(ServerDhParams::Ok { encrypted_answer })
        }
        other => Err(HandshakeError::UnexpectedConstructor(other)),
    }
}

/// The lower 128 bits of `SHA1(new_nonce)`, used by
/// `server_DH_params_fail` (not by the tagged `dh_gen_*` hashes).
pub fn server_dh_fail_nonce_hash(new_nonce: &[u8; NEW_NONCE_BYTES]) -> [u8; NEW_NONCE_HASH_BYTES] {
    let digest = sha1(new_nonce);
    let mut output = [0_u8; NEW_NONCE_HASH_BYTES];
    output.copy_from_slice(&digest[SHA1_BYTES - NEW_NONCE_HASH_BYTES..]);
    output
}

/// Encodes a correctly hashed `server_DH_params_fail` for a deterministic mock
/// server. Production callers normally receive this object from a server.
pub fn encode_server_dh_params_fail(
    nonce: &[u8; NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    new_nonce: &[u8; NEW_NONCE_BYTES],
) -> Result<Vec<u8>, HandshakeError> {
    let mut writer = Writer::with_limit(MAX_MESSAGE_BODY_BYTES);
    writer.write_u32(SERVER_DH_PARAMS_FAIL_CONSTRUCTOR_ID)?;
    writer.write_int128(nonce)?;
    writer.write_int128(server_nonce)?;
    writer.write_int128(&server_dh_fail_nonce_hash(new_nonce))?;
    Ok(writer.into_inner())
}

/// Encodes `server_DH_params_ok` around an already encrypted inner answer.
pub fn encode_server_dh_params_ok(
    nonce: &[u8; NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    encrypted_answer: &[u8],
) -> Result<Vec<u8>, HandshakeError> {
    check_encrypted_input(encrypted_answer)?;
    let mut writer = Writer::with_limit(MAX_MESSAGE_BODY_BYTES);
    writer.write_u32(SERVER_DH_PARAMS_OK_CONSTRUCTOR_ID)?;
    writer.write_int128(nonce)?;
    writer.write_int128(server_nonce)?;
    writer.write_bytes(encrypted_answer)?;
    Ok(writer.into_inner())
}

/// Decrypts and decodes `server_DH_inner_data`, including its SHA-1 prefix and
/// random padding. The returned object owns copies, so it does not borrow the
/// zeroized plaintext buffer.
pub fn decrypt_server_dh_inner_data(
    encrypted_answer: &[u8],
    new_nonce: &[u8; NEW_NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    nonce: &[u8; NONCE_BYTES],
) -> Result<ServerDhInnerData, HandshakeError> {
    let plaintext = decrypt_exchange_answer(encrypted_answer, new_nonce, server_nonce)?;
    let inner = decode_server_dh_inner_data(&plaintext)?;
    ensure_nonces(inner.nonce(), nonce, inner.server_nonce(), server_nonce)?;
    Ok(inner)
}

/// Encodes the server-side inner object for deterministic mock-server tests.
pub fn encode_server_dh_inner_data(
    nonce: &[u8; NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    g: i32,
    dh_prime: &[u8],
    g_a: &[u8],
    server_time: i32,
) -> Result<Vec<u8>, HandshakeError> {
    if dh_prime.len() != DH_MODULUS_BYTES || g_a.is_empty() || g_a.len() > MAX_TL_STRING_BYTES {
        return Err(HandshakeError::InvalidBody);
    }
    let mut writer = Writer::with_limit(MAX_MESSAGE_BODY_BYTES);
    writer.write_u32(SERVER_DH_INNER_DATA_CONSTRUCTOR_ID)?;
    writer.write_int128(nonce)?;
    writer.write_int128(server_nonce)?;
    writer.write_i32(g)?;
    writer.write_bytes(dh_prime)?;
    writer.write_bytes(g_a)?;
    writer.write_i32(server_time)?;
    Ok(writer.into_inner())
}

/// Decodes exactly one `server_DH_inner_data#b5890dba`. The modulus must be
/// exactly 256 bytes here; safe-prime and public-value validation remain a
/// separate explicit DH gate.
pub fn decode_server_dh_inner_data(input: &[u8]) -> Result<ServerDhInnerData, HandshakeError> {
    check_input(input)?;
    let mut reader = Reader::with_limits(input, MAX_MESSAGE_BODY_BYTES, 64);
    let actual = reader.read_u32()?;
    if actual != SERVER_DH_INNER_DATA_CONSTRUCTOR_ID {
        return Err(HandshakeError::InvalidConstructor {
            expected: SERVER_DH_INNER_DATA_CONSTRUCTOR_ID,
            actual,
        });
    }
    let nonce = reader.read_int128()?;
    let server_nonce = reader.read_int128()?;
    let g = reader.read_i32()?;
    let dh_prime = reader.read_bytes()?;
    if dh_prime.len() != DH_MODULUS_BYTES {
        return Err(HandshakeError::InvalidBody);
    }
    let g_a = reader.read_bytes()?;
    if g_a.is_empty() || g_a.len() > MAX_TL_STRING_BYTES {
        return Err(HandshakeError::InvalidBody);
    }
    let server_time = reader.read_i32()?;
    reader.finish()?;
    let mut fixed_prime = [0_u8; DH_MODULUS_BYTES];
    fixed_prime.copy_from_slice(dh_prime);
    let mut fixed_g_a = [0_u8; DH_MODULUS_BYTES];
    fixed_g_a[DH_MODULUS_BYTES - g_a.len()..].copy_from_slice(g_a);
    Ok(ServerDhInnerData {
        nonce,
        server_nonce,
        g,
        dh_prime: fixed_prime,
        g_a: fixed_g_a,
        g_a_len: g_a.len(),
        server_time,
    })
}

/// Encodes `client_DH_inner_data#6643b654` without adding encryption or a
/// request envelope. `g_b` may be minimal big-endian or fixed-width; both are
/// bounded to 256 bytes and zero is rejected.
pub fn encode_client_dh_inner_data(
    nonce: &[u8; NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    retry_id: i64,
    g_b: &[u8],
) -> Result<Vec<u8>, HandshakeError> {
    if g_b.is_empty() || g_b.len() > MAX_TL_STRING_BYTES || g_b.iter().all(|byte| *byte == 0) {
        return Err(HandshakeError::InvalidPublicValue);
    }
    let mut writer = Writer::with_limit(MAX_MESSAGE_BODY_BYTES);
    writer.write_u32(CLIENT_DH_INNER_DATA_CONSTRUCTOR_ID)?;
    writer.write_int128(nonce)?;
    writer.write_int128(server_nonce)?;
    writer.write_i64(retry_id)?;
    writer.write_bytes(g_b)?;
    Ok(writer.into_inner())
}

/// Decodes exactly one client inner object for a deterministic mock server.
pub fn decode_client_dh_inner_data(input: &[u8]) -> Result<ClientDhInnerData, HandshakeError> {
    check_input(input)?;
    let mut reader = Reader::with_limits(input, MAX_MESSAGE_BODY_BYTES, 64);
    let actual = reader.read_u32()?;
    if actual != CLIENT_DH_INNER_DATA_CONSTRUCTOR_ID {
        return Err(HandshakeError::InvalidConstructor {
            expected: CLIENT_DH_INNER_DATA_CONSTRUCTOR_ID,
            actual,
        });
    }
    let nonce = reader.read_int128()?;
    let server_nonce = reader.read_int128()?;
    let retry_id = reader.read_i64()?;
    let g_b = reader.read_bytes()?;
    if g_b.is_empty() || g_b.len() > MAX_TL_STRING_BYTES || g_b.iter().all(|byte| *byte == 0) {
        return Err(HandshakeError::InvalidPublicValue);
    }
    reader.finish()?;
    Ok(ClientDhInnerData {
        nonce,
        server_nonce,
        retry_id,
        g_b: copy_vec(g_b)?,
    })
}

/// Encrypts `client_DH_inner_data` with the temporary handshake KDF and wraps
/// it in `set_client_DH_params#f5045f1f`.
pub fn encode_client_dh_params<R: RandomSource + ?Sized>(
    nonce: &[u8; NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    retry_id: i64,
    g_b: &[u8],
    new_nonce: &[u8; NEW_NONCE_BYTES],
    random: &mut R,
) -> Result<Vec<u8>, HandshakeError> {
    let inner = encode_client_dh_inner_data(nonce, server_nonce, retry_id, g_b)?;
    let encrypted = encrypt_exchange_answer(&inner, new_nonce, server_nonce, random)?;
    encode_set_client_dh_params(nonce, server_nonce, &encrypted)
}

/// Decrypts and decodes a `set_client_DH_params` request for a deterministic
/// mock server. Nonce correlation is checked in both the outer and inner TL
/// objects before the inner object is returned.
pub fn decrypt_client_dh_params(
    input: &[u8],
    new_nonce: &[u8; NEW_NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    nonce: &[u8; NONCE_BYTES],
) -> Result<ClientDhInnerData, HandshakeError> {
    check_input(input)?;
    let mut reader = Reader::with_limits(input, MAX_MESSAGE_BODY_BYTES, 64);
    let actual = reader.read_u32()?;
    if actual != SET_CLIENT_DH_PARAMS_CONSTRUCTOR_ID {
        return Err(HandshakeError::InvalidConstructor {
            expected: SET_CLIENT_DH_PARAMS_CONSTRUCTOR_ID,
            actual,
        });
    }
    let actual_nonce = reader.read_int128()?;
    let actual_server_nonce = reader.read_int128()?;
    let encrypted_data = reader.read_bytes()?;
    ensure_nonces(&actual_nonce, nonce, &actual_server_nonce, server_nonce)?;
    check_encrypted_input(encrypted_data)?;
    reader.finish()?;
    let plaintext = decrypt_exchange_answer(encrypted_data, new_nonce, server_nonce)?;
    let inner = decode_client_dh_inner_data(&plaintext)?;
    ensure_nonces(inner.nonce(), nonce, inner.server_nonce(), server_nonce)?;
    Ok(inner)
}

/// Encodes the outer `set_client_DH_params` request around encrypted inner
/// data. This is separate from `encode_client_dh_params` for mock-server and
/// replay tests that need to alter one layer independently.
pub fn encode_set_client_dh_params(
    nonce: &[u8; NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    encrypted_data: &[u8],
) -> Result<Vec<u8>, HandshakeError> {
    check_encrypted_input(encrypted_data)?;
    let mut writer = Writer::with_limit(MAX_MESSAGE_BODY_BYTES);
    writer.write_u32(SET_CLIENT_DH_PARAMS_CONSTRUCTOR_ID)?;
    writer.write_int128(nonce)?;
    writer.write_int128(server_nonce)?;
    writer.write_bytes(encrypted_data)?;
    Ok(writer.into_inner())
}

/// Encrypts one inner handshake object as `SHA1(data) || data || random
/// padding`, padded to a whole number of AES blocks, then applies AES-256-IGE
/// with the temporary key/IV derived from the fixed-width nonces.
pub fn encrypt_exchange_answer<R: RandomSource + ?Sized>(
    data: &[u8],
    new_nonce: &[u8; NEW_NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    random: &mut R,
) -> Result<Vec<u8>, HandshakeError> {
    if data.len() > MAX_HANDSHAKE_INNER_BYTES {
        return Err(HandshakeError::BodyTooLarge);
    }
    let unpadded = data
        .len()
        .checked_add(SHA1_BYTES)
        .ok_or(HandshakeError::BodyTooLarge)?;
    let padded = unpadded
        .checked_add(AES_BLOCK_BYTES - 1)
        .map(|length| length & !(AES_BLOCK_BYTES - 1))
        .ok_or(HandshakeError::BodyTooLarge)?;
    if padded > MAX_HANDSHAKE_ENCRYPTED_BYTES {
        return Err(HandshakeError::BodyTooLarge);
    }
    let mut plaintext = Zeroizing::new(Vec::new());
    plaintext
        .try_reserve_exact(padded)
        .map_err(|_| HandshakeError::AllocationFailed)?;
    plaintext.resize(padded, 0);
    plaintext[..SHA1_BYTES].copy_from_slice(&sha1(data));
    plaintext[SHA1_BYTES..SHA1_BYTES + data.len()].copy_from_slice(data);
    let padding_start = SHA1_BYTES + data.len();
    if padding_start < padded {
        random.fill_bytes(&mut plaintext[padding_start..])?;
    }
    let keys = derive_temporary_aes_keys(new_nonce, server_nonce);
    let mut encrypted = Vec::new();
    encrypted
        .try_reserve_exact(padded)
        .map_err(|_| HandshakeError::AllocationFailed)?;
    encrypted.resize(padded, 0);
    crate::record::ige_encrypt_exchange(keys.key(), keys.iv(), &plaintext[..], &mut encrypted)?;
    Ok(encrypted)
}

/// Decrypts one handshake ciphertext and authenticates its SHA-1 prefix before
/// returning the inner bytes. Padding is restricted to 0..15 bytes, matching
/// the protocol's `data_with_hash` construction.
pub fn decrypt_exchange_answer(
    encrypted: &[u8],
    new_nonce: &[u8; NEW_NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
) -> Result<Vec<u8>, HandshakeError> {
    check_encrypted_input(encrypted)?;
    let keys = derive_temporary_aes_keys(new_nonce, server_nonce);
    let mut plaintext = Zeroizing::new(Vec::new());
    plaintext
        .try_reserve_exact(encrypted.len())
        .map_err(|_| HandshakeError::AllocationFailed)?;
    plaintext.resize(encrypted.len(), 0);
    crate::record::ige_decrypt_exchange(keys.key(), keys.iv(), encrypted, &mut plaintext)?;
    guess_data_with_hash(&plaintext)
}

fn guess_data_with_hash(input: &[u8]) -> Result<Vec<u8>, HandshakeError> {
    if input.len() < SHA1_BYTES || input.len() % AES_BLOCK_BYTES != 0 {
        return Err(HandshakeError::InvalidPadding);
    }
    let mut found = None;
    for padding in 0..AES_BLOCK_BYTES {
        // The hash prefix is already excluded by the slice start. Only the
        // trailing random padding is removed from the candidate end.
        let Some(end) = input.len().checked_sub(padding) else {
            continue;
        };
        if end < SHA1_BYTES {
            continue;
        }
        let digest = sha1(&input[SHA1_BYTES..end]);
        if bool::from(digest.as_slice().ct_eq(&input[..SHA1_BYTES])) {
            if found.is_some() {
                return Err(HandshakeError::InvalidPadding);
            }
            found = Some(padding);
        }
    }
    let padding = found.ok_or(HandshakeError::HashMismatch)?;
    let end = input
        .len()
        .checked_sub(padding)
        .ok_or(HandshakeError::InvalidPadding)?;
    if end < SHA1_BYTES {
        return Err(HandshakeError::InvalidPadding);
    }
    copy_vec(&input[SHA1_BYTES..end])
}

/// A decoded server response. OK still requires authenticated inner-data
/// decoding; Fail has already passed its new-nonce hash check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServerDhParams<'a> {
    Ok { encrypted_answer: &'a [u8] },
    Fail,
}

/// A verified `dh_gen` response variant. The hash has already been checked
/// against the current attempt's `auth_key_aux_hash`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DhGenAnswer {
    Ok,
    Retry,
    Fail,
}

/// Decodes and verifies one `dh_gen_ok`, `dh_gen_retry`, or `dh_gen_fail` using
/// the current attempt's auxiliary hash and the corresponding tag 1/2/3.
pub fn decode_dh_gen_answer(
    input: &[u8],
    nonce: &[u8; NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    new_nonce: &[u8; NEW_NONCE_BYTES],
    aux_hash: &[u8; AUTH_KEY_AUX_HASH_BYTES],
) -> Result<DhGenAnswer, HandshakeError> {
    check_input(input)?;
    let mut reader = Reader::with_limits(input, MAX_MESSAGE_BODY_BYTES, 64);
    let actual = reader.read_u32()?;
    let (tag, answer) = match actual {
        DH_GEN_OK_CONSTRUCTOR_ID => (1, DhGenAnswer::Ok),
        DH_GEN_RETRY_CONSTRUCTOR_ID => (2, DhGenAnswer::Retry),
        DH_GEN_FAIL_CONSTRUCTOR_ID => (3, DhGenAnswer::Fail),
        other => return Err(HandshakeError::UnexpectedConstructor(other)),
    };
    let actual_nonce = reader.read_int128()?;
    let actual_server_nonce = reader.read_int128()?;
    let supplied_hash = reader.read_int128()?;
    ensure_nonces(&actual_nonce, nonce, &actual_server_nonce, server_nonce)?;
    if !verify_new_nonce_hash(new_nonce, tag, aux_hash, &supplied_hash)? {
        return Err(HandshakeError::HashMismatch);
    }
    reader.finish()?;
    Ok(answer)
}

fn encode_dh_gen(
    constructor: u32,
    nonce: &[u8; NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    hash: &[u8; NEW_NONCE_HASH_BYTES],
) -> Result<Vec<u8>, HandshakeError> {
    let mut writer = Writer::with_limit(MAX_MESSAGE_BODY_BYTES);
    writer.write_u32(constructor)?;
    writer.write_int128(nonce)?;
    writer.write_int128(server_nonce)?;
    writer.write_int128(hash)?;
    Ok(writer.into_inner())
}

/// Encodes a correctly hashed `dh_gen_ok` for a deterministic mock server.
pub fn encode_dh_gen_ok(
    nonce: &[u8; NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    new_nonce: &[u8; NEW_NONCE_BYTES],
    aux_hash: &[u8; AUTH_KEY_AUX_HASH_BYTES],
) -> Result<Vec<u8>, HandshakeError> {
    encode_dh_gen(
        DH_GEN_OK_CONSTRUCTOR_ID,
        nonce,
        server_nonce,
        &new_nonce_hash(new_nonce, 1, aux_hash)?,
    )
}

/// Encodes a correctly hashed `dh_gen_retry` for a deterministic mock server.
pub fn encode_dh_gen_retry(
    nonce: &[u8; NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    new_nonce: &[u8; NEW_NONCE_BYTES],
    aux_hash: &[u8; AUTH_KEY_AUX_HASH_BYTES],
) -> Result<Vec<u8>, HandshakeError> {
    encode_dh_gen(
        DH_GEN_RETRY_CONSTRUCTOR_ID,
        nonce,
        server_nonce,
        &new_nonce_hash(new_nonce, 2, aux_hash)?,
    )
}

/// Encodes a correctly hashed `dh_gen_fail` for a deterministic mock server.
pub fn encode_dh_gen_fail(
    nonce: &[u8; NONCE_BYTES],
    server_nonce: &[u8; SERVER_NONCE_BYTES],
    new_nonce: &[u8; NEW_NONCE_BYTES],
    aux_hash: &[u8; AUTH_KEY_AUX_HASH_BYTES],
) -> Result<Vec<u8>, HandshakeError> {
    encode_dh_gen(
        DH_GEN_FAIL_CONSTRUCTOR_ID,
        nonce,
        server_nonce,
        &new_nonce_hash(new_nonce, 3, aux_hash)?,
    )
}

/// Owned server DH inner data. Public key material is retained in fixed
/// arrays; nonce values are redacted from debug output.
pub struct ServerDhInnerData {
    nonce: [u8; NONCE_BYTES],
    server_nonce: [u8; SERVER_NONCE_BYTES],
    g: i32,
    dh_prime: [u8; DH_MODULUS_BYTES],
    g_a: [u8; DH_MODULUS_BYTES],
    g_a_len: usize,
    server_time: i32,
}

impl ServerDhInnerData {
    pub const fn nonce(&self) -> &[u8; NONCE_BYTES] {
        &self.nonce
    }

    pub const fn server_nonce(&self) -> &[u8; SERVER_NONCE_BYTES] {
        &self.server_nonce
    }

    pub const fn g(&self) -> i32 {
        self.g
    }

    pub const fn dh_prime(&self) -> &[u8; DH_MODULUS_BYTES] {
        &self.dh_prime
    }

    pub fn g_a(&self) -> &[u8] {
        &self.g_a[DH_MODULUS_BYTES - self.g_a_len..]
    }

    pub const fn server_time(&self) -> i32 {
        self.server_time
    }

    /// Constructs the unvalidated DH parameter object. Callers must still run
    /// safe-prime validation before deriving a shared secret.
    pub fn params(&self) -> Result<DhParams, HandshakeError> {
        let g = u32::try_from(self.g).map_err(|_| DhError::InvalidGenerator)?;
        Ok(DhParams::new(&self.dh_prime, g)?)
    }
}

impl fmt::Debug for ServerDhInnerData {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ServerDhInnerData")
            .field("nonce", &"<redacted>")
            .field("server_nonce", &"<redacted>")
            .field("g", &self.g)
            .field("dh_prime_bytes", &self.dh_prime.len())
            .field("g_a_bytes", &self.g_a_len)
            .field("server_time", &self.server_time)
            .finish()
    }
}

/// Owned client DH inner data returned to a deterministic mock server.
pub struct ClientDhInnerData {
    nonce: [u8; NONCE_BYTES],
    server_nonce: [u8; SERVER_NONCE_BYTES],
    retry_id: i64,
    g_b: Vec<u8>,
}

impl ClientDhInnerData {
    pub const fn nonce(&self) -> &[u8; NONCE_BYTES] {
        &self.nonce
    }

    pub const fn server_nonce(&self) -> &[u8; SERVER_NONCE_BYTES] {
        &self.server_nonce
    }

    pub const fn retry_id(&self) -> i64 {
        self.retry_id
    }

    pub fn g_b(&self) -> &[u8] {
        &self.g_b
    }
}

impl fmt::Debug for ClientDhInnerData {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClientDhInnerData")
            .field("nonce", &"<redacted>")
            .field("server_nonce", &"<redacted>")
            .field("retry_id", &self.retry_id)
            .field("g_b_bytes", &self.g_b.len())
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HandshakeState {
    AwaitingServerParams,
    ReadyForClientParams,
    AwaitingDhGen,
    Complete,
    Failed,
}

struct DhAttempt {
    exponent: [u8; DH_MODULUS_BYTES],
    shared: DhSharedSecret,
}

impl Drop for DhAttempt {
    fn drop(&mut self) {
        self.exponent.zeroize();
    }
}

impl fmt::Debug for DhAttempt {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("DhAttempt(REDACTED)")
    }
}

/// The only successful state-machine result. The record key is owned and
/// zeroizes on drop; temporary handshake material is discarded on this path.
pub struct CompletedHandshake {
    auth_key: AuthKey,
    server_salt: [u8; AUTH_KEY_ID_BYTES],
    server_time: i32,
}

impl CompletedHandshake {
    pub const fn auth_key(&self) -> &AuthKey {
        &self.auth_key
    }

    pub fn into_auth_key(self) -> AuthKey {
        self.auth_key
    }

    pub const fn server_salt(&self) -> &[u8; AUTH_KEY_ID_BYTES] {
        &self.server_salt
    }

    pub const fn server_time(&self) -> i32 {
        self.server_time
    }
}

impl fmt::Debug for CompletedHandshake {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CompletedHandshake")
            .field("auth_key", &"<redacted>")
            .field("server_salt", &"<redacted>")
            .field("server_time", &self.server_time)
            .finish()
    }
}

#[derive(Debug)]
pub enum DhHandshakeOutcome {
    Completed(Box<CompletedHandshake>),
    Retry { retry_id: i64 },
}

/// Owned Sans-I/O handshake state. Nonces and current/previous secret exponents
/// are zeroized on drop or replacement; no operation opens a socket or generates
/// randomness implicitly.
pub struct DhHandshake {
    nonce: [u8; NONCE_BYTES],
    server_nonce: [u8; SERVER_NONCE_BYTES],
    new_nonce: [u8; NEW_NONCE_BYTES],
    params: Option<ValidatedDhParams>,
    g_a: [u8; DH_MODULUS_BYTES],
    g_a_len: usize,
    attempt: Option<DhAttempt>,
    retry_id: i64,
    retries: u8,
    server_time: i32,
    state: HandshakeState,
    max_retries: u8,
}

impl DhHandshake {
    pub fn new(
        nonce: &[u8; NONCE_BYTES],
        server_nonce: &[u8; SERVER_NONCE_BYTES],
        new_nonce: &[u8; NEW_NONCE_BYTES],
    ) -> Self {
        Self::build(nonce, server_nonce, new_nonce, MAX_DH_RETRIES)
    }

    /// Uses a caller-configured local retry bound no greater than
    /// `MAX_DH_RETRIES`. The bound is not represented as a Telegram constant.
    pub fn with_max_retries(
        nonce: &[u8; NONCE_BYTES],
        server_nonce: &[u8; SERVER_NONCE_BYTES],
        new_nonce: &[u8; NEW_NONCE_BYTES],
        max_retries: u8,
    ) -> Result<Self, HandshakeError> {
        if max_retries > MAX_DH_RETRIES {
            return Err(HandshakeError::RetryLimitExceeded);
        }
        Ok(Self::build(nonce, server_nonce, new_nonce, max_retries))
    }

    fn build(
        nonce: &[u8; NONCE_BYTES],
        server_nonce: &[u8; SERVER_NONCE_BYTES],
        new_nonce: &[u8; NEW_NONCE_BYTES],
        max_retries: u8,
    ) -> Self {
        Self {
            nonce: *nonce,
            server_nonce: *server_nonce,
            new_nonce: *new_nonce,
            params: None,
            g_a: [0_u8; DH_MODULUS_BYTES],
            g_a_len: 0,
            attempt: None,
            retry_id: 0,
            retries: 0,
            server_time: 0,
            state: HandshakeState::AwaitingServerParams,
            max_retries,
        }
    }

    pub const fn state(&self) -> HandshakeState {
        self.state
    }

    pub const fn retry_id(&self) -> i64 {
        self.retry_id
    }

    pub const fn retries(&self) -> u8 {
        self.retries
    }

    pub const fn server_time(&self) -> i32 {
        self.server_time
    }

    /// Accepts a server response, decrypts/authenticates its inner data, and
    /// performs the explicit safe-prime/public-value validation through the
    /// supplied RNG and cache. No exponent or socket operation is hidden here.
    pub fn accept_server_dh_params<R: RandomSource + ?Sized>(
        &mut self,
        input: &[u8],
        random: &mut R,
        cache: &mut DhValidationCache,
    ) -> Result<(), HandshakeError> {
        if self.state != HandshakeState::AwaitingServerParams {
            return Err(HandshakeError::InvalidState);
        }
        let result = (|| match decode_server_dh_params(
            input,
            &self.nonce,
            &self.server_nonce,
            &self.new_nonce,
        )? {
            ServerDhParams::Fail => Err(HandshakeError::ServerDhParamsFailed),
            ServerDhParams::Ok { encrypted_answer } => {
                let inner = decrypt_server_dh_inner_data(
                    encrypted_answer,
                    &self.new_nonce,
                    &self.server_nonce,
                    &self.nonce,
                )?;
                let params = inner.params()?;
                let validated = cache.validate(&params, random)?;
                self.install_validated(inner, validated)
            }
        })();
        if result.is_err() {
            self.fail();
        }
        result
    }

    /// Accepts a response using an already validated DH capability. This is
    /// the explicit composition point for callers that validate/cache prime
    /// parameters separately; it does not bypass public-value validation.
    pub fn accept_validated_server_params(
        &mut self,
        input: &[u8],
        validated: ValidatedDhParams,
    ) -> Result<(), HandshakeError> {
        if self.state != HandshakeState::AwaitingServerParams {
            return Err(HandshakeError::InvalidState);
        }
        let result = (|| match decode_server_dh_params(
            input,
            &self.nonce,
            &self.server_nonce,
            &self.new_nonce,
        )? {
            ServerDhParams::Fail => Err(HandshakeError::ServerDhParamsFailed),
            ServerDhParams::Ok { encrypted_answer } => {
                let inner = decrypt_server_dh_inner_data(
                    encrypted_answer,
                    &self.new_nonce,
                    &self.server_nonce,
                    &self.nonce,
                )?;
                self.install_validated(inner, validated)
            }
        })();
        if result.is_err() {
            self.fail();
        }
        result
    }

    fn install_validated(
        &mut self,
        inner: ServerDhInnerData,
        validated: ValidatedDhParams,
    ) -> Result<(), HandshakeError> {
        let g = u32::try_from(inner.g).map_err(|_| DhError::InvalidGenerator)?;
        if validated.p() != inner.dh_prime() || validated.g() != g {
            return Err(HandshakeError::InvalidPublicValue);
        }
        validated.validate_public_value(inner.g_a())?;
        self.g_a = inner.g_a;
        self.g_a_len = inner.g_a_len;
        self.server_time = inner.server_time;
        self.retry_id = 0;
        self.retries = 0;
        self.params = Some(validated);
        self.state = HandshakeState::ReadyForClientParams;
        Ok(())
    }

    /// Generates a fresh caller-supplied exponent through `RandomSource`,
    /// derives `g_b` and the candidate auth key, and returns one complete
    /// `set_client_DH_params` request. Retry uses the previous aux hash as the
    /// little-endian `retry_id`; a new exponent is required every time.
    pub fn prepare_client_params<R: RandomSource + ?Sized>(
        &mut self,
        random: &mut R,
    ) -> Result<Vec<u8>, HandshakeError> {
        if self.state != HandshakeState::ReadyForClientParams {
            return Err(HandshakeError::InvalidState);
        }
        let result = self.prepare_client_params_inner(random);
        if result.is_err() {
            self.fail();
        }
        result
    }

    fn prepare_client_params_inner<R: RandomSource + ?Sized>(
        &mut self,
        random: &mut R,
    ) -> Result<Vec<u8>, HandshakeError> {
        let params = self.params.as_ref().ok_or(HandshakeError::InvalidState)?;
        let exponent = {
            let previous = self.attempt.as_ref().map(|attempt| &attempt.exponent);
            sample_secret_exponent(random, previous)?
        };
        let g_b = params.derive_generator_public(&exponent)?;
        let mut g_a = [0_u8; DH_MODULUS_BYTES];
        g_a.copy_from_slice(&self.g_a);
        let shared =
            params.derive_shared_secret(&g_a[DH_MODULUS_BYTES - self.g_a_len..], &exponent)?;
        let g_b_wire = minimal_big_endian(&g_b);
        let request = encode_client_dh_params(
            &self.nonce,
            &self.server_nonce,
            self.retry_id,
            g_b_wire,
            &self.new_nonce,
            random,
        )?;
        self.attempt = Some(DhAttempt { exponent, shared });
        self.state = HandshakeState::AwaitingDhGen;
        Ok(request)
    }

    /// Verifies the current attempt's `dh_gen` response. Only `dh_gen_ok`
    /// returns `CompletedHandshake`; retry arms a fresh attempt and fail is a
    /// terminal error. Any error moves the state machine to `Failed`.
    pub fn receive_dh_gen(&mut self, input: &[u8]) -> Result<DhHandshakeOutcome, HandshakeError> {
        if self.state != HandshakeState::AwaitingDhGen {
            return Err(HandshakeError::InvalidState);
        }
        let result = self.receive_dh_gen_inner(input);
        if result.is_err() {
            self.fail();
        }
        result
    }

    fn receive_dh_gen_inner(&mut self, input: &[u8]) -> Result<DhHandshakeOutcome, HandshakeError> {
        let aux_hash = self
            .attempt
            .as_ref()
            .ok_or(HandshakeError::InvalidState)?
            .shared
            .auth_key_aux_hash();
        match decode_dh_gen_answer(
            input,
            &self.nonce,
            &self.server_nonce,
            &self.new_nonce,
            &aux_hash,
        )? {
            DhGenAnswer::Ok => {
                let attempt = self.attempt.take().ok_or(HandshakeError::InvalidState)?;
                let auth_key = attempt.shared.to_record_auth_key()?;
                let server_salt = initial_server_salt(&self.new_nonce, &self.server_nonce);
                self.state = HandshakeState::Complete;
                self.params = None;
                Ok(DhHandshakeOutcome::Completed(Box::new(
                    CompletedHandshake {
                        auth_key,
                        server_salt,
                        server_time: self.server_time,
                    },
                )))
            }
            DhGenAnswer::Retry => {
                if self.retries >= self.max_retries {
                    return Err(HandshakeError::RetryLimitExceeded);
                }
                let retry_id = i64::from_le_bytes(aux_hash);
                self.retry_id = retry_id;
                self.retries = self
                    .retries
                    .checked_add(1)
                    .ok_or(HandshakeError::RetryLimitExceeded)?;
                // Retain the previous exponent until the next explicit prepare
                // call so a repeated candidate can be rejected and zeroized.
                self.state = HandshakeState::ReadyForClientParams;
                Ok(DhHandshakeOutcome::Retry { retry_id })
            }
            DhGenAnswer::Fail => Err(HandshakeError::DhGenFailed),
        }
    }

    fn fail(&mut self) {
        self.state = HandshakeState::Failed;
        self.attempt = None;
        self.params = None;
        self.g_a.zeroize();
        self.g_a_len = 0;
    }
}

impl Drop for DhHandshake {
    fn drop(&mut self) {
        self.nonce.zeroize();
        self.server_nonce.zeroize();
        self.new_nonce.zeroize();
        self.g_a.zeroize();
    }
}

impl fmt::Debug for DhHandshake {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DhHandshake")
            .field("nonce", &"<redacted>")
            .field("server_nonce", &"<redacted>")
            .field("new_nonce", &"<redacted>")
            .field("state", &self.state)
            .field("retry_id", &self.retry_id)
            .field("retries", &self.retries)
            .field("server_time", &self.server_time)
            .finish()
    }
}

fn sample_secret_exponent<R: RandomSource + ?Sized>(
    random: &mut R,
    previous: Option<&[u8; DH_MODULUS_BYTES]>,
) -> Result<[u8; DH_MODULUS_BYTES], HandshakeError> {
    for _ in 0..MAX_EXPONENT_ATTEMPTS {
        let mut candidate = [0_u8; DH_MODULUS_BYTES];
        if let Err(error) = random.fill_bytes(&mut candidate) {
            candidate.zeroize();
            return Err(error.into());
        }
        let greater_than_one = candidate[DH_MODULUS_BYTES - 1] > 1
            || candidate[..DH_MODULUS_BYTES - 1]
                .iter()
                .any(|byte| *byte != 0);
        let repeated =
            previous.is_some_and(|previous| bool::from(candidate[..].ct_eq(&previous[..])));
        if greater_than_one && !repeated {
            return Ok(candidate);
        }
        candidate.zeroize();
    }
    Err(HandshakeError::InvalidSecretExponent)
}

fn minimal_big_endian(value: &[u8; DH_MODULUS_BYTES]) -> &[u8] {
    let first = value
        .iter()
        .position(|byte| *byte != 0)
        .unwrap_or(DH_MODULUS_BYTES - 1);
    &value[first..]
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::collections::VecDeque;
    use alloc::{format, vec, vec::Vec};

    const NONCE: [u8; NONCE_BYTES] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    const SERVER_NONCE: [u8; SERVER_NONCE_BYTES] = [
        16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    ];
    const NEW_NONCE: [u8; NEW_NONCE_BYTES] = [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    ];
    const SHARED: &[u8; 12 * DH_MODULUS_BYTES] =
        include_bytes!("../tests/fixtures/dh-shared-official.bin");

    struct SequenceRandom {
        next: u64,
    }

    impl RandomSource for SequenceRandom {
        fn fill_bytes(&mut self, output: &mut [u8]) -> Result<(), RandomSourceError> {
            output.fill(0);
            for (index, byte) in output.iter_mut().rev().take(8).enumerate() {
                *byte = (self.next >> (index * 8)) as u8;
            }
            self.next = self.next.wrapping_add(1);
            Ok(())
        }
    }

    struct FillRandom(u8);

    impl RandomSource for FillRandom {
        fn fill_bytes(&mut self, output: &mut [u8]) -> Result<(), RandomSourceError> {
            output.fill(self.0);
            Ok(())
        }
    }

    struct FailingRandom;

    impl RandomSource for FailingRandom {
        fn fill_bytes(&mut self, _output: &mut [u8]) -> Result<(), RandomSourceError> {
            Err(RandomSourceError)
        }
    }

    struct ScriptedRandom {
        chunks: VecDeque<Vec<u8>>,
    }

    impl ScriptedRandom {
        fn new(chunks: Vec<Vec<u8>>) -> Self {
            Self {
                chunks: chunks.into(),
            }
        }
    }

    impl RandomSource for ScriptedRandom {
        fn fill_bytes(&mut self, output: &mut [u8]) -> Result<(), RandomSourceError> {
            let chunk = self.chunks.pop_front().ok_or(RandomSourceError)?;
            if chunk.len() != output.len() {
                return Err(RandomSourceError);
            }
            output.copy_from_slice(&chunk);
            Ok(())
        }
    }

    fn fixture_value(index: usize) -> [u8; DH_MODULUS_BYTES] {
        SHARED[index * DH_MODULUS_BYTES..(index + 1) * DH_MODULUS_BYTES]
            .try_into()
            .unwrap()
    }

    fn minimal(value: &[u8]) -> &[u8] {
        let first = value
            .iter()
            .position(|byte| *byte != 0)
            .unwrap_or(value.len() - 1);
        &value[first..]
    }

    struct Fixture {
        params: DhParams,
        cache: DhValidationCache,
        g_a: [u8; DH_MODULUS_BYTES],
        first_exponent: [u8; DH_MODULUS_BYTES],
        second_exponent: [u8; DH_MODULUS_BYTES],
        first_g_b: [u8; DH_MODULUS_BYTES],
        second_g_b: [u8; DH_MODULUS_BYTES],
        first_aux: [u8; AUTH_KEY_AUX_HASH_BYTES],
        second_aux: [u8; AUTH_KEY_AUX_HASH_BYTES],
        second_id: [u8; AUTH_KEY_ID_BYTES],
    }

    impl Fixture {
        fn new() -> Self {
            let params = DhParams::new(&SHARED[..DH_MODULUS_BYTES], 3).unwrap();
            let mut cache = DhValidationCache::new();
            let validated = cache
                .validate(&params, &mut SequenceRandom { next: 1 })
                .unwrap();
            let a = fixture_value(5);
            let first_exponent = fixture_value(2);
            let second_exponent = fixture_value(8);
            let g_a = validated.derive_generator_public(&a).unwrap();
            let first_g_b = validated.derive_generator_public(&first_exponent).unwrap();
            let second_g_b = validated.derive_generator_public(&second_exponent).unwrap();
            let first_shared = validated.derive_shared_secret(&first_g_b, &a).unwrap();
            let second_shared = validated.derive_shared_secret(&second_g_b, &a).unwrap();
            let first_aux = first_shared.auth_key_aux_hash();
            let second_aux = second_shared.auth_key_aux_hash();
            let second_id = second_shared.auth_key_id();
            Self {
                params,
                cache,
                g_a,
                first_exponent,
                second_exponent,
                first_g_b,
                second_g_b,
                first_aux,
                second_aux,
                second_id,
            }
        }

        fn validated(&mut self) -> ValidatedDhParams {
            self.cache
                .validate(&self.params, &mut SequenceRandom { next: 99 })
                .unwrap()
        }
    }

    fn server_response(p: &[u8; DH_MODULUS_BYTES], g_a: &[u8; DH_MODULUS_BYTES]) -> Vec<u8> {
        let inner = encode_server_dh_inner_data(&NONCE, &SERVER_NONCE, 3, p, minimal(g_a), 123_456)
            .unwrap();
        let encrypted =
            encrypt_exchange_answer(&inner, &NEW_NONCE, &SERVER_NONCE, &mut FillRandom(0x11))
                .unwrap();
        encode_server_dh_params_ok(&NONCE, &SERVER_NONCE, &encrypted).unwrap()
    }

    fn client_inner(retry_id: i64, g_b: &[u8; DH_MODULUS_BYTES]) -> Vec<u8> {
        encode_client_dh_inner_data(&NONCE, &SERVER_NONCE, retry_id, minimal(g_b)).unwrap()
    }

    fn request_random(exponent: &[u8; DH_MODULUS_BYTES], inner_len: usize) -> ScriptedRandom {
        let unpadded = inner_len + SHA1_BYTES;
        let padded = (unpadded + AES_BLOCK_BYTES - 1) & !(AES_BLOCK_BYTES - 1);
        let padding = padded - unpadded;
        let mut chunks = vec![exponent.to_vec()];
        if padding != 0 {
            chunks.push(vec![0x5a; padding]);
        }
        ScriptedRandom::new(chunks)
    }

    fn accept(handshake: &mut DhHandshake, fixture: &mut Fixture, response: &[u8]) {
        let validated = fixture.validated();
        handshake
            .accept_validated_server_params(response, validated)
            .unwrap();
    }

    #[test]
    fn data_with_hash_recovers_all_padding_lengths() {
        for padding in 0..AES_BLOCK_BYTES {
            let data_len = 16 + (16 - ((SHA1_BYTES + padding) % 16)) % 16;
            let data: Vec<u8> = (0..data_len)
                .map(|index| (index * 29 + padding) as u8)
                .collect();
            let mut framed = Vec::new();
            framed.extend_from_slice(sha1(&data).as_slice());
            framed.extend_from_slice(&data);
            framed.resize(framed.len() + padding, 0xa5);
            assert_eq!(framed.len() % AES_BLOCK_BYTES, 0);
            assert_eq!(
                guess_data_with_hash(&framed).unwrap(),
                data,
                "padding {padding}"
            );
        }
    }

    #[test]
    fn official_exchange_vector_decrypts_and_reencrypts() -> Result<(), HandshakeError> {
        // gotd crypto/temp_keys_test.go, conversion of encrypted answer into
        // answer. Layout: new_nonce, server_nonce, temp key, temp IV,
        // ciphertext, authenticated answer.
        const VECTOR: &[u8; 1_268] = include_bytes!("../tests/fixtures/handshake-official.bin");
        let new_nonce: [u8; NEW_NONCE_BYTES] = VECTOR[..NEW_NONCE_BYTES].try_into().unwrap();
        let server_start = NEW_NONCE_BYTES;
        let server_end = server_start + SERVER_NONCE_BYTES;
        let server_nonce: [u8; SERVER_NONCE_BYTES] =
            VECTOR[server_start..server_end].try_into().unwrap();
        let key_start = server_end;
        let key_end = key_start + 32;
        let iv_start = key_end;
        let iv_end = iv_start + 32;
        let encrypted = &VECTOR[iv_end..iv_end + 592];
        let answer = &VECTOR[iv_end + 592..];
        let keys = derive_temporary_aes_keys(&new_nonce, &server_nonce);
        assert_eq!(keys.key().as_slice(), &VECTOR[key_start..key_end]);
        assert_eq!(keys.iv().as_slice(), &VECTOR[iv_start..iv_end]);

        let mut padded = Zeroizing::new(vec![0_u8; encrypted.len()]);
        crate::record::ige_decrypt_exchange(keys.key(), keys.iv(), encrypted, &mut padded[..])?;
        assert_eq!(&padded[..SHA1_BYTES], sha1(answer).as_slice());
        assert_eq!(&padded[SHA1_BYTES..SHA1_BYTES + answer.len()], answer);
        let padding = &padded[SHA1_BYTES + answer.len()..];
        assert_eq!(padding, &[0x99, 0xe2, 0xdd, 0xdd, 0x53, 0x66, 0x48, 0xd8]);

        let mut random = ScriptedRandom::new(vec![padding.to_vec()]);
        let reencrypted = encrypt_exchange_answer(answer, &new_nonce, &server_nonce, &mut random)?;
        assert_eq!(reencrypted.as_slice(), encrypted);
        assert_eq!(
            decrypt_exchange_answer(encrypted, &new_nonce, &server_nonce)?,
            answer
        );
        Ok(())
    }

    #[test]
    fn codecs_round_trip_and_reject_bad_authentication() -> Result<(), HandshakeError> {
        let mut p = [0x11_u8; DH_MODULUS_BYTES];
        p[0] = 0x80;
        p[DH_MODULUS_BYTES - 1] = 1;
        let g_a = [0, 0, 1, 2, 3];
        let inner = encode_server_dh_inner_data(&NONCE, &SERVER_NONCE, 3, &p, &g_a, 123_456)?;
        let encrypted =
            encrypt_exchange_answer(&inner, &NEW_NONCE, &SERVER_NONCE, &mut FillRandom(0x22))?;
        let response = encode_server_dh_params_ok(&NONCE, &SERVER_NONCE, &encrypted)?;
        let decoded = decode_server_dh_params(&response, &NONCE, &SERVER_NONCE, &NEW_NONCE)?;
        let encrypted_answer = match decoded {
            ServerDhParams::Ok { encrypted_answer } => encrypted_answer,
            ServerDhParams::Fail => panic!("expected OK"),
        };
        let decoded_inner =
            decrypt_server_dh_inner_data(encrypted_answer, &NEW_NONCE, &SERVER_NONCE, &NONCE)
                .expect("server exchange decryption");
        assert_eq!(decoded_inner.g_a(), &g_a);
        assert_eq!(decoded_inner.server_time(), 123_456);

        let g_b = [0, 0, 1, 2];
        let request = encode_client_dh_params(
            &NONCE,
            &SERVER_NONCE,
            0,
            &g_b,
            &NEW_NONCE,
            &mut FillRandom(0x33),
        )?;
        let decoded_client = decrypt_client_dh_params(&request, &NEW_NONCE, &SERVER_NONCE, &NONCE)
            .expect("client exchange decryption");
        assert_eq!(decoded_client.g_b(), &g_b);
        assert_eq!(decoded_client.retry_id(), 0);

        let aux = [1, 2, 3, 4, 5, 6, 7, 8];
        let ok = encode_dh_gen_ok(&NONCE, &SERVER_NONCE, &NEW_NONCE, &aux)?;
        let retry = encode_dh_gen_retry(&NONCE, &SERVER_NONCE, &NEW_NONCE, &aux)?;
        let fail = encode_dh_gen_fail(&NONCE, &SERVER_NONCE, &NEW_NONCE, &aux)?;
        assert_eq!(
            decode_dh_gen_answer(&ok, &NONCE, &SERVER_NONCE, &NEW_NONCE, &aux)?,
            DhGenAnswer::Ok
        );
        assert_eq!(
            decode_dh_gen_answer(&retry, &NONCE, &SERVER_NONCE, &NEW_NONCE, &aux)?,
            DhGenAnswer::Retry
        );
        assert_eq!(
            decode_dh_gen_answer(&fail, &NONCE, &SERVER_NONCE, &NEW_NONCE, &aux)?,
            DhGenAnswer::Fail
        );
        assert!(matches!(
            decode_dh_gen_answer(&ok, &NONCE, &SERVER_NONCE, &NEW_NONCE, &[9; 8]),
            Err(HandshakeError::HashMismatch)
        ));
        assert!(matches!(
            decode_dh_gen_answer(&ok, &[9; 16], &SERVER_NONCE, &NEW_NONCE, &aux),
            Err(HandshakeError::NonceMismatch)
        ));

        let server_fail = encode_server_dh_params_fail(&NONCE, &SERVER_NONCE, &NEW_NONCE)?;
        assert!(matches!(
            decode_server_dh_params(&server_fail, &NONCE, &SERVER_NONCE, &NEW_NONCE)?,
            ServerDhParams::Fail
        ));
        let mut bad_fail = server_fail;
        let last = bad_fail.len() - 1;
        bad_fail[last] ^= 1;
        assert!(matches!(
            decode_server_dh_params(&bad_fail, &NONCE, &SERVER_NONCE, &NEW_NONCE),
            Err(HandshakeError::HashMismatch)
        ));
        assert!(matches!(
            decrypt_exchange_answer(&[0_u8; 15], &NEW_NONCE, &SERVER_NONCE),
            Err(HandshakeError::InvalidEncryptedLength)
        ));

        let request = encode_req_dh_params(
            &NONCE,
            &SERVER_NONCE,
            &[1, 2],
            &[3, 4],
            42,
            &[7_u8; DH_MODULUS_BYTES],
        )?;
        let mut reader = Reader::new(&request);
        assert_eq!(reader.read_u32()?, REQ_DH_PARAMS_CONSTRUCTOR_ID);
        assert_eq!(reader.read_int128()?, NONCE);
        assert_eq!(reader.read_int128()?, SERVER_NONCE);
        assert_eq!(reader.read_bytes()?, &[1, 2]);
        assert_eq!(reader.read_bytes()?, &[3, 4]);
        assert_eq!(reader.read_i64()?, 42);
        assert_eq!(reader.read_bytes()?, &[7_u8; DH_MODULUS_BYTES]);
        reader.finish()?;
        Ok(())
    }

    #[test]
    fn state_machine_retry_success_and_fail_closed() -> Result<(), HandshakeError> {
        let mut fixture = Fixture::new();
        let response = server_response(fixture.params.p(), &fixture.g_a);
        let mut handshake = DhHandshake::new(&NONCE, &SERVER_NONCE, &NEW_NONCE);
        accept(&mut handshake, &mut fixture, &response);

        let first_inner = client_inner(0, &fixture.first_g_b);
        let mut random = request_random(&fixture.first_exponent, first_inner.len());
        let first_request = handshake.prepare_client_params(&mut random)?;
        let decoded = decrypt_client_dh_params(&first_request, &NEW_NONCE, &SERVER_NONCE, &NONCE)?;
        assert_eq!(decoded.retry_id(), 0);
        assert_eq!(decoded.g_b(), minimal(&fixture.first_g_b));

        let retry = encode_dh_gen_retry(&NONCE, &SERVER_NONCE, &NEW_NONCE, &fixture.first_aux)?;
        match handshake.receive_dh_gen(&retry)? {
            DhHandshakeOutcome::Retry { retry_id } => {
                assert_eq!(retry_id, i64::from_le_bytes(fixture.first_aux));
            }
            DhHandshakeOutcome::Completed(_) => panic!("retry unexpectedly completed"),
        }
        assert_eq!(handshake.state(), HandshakeState::ReadyForClientParams);
        assert_eq!(handshake.retries(), 1);

        let retry_id = i64::from_le_bytes(fixture.first_aux);
        let second_inner = client_inner(retry_id, &fixture.second_g_b);
        let mut random = request_random(&fixture.second_exponent, second_inner.len());
        // The first candidate repeats the previous attempt. The sampler must
        // reject it and consume the next chunk (the intended second exponent).
        random.chunks.push_front(fixture.first_exponent.to_vec());
        let second_request = handshake.prepare_client_params(&mut random)?;
        let decoded = decrypt_client_dh_params(&second_request, &NEW_NONCE, &SERVER_NONCE, &NONCE)?;
        assert_eq!(decoded.retry_id(), retry_id);
        assert_eq!(decoded.g_b(), minimal(&fixture.second_g_b));
        let ok = encode_dh_gen_ok(&NONCE, &SERVER_NONCE, &NEW_NONCE, &fixture.second_aux)?;
        match handshake.receive_dh_gen(&ok)? {
            DhHandshakeOutcome::Completed(completed) => {
                assert_eq!(completed.auth_key().id(), fixture.second_id);
                assert_eq!(
                    completed.server_salt(),
                    &initial_server_salt(&NEW_NONCE, &SERVER_NONCE)
                );
                assert_eq!(completed.server_time(), 123_456);
            }
            DhHandshakeOutcome::Retry { .. } => panic!("ok unexpectedly retried"),
        }
        assert_eq!(handshake.state(), HandshakeState::Complete);
        assert!(matches!(
            handshake.receive_dh_gen(&ok),
            Err(HandshakeError::InvalidState)
        ));

        let mut failed = DhHandshake::new(&NONCE, &SERVER_NONCE, &NEW_NONCE);
        accept(&mut failed, &mut fixture, &response);
        let first_inner = client_inner(0, &fixture.first_g_b);
        let mut random = request_random(&fixture.first_exponent, first_inner.len());
        failed.prepare_client_params(&mut random)?;
        let fail = encode_dh_gen_fail(&NONCE, &SERVER_NONCE, &NEW_NONCE, &fixture.first_aux)?;
        assert!(matches!(
            failed.receive_dh_gen(&fail),
            Err(HandshakeError::DhGenFailed)
        ));
        assert_eq!(failed.state(), HandshakeState::Failed);

        let mut bad_hash = DhHandshake::new(&NONCE, &SERVER_NONCE, &NEW_NONCE);
        accept(&mut bad_hash, &mut fixture, &response);
        let first_inner = client_inner(0, &fixture.first_g_b);
        let mut random = request_random(&fixture.first_exponent, first_inner.len());
        bad_hash.prepare_client_params(&mut random)?;
        let wrong_ok = encode_dh_gen_ok(&NONCE, &SERVER_NONCE, &NEW_NONCE, &[9; 8])?;
        assert!(matches!(
            bad_hash.receive_dh_gen(&wrong_ok),
            Err(HandshakeError::HashMismatch)
        ));
        assert_eq!(bad_hash.state(), HandshakeState::Failed);

        let mut limited = DhHandshake::with_max_retries(&NONCE, &SERVER_NONCE, &NEW_NONCE, 0)?;
        accept(&mut limited, &mut fixture, &response);
        let first_inner = client_inner(0, &fixture.first_g_b);
        let mut random = request_random(&fixture.first_exponent, first_inner.len());
        limited.prepare_client_params(&mut random)?;
        let retry = encode_dh_gen_retry(&NONCE, &SERVER_NONCE, &NEW_NONCE, &fixture.first_aux)?;
        assert!(matches!(
            limited.receive_dh_gen(&retry),
            Err(HandshakeError::RetryLimitExceeded)
        ));
        assert_eq!(limited.state(), HandshakeState::Failed);

        let rendered = format!("{handshake:?}");
        assert!(rendered.contains("<redacted>"));
        Ok(())
    }

    #[test]
    fn random_source_is_explicit_and_bounded() {
        assert!(matches!(
            sample_secret_exponent(&mut FailingRandom, None),
            Err(HandshakeError::RandomSourceFailed)
        ));
        let chunks = (0..MAX_EXPONENT_ATTEMPTS)
            .map(|_| vec![0_u8; DH_MODULUS_BYTES])
            .collect();
        assert!(matches!(
            sample_secret_exponent(&mut ScriptedRandom::new(chunks), None),
            Err(HandshakeError::InvalidSecretExponent)
        ));
        let previous = [7_u8; DH_MODULUS_BYTES];
        let chunks = (0..MAX_EXPONENT_ATTEMPTS)
            .map(|_| previous.to_vec())
            .collect();
        assert!(matches!(
            sample_secret_exponent(&mut ScriptedRandom::new(chunks), Some(&previous)),
            Err(HandshakeError::InvalidSecretExponent)
        ));
    }
}
