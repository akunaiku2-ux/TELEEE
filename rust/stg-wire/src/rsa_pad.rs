#![forbid(unsafe_code)]

//! Bounded Telegram RSA_PAD and pinned RSA public-key handling.
//!
//! This module implements the authorization-key `RSA_PAD` construction from
//! BAB 8.2: at most 144 inner bytes, 192 bytes of data plus random padding,
//! reversal, SHA-256, AES-256-IGE with a zero IV, adjusted temporary key, and
//! raw RSA public-key exponentiation to exactly 256 big-endian bytes. Random
//! input is injected through the existing `record::RandomSource` adapter. No
//! socket, OS RNG, private key, DH operation, or third-party Telegram wrapper
//! is used.
//!
//! The fixed 2048-bit arithmetic is deliberately local: 32 little-endian
//! limbs, fixed-loop modular multiplication, and the public exponent. It avoids
//! a new big-integer dependency and keeps `stg-wire` `no_std + alloc`.

extern crate alloc;

use alloc::string::String;
use core::cmp::Ordering;
use core::fmt;

use aes::cipher::{BlockCipherEncrypt, KeyInit};
use aes::{Aes256, Block};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

use crate::record::RandomSource;

pub const RSA_MODULUS_BYTES: usize = 256;
pub const RSA_PAD_DATA_LIMIT: usize = 144;
pub const RSA_PAD_PADDED_BYTES: usize = 192;
pub const RSA_PAD_DATA_WITH_HASH_BYTES: usize = 224;
pub const RSA_PAD_TEMP_KEY_BYTES: usize = 32;
/// Local anti-DoS bound, not a Telegram protocol constant.
pub const MAX_RSA_PAD_ATTEMPTS: usize = 64;

const RSA_LIMBS: usize = RSA_MODULUS_BYTES / 8;
const RSA_BITS: usize = RSA_LIMBS * 64;
const AES_BLOCK_BYTES: usize = 16;
const MAX_PEM_BYTES: usize = 2_048;
const MAX_DER_BYTES: usize = 1_024;
const FINGERPRINT_BUFFER_BYTES: usize = 512;
const PEM_BEGIN: &str = "-----BEGIN RSA PUBLIC KEY-----";
const PEM_END: &str = "-----END RSA PUBLIC KEY-----";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RsaPadError {
    InvalidPem,
    InvalidDer,
    InvalidModulus,
    InvalidExponent,
    InvalidKey,
    FingerprintMismatch,
    InputTooLarge,
    InvalidLength,
    RandomSourceFailed,
    AttemptLimit,
}

impl fmt::Display for RsaPadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::InvalidPem => "invalid or non-canonical RSA public-key PEM",
            Self::InvalidDer => "invalid or non-canonical PKCS#1 DER",
            Self::InvalidModulus => "invalid RSA modulus",
            Self::InvalidExponent => "invalid RSA public exponent",
            Self::InvalidKey => "key does not satisfy the Telegram 2048-bit policy",
            Self::FingerprintMismatch => "parsed RSA key does not match its pinned fingerprint",
            Self::InputTooLarge => "RSA_PAD inner data exceeds 144 bytes",
            Self::InvalidLength => "invalid RSA_PAD or arithmetic length",
            Self::RandomSourceFailed => "injected random source failed",
            Self::AttemptLimit => "RSA_PAD exhausted its local retry budget",
        };
        formatter.write_str(text)
    }
}

/// A parsed PKCS#1 RSA public key. The modulus is stored as minimal
/// big-endian bytes in a fixed 256-byte array; `modulus_len` records its
/// significant length. No private exponent or private key material is present.
pub struct RsaPublicKey {
    modulus: [u8; RSA_MODULUS_BYTES],
    modulus_len: usize,
    exponent: u32,
}

impl RsaPublicKey {
    /// Parses exactly one PKCS#1 `RSA PUBLIC KEY` PEM block. PKIX and private
    /// key PEM labels are intentionally rejected rather than guessed.
    pub fn from_pem(pem: &str) -> Result<Self, RsaPadError> {
        let der = decode_pem(pem)?;
        Self::from_der(&der)
    }

    /// Parses one complete, canonical PKCS#1 RSAPublicKey DER value.
    pub fn from_der(der: &[u8]) -> Result<Self, RsaPadError> {
        if der.is_empty() || der.len() > MAX_DER_BYTES {
            return Err(RsaPadError::InvalidDer);
        }
        let mut position = 0_usize;
        let sequence = der_tlv(der, &mut position, 0x30)?;
        if position != der.len() {
            return Err(RsaPadError::InvalidDer);
        }
        let mut inner = 0_usize;
        let modulus = positive_integer(
            der_tlv(sequence, &mut inner, 0x02)?,
            RsaPadError::InvalidModulus,
        )?;
        let exponent_bytes = positive_integer(
            der_tlv(sequence, &mut inner, 0x02)?,
            RsaPadError::InvalidExponent,
        )?;
        if inner != sequence.len() || modulus.is_empty() || modulus.len() > RSA_MODULUS_BYTES {
            return Err(RsaPadError::InvalidDer);
        }
        let exponent = parse_exponent(exponent_bytes)?;
        let mut key = Self {
            modulus: [0_u8; RSA_MODULUS_BYTES],
            modulus_len: modulus.len(),
            exponent,
        };
        key.modulus[..modulus.len()].copy_from_slice(modulus);
        Ok(key)
    }

    /// Returns the minimal unsigned big-endian modulus bytes used by TL and
    /// RSA arithmetic.
    pub fn modulus(&self) -> &[u8] {
        &self.modulus[..self.modulus_len]
    }

    pub const fn exponent(&self) -> u32 {
        self.exponent
    }

    /// Enforces the pinned Telegram key policy: a 2048-bit odd modulus and
    /// public exponent 65537. Parsing alone does not imply this policy.
    pub fn validate_telegram(&self) -> Result<(), RsaPadError> {
        if self.modulus_len != RSA_MODULUS_BYTES
            || self.modulus[0] & 0x80 == 0
            || self.modulus[RSA_MODULUS_BYTES - 1] & 1 == 0
            || self.exponent != 65_537
        {
            return Err(RsaPadError::InvalidKey);
        }
        Ok(())
    }

    /// Computes `SHA1(TL(n:string) || TL(e:string))` and interprets digest
    /// bytes 12..20 as a signed little-endian `i64`, as required by MTProto.
    pub fn fingerprint(&self) -> Result<i64, RsaPadError> {
        let mut buffer = [0_u8; FINGERPRINT_BUFFER_BYTES];
        let mut length = 0_usize;
        append_tl_field(&mut buffer, &mut length, self.modulus())?;
        let exponent_bytes = self.exponent.to_be_bytes();
        let first = exponent_bytes
            .iter()
            .position(|byte| *byte != 0)
            .ok_or(RsaPadError::InvalidExponent)?;
        append_tl_field(&mut buffer, &mut length, &exponent_bytes[first..])?;
        let digest = sha1(&buffer[..length]);
        let mut suffix = [0_u8; 8];
        suffix.copy_from_slice(&digest[12..20]);
        Ok(i64::from_le_bytes(suffix))
    }
}

impl fmt::Debug for RsaPublicKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RsaPublicKey")
            .field("modulus", &"<redacted>")
            .field("exponent", &self.exponent)
            .finish()
    }
}

impl Drop for RsaPublicKey {
    fn drop(&mut self) {
        self.modulus.as_mut_slice().zeroize();
        self.exponent.zeroize();
    }
}

/// Owned 256-byte RSA ciphertext. Debug output and Drop redact/zeroize it.
pub struct EncryptedRsaData([u8; RSA_MODULUS_BYTES]);

impl EncryptedRsaData {
    pub fn as_bytes(&self) -> &[u8; RSA_MODULUS_BYTES] {
        &self.0
    }
}

impl fmt::Debug for EncryptedRsaData {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("EncryptedRsaData(REDACTED)")
    }
}

impl Drop for EncryptedRsaData {
    fn drop(&mut self) {
        self.0.as_mut_slice().zeroize();
    }
}

struct ZeroizingArray<const N: usize>([u8; N]);

impl<const N: usize> ZeroizingArray<N> {
    fn new() -> Self {
        Self([0_u8; N])
    }
}

impl<const N: usize> Drop for ZeroizingArray<N> {
    fn drop(&mut self) {
        self.0.as_mut_slice().zeroize();
    }
}

/// Raw RSA public-key exponentiation with an exactly 256-byte big-endian
/// result. The input must already be less than the validated modulus.
pub fn rsa_encrypt(
    input: &[u8; RSA_MODULUS_BYTES],
    key: &RsaPublicKey,
) -> Result<EncryptedRsaData, RsaPadError> {
    key.validate_telegram()?;
    if compare_big_endian(input, key.modulus()) != Ordering::Less {
        return Err(RsaPadError::InvalidModulus);
    }
    let modulus = BigUint::from_be_bytes(key.modulus())?;
    let base = BigUint::from_be_bytes(input)?;
    let result = mod_pow(&base, key.exponent, &modulus);
    Ok(EncryptedRsaData(result.to_be_bytes()))
}

/// Encrypts one inner value with Telegram's exact RSA_PAD construction.
///
/// The initial random padding is generated once. If the 256-byte candidate is
/// greater than or equal to the modulus, only a new temporary key and the
/// subsequent steps are repeated, matching the protocol construction. The
/// caller supplies CSPRNG bytes; deterministic test adapters are supported.
pub fn rsa_pad<R: RandomSource + ?Sized>(
    data: &[u8],
    key: &RsaPublicKey,
    random: &mut R,
) -> Result<EncryptedRsaData, RsaPadError> {
    if data.len() > RSA_PAD_DATA_LIMIT {
        return Err(RsaPadError::InputTooLarge);
    }
    key.validate_telegram()?;

    let mut data_with_padding = ZeroizingArray::<RSA_PAD_PADDED_BYTES>::new();
    data_with_padding.0[..data.len()].copy_from_slice(data);
    fill_random(random, &mut data_with_padding.0[data.len()..])?;

    let mut reversed = ZeroizingArray::<RSA_PAD_PADDED_BYTES>::new();
    for index in 0..RSA_PAD_PADDED_BYTES {
        reversed.0[index] = data_with_padding.0[RSA_PAD_PADDED_BYTES - 1 - index];
    }

    for _ in 0..MAX_RSA_PAD_ATTEMPTS {
        let mut temp_key = ZeroizingArray::<RSA_PAD_TEMP_KEY_BYTES>::new();
        fill_random(random, &mut temp_key.0)?;

        let mut data_with_hash = ZeroizingArray::<RSA_PAD_DATA_WITH_HASH_BYTES>::new();
        data_with_hash.0[..RSA_PAD_PADDED_BYTES].copy_from_slice(&reversed.0);
        let mut hash = sha256_parts(&[&temp_key.0, &data_with_padding.0]);
        data_with_hash.0[RSA_PAD_PADDED_BYTES..].copy_from_slice(&hash);
        hash.zeroize();

        let mut aes_encrypted = ZeroizingArray::<RSA_PAD_DATA_WITH_HASH_BYTES>::new();
        aes256_ige(&temp_key.0, &data_with_hash.0, &mut aes_encrypted.0)?;

        let mut encrypted_hash = sha256_parts(&[&aes_encrypted.0]);
        let mut adjusted_key = ZeroizingArray::<RSA_PAD_TEMP_KEY_BYTES>::new();
        for ((adjusted, temp), hash) in adjusted_key
            .0
            .iter_mut()
            .zip(temp_key.0.iter())
            .zip(encrypted_hash.iter())
        {
            *adjusted = *temp ^ *hash;
        }
        encrypted_hash.zeroize();

        let mut candidate = ZeroizingArray::<RSA_MODULUS_BYTES>::new();
        candidate.0[..RSA_PAD_TEMP_KEY_BYTES].copy_from_slice(&adjusted_key.0);
        candidate.0[RSA_PAD_TEMP_KEY_BYTES..].copy_from_slice(&aes_encrypted.0);
        if compare_big_endian(&candidate.0, key.modulus()) != Ordering::Less {
            continue;
        }
        return rsa_encrypt(&candidate.0, key);
    }
    Err(RsaPadError::AttemptLimit)
}

fn fill_random<R: RandomSource + ?Sized>(
    random: &mut R,
    output: &mut [u8],
) -> Result<(), RsaPadError> {
    random
        .fill_bytes(output)
        .map_err(|_| RsaPadError::RandomSourceFailed)
}

fn compare_big_endian(left: &[u8], right: &[u8]) -> Ordering {
    for (left_byte, right_byte) in left.iter().zip(right) {
        match left_byte.cmp(right_byte) {
            Ordering::Equal => {}
            ordering => return ordering,
        }
    }
    left.len().cmp(&right.len())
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

fn aes256_ige(key: &[u8; 32], input: &[u8], output: &mut [u8]) -> Result<(), RsaPadError> {
    if input.len() != RSA_PAD_DATA_WITH_HASH_BYTES
        || output.len() != input.len()
        || input.len() % AES_BLOCK_BYTES != 0
    {
        return Err(RsaPadError::InvalidLength);
    }
    let mut key_material = aes::cipher::Array::from(*key);
    let cipher = Aes256::new(&key_material);
    key_material.as_mut_slice().zeroize();
    let mut previous_ciphertext = [0_u8; AES_BLOCK_BYTES];
    let mut previous_plaintext = [0_u8; AES_BLOCK_BYTES];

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

/// Fixed-size unsigned 2048-bit integer, least-significant limb first.
struct BigUint([u64; RSA_LIMBS]);

impl BigUint {
    fn zero() -> Self {
        Self([0_u64; RSA_LIMBS])
    }

    fn one() -> Self {
        let mut value = Self::zero();
        value.0[0] = 1;
        value
    }

    fn from_be_bytes(input: &[u8]) -> Result<Self, RsaPadError> {
        if input.len() > RSA_MODULUS_BYTES {
            return Err(RsaPadError::InvalidLength);
        }
        let mut value = Self::zero();
        for (index, byte) in input.iter().rev().enumerate() {
            let limb = index / 8;
            let shift = (index % 8) * 8;
            value.0[limb] |= u64::from(*byte) << shift;
        }
        Ok(value)
    }

    fn to_be_bytes(&self) -> [u8; RSA_MODULUS_BYTES] {
        let mut output = [0_u8; RSA_MODULUS_BYTES];
        for (index, byte) in output.iter_mut().rev().enumerate() {
            let limb = index / 8;
            let shift = (index % 8) * 8;
            *byte = (self.0[limb] >> shift) as u8;
        }
        output
    }

    fn bit(&self, index: usize) -> bool {
        (self.0[index / 64] >> (index % 64)) & 1 == 1
    }

    fn compare(&self, other: &Self) -> Ordering {
        for index in (0..RSA_LIMBS).rev() {
            match self.0[index].cmp(&other.0[index]) {
                Ordering::Equal => {}
                ordering => return ordering,
            }
        }
        Ordering::Equal
    }
}

impl Drop for BigUint {
    fn drop(&mut self) {
        for limb in &mut self.0 {
            limb.zeroize();
        }
    }
}

fn add_raw(left: &BigUint, right: &BigUint) -> (BigUint, u64) {
    let mut output = BigUint::zero();
    let mut carry = 0_u64;
    for index in 0..RSA_LIMBS {
        let total = u128::from(left.0[index]) + u128::from(right.0[index]) + u128::from(carry);
        output.0[index] = total as u64;
        carry = (total >> 64) as u64;
    }
    (output, carry)
}

/// Wrapping subtraction is intentional for the carry-out case in `add_mod`.
fn sub_raw(left: &BigUint, right: &BigUint) -> BigUint {
    let mut output = BigUint::zero();
    let mut borrow = 0_u64;
    for index in 0..RSA_LIMBS {
        let left_limb = u128::from(left.0[index]);
        let right_limb = u128::from(right.0[index]) + u128::from(borrow);
        if left_limb >= right_limb {
            output.0[index] = (left_limb - right_limb) as u64;
            borrow = 0;
        } else {
            output.0[index] = ((1_u128 << 64) + left_limb - right_limb) as u64;
            borrow = 1;
        }
    }
    output
}

fn add_mod(left: &BigUint, right: &BigUint, modulus: &BigUint) -> BigUint {
    let (sum, carry) = add_raw(left, right);
    if carry != 0 || sum.compare(modulus) != Ordering::Less {
        sub_raw(&sum, modulus)
    } else {
        sum
    }
}

/// Fixed-loop double-and-add modular multiplication. Both inputs are reduced
/// below the modulus, so each addition needs at most one subtraction.
fn mul_mod(left: &BigUint, right: &BigUint, modulus: &BigUint) -> BigUint {
    let mut result = BigUint::zero();
    let mut addend = BigUint(left.0);
    for bit in 0..RSA_BITS {
        if right.bit(bit) {
            result = add_mod(&result, &addend, modulus);
        }
        addend = add_mod(&addend, &addend, modulus);
    }
    result
}

/// Public-exponent modular exponentiation. The exponent is public (65537 for
/// pinned keys), and all 32 bits are processed with fixed-loop arithmetic.
fn mod_pow(base: &BigUint, exponent: u32, modulus: &BigUint) -> BigUint {
    let mut result = BigUint::one();
    let mut factor = BigUint(base.0);
    for bit in 0..32_u32 {
        if (exponent >> bit) & 1 == 1 {
            result = mul_mod(&result, &factor, modulus);
        }
        factor = mul_mod(&factor, &factor, modulus);
    }
    result
}

fn decode_pem(pem: &str) -> Result<alloc::vec::Vec<u8>, RsaPadError> {
    if pem.len() > MAX_PEM_BYTES {
        return Err(RsaPadError::InvalidPem);
    }
    let mut lines = pem.lines();
    if lines.next() != Some(PEM_BEGIN) {
        return Err(RsaPadError::InvalidPem);
    }
    let mut encoded = String::new();
    let mut found_end = false;
    for raw_line in lines.by_ref() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line == PEM_END {
            found_end = true;
            break;
        }
        if line.is_empty()
            || !line.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || byte == b'+' || byte == b'/' || byte == b'='
            })
        {
            return Err(RsaPadError::InvalidPem);
        }
        encoded.push_str(line);
    }
    if !found_end || lines.next().is_some() || encoded.is_empty() {
        return Err(RsaPadError::InvalidPem);
    }
    if encoded.len() > MAX_DER_BYTES * 2 {
        return Err(RsaPadError::InvalidPem);
    }
    STANDARD
        .decode(encoded.as_bytes())
        .map_err(|_| RsaPadError::InvalidPem)
}

fn der_tlv<'a>(
    input: &'a [u8],
    position: &mut usize,
    expected_tag: u8,
) -> Result<&'a [u8], RsaPadError> {
    let tag = *input.get(*position).ok_or(RsaPadError::InvalidDer)?;
    if tag != expected_tag {
        return Err(RsaPadError::InvalidDer);
    }
    *position += 1;
    let length = der_length(input, position)?;
    let end = (*position)
        .checked_add(length)
        .ok_or(RsaPadError::InvalidDer)?;
    if end > input.len() {
        return Err(RsaPadError::InvalidDer);
    }
    let value = &input[*position..end];
    *position = end;
    Ok(value)
}

fn der_length(input: &[u8], position: &mut usize) -> Result<usize, RsaPadError> {
    let first = *input.get(*position).ok_or(RsaPadError::InvalidDer)?;
    *position += 1;
    if first & 0x80 == 0 {
        return Ok(usize::from(first));
    }
    let count = usize::from(first & 0x7f);
    if count == 0 || count > core::mem::size_of::<usize>() {
        return Err(RsaPadError::InvalidDer);
    }
    let end = (*position)
        .checked_add(count)
        .ok_or(RsaPadError::InvalidDer)?;
    if end > input.len() || input[*position] == 0 {
        return Err(RsaPadError::InvalidDer);
    }
    let mut length = 0_usize;
    for byte in &input[*position..end] {
        length = length
            .checked_mul(256)
            .and_then(|value| value.checked_add(usize::from(*byte)))
            .ok_or(RsaPadError::InvalidDer)?;
    }
    if length < 128 {
        return Err(RsaPadError::InvalidDer);
    }
    *position = end;
    Ok(length)
}

fn positive_integer(bytes: &[u8], error: RsaPadError) -> Result<&[u8], RsaPadError> {
    if bytes.is_empty() || bytes[0] & 0x80 != 0 {
        return Err(error);
    }
    let significant = if bytes[0] == 0 {
        if bytes.len() == 1 || bytes[1] & 0x80 == 0 {
            return Err(error);
        }
        &bytes[1..]
    } else {
        bytes
    };
    if significant.is_empty() || significant.iter().all(|byte| *byte == 0) {
        return Err(error);
    }
    Ok(significant)
}

fn parse_exponent(bytes: &[u8]) -> Result<u32, RsaPadError> {
    if bytes.is_empty() || bytes.len() > 4 {
        return Err(RsaPadError::InvalidExponent);
    }
    let mut raw = [0_u8; 4];
    raw[4 - bytes.len()..].copy_from_slice(bytes);
    let exponent = u32::from_be_bytes(raw);
    if exponent < 3 || exponent & 1 == 0 {
        return Err(RsaPadError::InvalidExponent);
    }
    Ok(exponent)
}

fn append_tl_field(
    buffer: &mut [u8; FINGERPRINT_BUFFER_BYTES],
    length: &mut usize,
    value: &[u8],
) -> Result<(), RsaPadError> {
    if value.len() > 0x00ff_ffff {
        return Err(RsaPadError::InvalidKey);
    }
    let header: usize = if value.len() <= 253 { 1 } else { 4 };
    let unpadded = header
        .checked_add(value.len())
        .ok_or(RsaPadError::InvalidKey)?;
    let padded = unpadded
        .checked_add(3)
        .map(|value| value & !3)
        .ok_or(RsaPadError::InvalidKey)?;
    let end = (*length)
        .checked_add(padded)
        .ok_or(RsaPadError::InvalidKey)?;
    if end > buffer.len() {
        return Err(RsaPadError::InvalidKey);
    }
    if value.len() <= 253 {
        buffer[*length] = value.len() as u8;
        *length += 1;
    } else {
        buffer[*length] = 0xfe;
        buffer[*length + 1] = value.len() as u8;
        buffer[*length + 2] = (value.len() >> 8) as u8;
        buffer[*length + 3] = (value.len() >> 16) as u8;
        *length += 4;
    }
    buffer[*length..*length + value.len()].copy_from_slice(value);
    *length += value.len();
    for _ in unpadded..padded {
        buffer[*length] = 0;
        *length += 1;
    }
    Ok(())
}

/// One-shot SHA-1 for the bounded TL fingerprint input. SHA-1 is used only
/// where MTProto mandates it, never as a new password or signature primitive.
fn sha1(input: &[u8]) -> [u8; 20] {
    let mut state = [
        0x6745_2301_u32,
        0xefcd_ab89_u32,
        0x98ba_dcfe_u32,
        0x1032_5476_u32,
        0xc3d2_e1f0_u32,
    ];
    let mut offset = 0_usize;
    while offset + 64 <= input.len() {
        sha1_compress(&mut state, &input[offset..offset + 64]);
        offset += 64;
    }
    let remaining = input.len() - offset;
    let mut tail = [0_u8; 128];
    tail[..remaining].copy_from_slice(&input[offset..]);
    tail[remaining] = 0x80;
    let padded = if remaining < 56 { 64 } else { 128 };
    let bit_length = (input.len() as u64).wrapping_mul(8);
    tail[padded - 8..padded].copy_from_slice(&bit_length.to_be_bytes());
    for block in tail[..padded].chunks_exact(64) {
        sha1_compress(&mut state, block);
    }
    let mut output = [0_u8; 20];
    for (word, chunk) in state.iter().zip(output.chunks_exact_mut(4)) {
        chunk.copy_from_slice(&word.to_be_bytes());
    }
    output
}

fn sha1_compress(state: &mut [u32; 5], block: &[u8]) {
    let mut words = [0_u32; 80];
    for index in 0..16 {
        let offset = index * 4;
        words[index] = u32::from_be_bytes([
            block[offset],
            block[offset + 1],
            block[offset + 2],
            block[offset + 3],
        ]);
    }
    // The recurrence intentionally reads earlier schedule words by index.
    #[allow(clippy::needless_range_loop)]
    for index in 16..80 {
        words[index] =
            (words[index - 3] ^ words[index - 8] ^ words[index - 14] ^ words[index - 16])
                .rotate_left(1);
    }
    let mut a = state[0];
    let mut b = state[1];
    let mut c = state[2];
    let mut d = state[3];
    let mut e = state[4];
    for (index, word) in words.iter().enumerate() {
        let (function, constant) = match index {
            0..=19 => ((b & c) | ((!b) & d), 0x5a82_7999),
            20..=39 => (b ^ c ^ d, 0x6ed9_eba1),
            40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdc),
            _ => (b ^ c ^ d, 0xca62_c1d6),
        };
        let temporary = a
            .rotate_left(5)
            .wrapping_add(function)
            .wrapping_add(e)
            .wrapping_add(constant)
            .wrapping_add(*word);
        e = d;
        d = c;
        c = b.rotate_left(30);
        b = a;
        a = temporary;
    }
    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth_key::{RsaKeyProfile, pinned_rsa_key};
    use crate::record::RandomSourceError;
    use alloc::format;

    const RETRY_TEMP_KEY: [u8; 32] = [
        0x7d, 0x94, 0x06, 0xbd, 0xc6, 0xcd, 0x6b, 0xc3, 0x2e, 0xc9, 0xec, 0x1c, 0x1c, 0x6b, 0x6a,
        0x15, 0xe9, 0x5f, 0x4f, 0x22, 0x52, 0x20, 0x80, 0x3a, 0x8f, 0xef, 0x04, 0x15, 0xa2, 0xe5,
        0xe1, 0x1a,
    ];

    struct ZeroRandom;

    impl RandomSource for ZeroRandom {
        fn fill_bytes(&mut self, output: &mut [u8]) -> Result<(), RandomSourceError> {
            output.fill(0);
            Ok(())
        }
    }

    struct ScriptedRandom {
        calls: usize,
        exhaust: bool,
    }

    impl RandomSource for ScriptedRandom {
        fn fill_bytes(&mut self, output: &mut [u8]) -> Result<(), RandomSourceError> {
            self.calls += 1;
            if self.calls == 1 {
                output.fill(0);
            } else if self.exhaust || self.calls == 2 {
                output.copy_from_slice(&RETRY_TEMP_KEY);
            } else {
                output.fill(0);
            }
            Ok(())
        }
    }

    struct FailingRandom;

    impl RandomSource for FailingRandom {
        fn fill_bytes(&mut self, _output: &mut [u8]) -> Result<(), RandomSourceError> {
            Err(RandomSourceError)
        }
    }

    fn production_key() -> RsaPublicKey {
        pinned_rsa_key(RsaKeyProfile::Production)
            .parse_pinned()
            .unwrap()
    }

    #[test]
    fn sha1_standard_vectors_and_pinned_fingerprints() {
        assert_eq!(
            sha1(b"").as_slice(),
            [
                0xda, 0x39, 0xa3, 0xee, 0x5e, 0x6b, 0x4b, 0x0d, 0x32, 0x55, 0xbf, 0xef, 0x95, 0x60,
                0x18, 0x90, 0xaf, 0xd8, 0x07, 0x09,
            ]
            .as_slice()
        );
        assert_eq!(
            sha1(b"abc").as_slice(),
            [
                0xa9, 0x99, 0x3e, 0x36, 0x47, 0x06, 0x81, 0x6a, 0xba, 0x3e, 0x25, 0x71, 0x78, 0x50,
                0xc2, 0x6c, 0x9c, 0xd0, 0xd8, 0x9d,
            ]
            .as_slice()
        );
        for (profile, expected) in [
            (RsaKeyProfile::Production, -3_414_540_481_677_951_611_i64),
            (RsaKeyProfile::Test, -5_595_554_452_916_591_101_i64),
        ] {
            let key = pinned_rsa_key(profile).parse_pinned().unwrap();
            assert_eq!(key.fingerprint().unwrap(), expected);
            assert_eq!(key.modulus().len(), RSA_MODULUS_BYTES);
            assert_eq!(key.exponent(), 65_537);
        }
    }

    #[test]
    fn gotd_zero_random_vector_matches_independent_fixture() {
        let key = production_key();
        let data = [b'a'; RSA_PAD_DATA_LIMIT];
        let encrypted = rsa_pad(&data, &key, &mut ZeroRandom).unwrap();
        assert_eq!(
            encrypted.as_bytes().as_slice(),
            include_bytes!("../tests/fixtures/rsa-pad-zero.bin").as_slice()
        );
    }

    #[test]
    fn modulus_retry_uses_a_new_temp_key_and_preserves_the_golden_result() {
        let key = production_key();
        let data = [b'a'; RSA_PAD_DATA_LIMIT];
        let mut random = ScriptedRandom {
            calls: 0,
            exhaust: false,
        };
        let encrypted = rsa_pad(&data, &key, &mut random).unwrap();
        assert_eq!(random.calls, 3);
        assert_eq!(
            encrypted.as_bytes().as_slice(),
            include_bytes!("../tests/fixtures/rsa-pad-zero.bin").as_slice()
        );
    }

    #[test]
    fn retry_budget_and_random_failures_are_bounded() {
        let key = production_key();
        let data = [b'a'; RSA_PAD_DATA_LIMIT];
        let mut random = ScriptedRandom {
            calls: 0,
            exhaust: true,
        };
        assert!(matches!(
            rsa_pad(&data, &key, &mut random),
            Err(RsaPadError::AttemptLimit)
        ));
        assert_eq!(random.calls, MAX_RSA_PAD_ATTEMPTS + 1);
        assert!(matches!(
            rsa_pad(&data, &key, &mut FailingRandom),
            Err(RsaPadError::RandomSourceFailed)
        ));
        assert!(matches!(
            rsa_pad(&[0_u8; RSA_PAD_DATA_LIMIT + 1], &key, &mut ZeroRandom),
            Err(RsaPadError::InputTooLarge)
        ));
    }

    #[test]
    fn malformed_pem_der_and_telegram_policy_fail_closed() {
        let pem = pinned_rsa_key(RsaKeyProfile::Production).pem();
        assert!(matches!(
            RsaPublicKey::from_pem(""),
            Err(RsaPadError::InvalidPem)
        ));
        assert!(matches!(
            RsaPublicKey::from_pem(&format!("{pem}junk")),
            Err(RsaPadError::InvalidPem)
        ));
        let der = decode_pem(pem).unwrap();
        let mut trailing = der.clone();
        trailing.push(0);
        assert!(matches!(
            RsaPublicKey::from_der(&trailing),
            Err(RsaPadError::InvalidDer)
        ));
        let non_minimal_length = [0x30, 0x81, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x03];
        assert!(matches!(
            RsaPublicKey::from_der(&non_minimal_length),
            Err(RsaPadError::InvalidDer)
        ));
        let negative_modulus = [0x30, 0x06, 0x02, 0x01, 0x80, 0x02, 0x01, 0x03];
        assert!(matches!(
            RsaPublicKey::from_der(&negative_modulus),
            Err(RsaPadError::InvalidModulus)
        ));
        let small_key_der = [0x30, 0x06, 0x02, 0x01, 0x01, 0x02, 0x01, 0x03];
        let small_key = RsaPublicKey::from_der(&small_key_der).unwrap();
        assert!(matches!(
            small_key.validate_telegram(),
            Err(RsaPadError::InvalidKey)
        ));
    }

    #[test]
    fn fixed_arithmetic_matches_small_modular_exponentiation() {
        let modulus = BigUint::from_be_bytes(&[1, 1]).unwrap();
        let base = BigUint::from_be_bytes(&[2]).unwrap();
        let result = mod_pow(&base, 17, &modulus);
        let bytes = result.to_be_bytes();
        assert_eq!(bytes[RSA_MODULUS_BYTES - 1], 2);
        assert!(bytes[..RSA_MODULUS_BYTES - 1].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn debug_output_redacts_key_and_ciphertext() {
        let key = production_key();
        let rendered = format!("{key:?}");
        assert!(rendered.contains("redacted"));
        assert!(!rendered.contains("BEGIN RSA PUBLIC KEY"));
        let encrypted = rsa_pad(&[b'a'; RSA_PAD_DATA_LIMIT], &key, &mut ZeroRandom).unwrap();
        assert!(format!("{encrypted:?}").contains("REDACTED"));
    }
}
