#![forbid(unsafe_code)]

//! Bounded DH parameter and public-value validation for BAB 8.3.
//!
//! This module is Sans-I/O and `no_std + alloc`. It validates a 2048-bit
//! safe-prime modulus, the Telegram generator/residue rules, and strict public
//! value ranges. Primality uses small trial division followed by at least 40
//! Miller–Rabin rounds with bases sampled from an injected `RandomSource`.
//! The secret-exponent path uses a separate fixed-work, constant-time-source
//! Montgomery schedule; it does not generate randomness, open a socket, or
//! perform a live operation. Caller-supplied exponents remain caller-owned and
//! must come from a CSPRNG.

extern crate alloc;

use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt;

use zeroize::{Zeroize, Zeroizing};

use crate::record::{RandomSource, RandomSourceError};

pub const DH_MODULUS_BYTES: usize = 256;
pub const DH_LIMBS: usize = DH_MODULUS_BYTES / 8;
pub const DH_BITS: usize = DH_LIMBS * 64;
pub const DH_PUBLIC_SAFETY_BITS: usize = DH_BITS - 64;
pub const MILLER_RABIN_ROUNDS: u8 = 40;
pub const MAX_MILLER_RABIN_ROUNDS: u8 = 64;
pub const MAX_BASE_ATTEMPTS: u16 = 256;
pub const DH_CACHE_CAPACITY: usize = 8;

const SMALL_PRIMES: [u64; 54] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97,
    101, 103, 107, 109, 113, 127, 131, 137, 139, 149, 151, 157, 163, 167, 173, 179, 181, 191, 193,
    197, 199, 211, 223, 227, 229, 233, 239, 241, 251,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DhError {
    InvalidPrimeLength,
    InvalidPrime,
    InvalidGenerator,
    GeneratorResidue,
    PrimeFailed,
    SafePrimeFactorFailed,
    InvalidPublicValue,
    InvalidLimits,
    RandomSourceFailed,
    BaseExhausted,
    AllocationFailed,
    ArithmeticFailed,
    InvalidSecretExponent,
    InvalidSharedSecret,
}

impl fmt::Display for DhError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::InvalidPrimeLength => "DH prime must be exactly 256 bytes and 2048 bits",
            Self::InvalidPrime => "DH prime must be an odd integer greater than one",
            Self::InvalidGenerator => "DH generator must be in 2..=7 and 1 < g < p - 1",
            Self::GeneratorResidue => "DH generator does not satisfy the Telegram residue rule",
            Self::PrimeFailed => "DH prime failed primality validation",
            Self::SafePrimeFactorFailed => "(p - 1) / 2 failed primality validation",
            Self::InvalidPublicValue => "DH public value is malformed or outside the strict range",
            Self::InvalidLimits => "DH validation limits are outside the enforced bounds",
            Self::RandomSourceFailed => "injected DH random source failed",
            Self::BaseExhausted => "DH random base sampling exhausted its local bound",
            Self::AllocationFailed => "DH validation cache allocation failed",
            Self::ArithmeticFailed => "DH fixed-limb arithmetic invariant failed",
            Self::InvalidSecretExponent => {
                "DH secret exponent must be a fixed 256-byte integer greater than one"
            }
            Self::InvalidSharedSecret => "DH shared secret is zero or degenerate",
        };
        formatter.write_str(text)
    }
}

impl From<RandomSourceError> for DhError {
    fn from(_: RandomSourceError) -> Self {
        Self::RandomSourceFailed
    }
}

/// Caller-configurable work limits. The default and minimum Miller–Rabin
/// rounds are 40; the maximum is a local anti-DoS bound, not a protocol value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DhValidationLimits {
    miller_rabin_rounds: u8,
    max_base_attempts: u16,
}

impl DhValidationLimits {
    pub const fn new(miller_rabin_rounds: u8, max_base_attempts: u16) -> Self {
        Self {
            miller_rabin_rounds,
            max_base_attempts,
        }
    }

    pub const fn miller_rabin_rounds(self) -> u8 {
        self.miller_rabin_rounds
    }

    pub const fn max_base_attempts(self) -> u16 {
        self.max_base_attempts
    }
}

impl Default for DhValidationLimits {
    fn default() -> Self {
        Self::new(MILLER_RABIN_ROUNDS, MAX_BASE_ATTEMPTS)
    }
}

fn validate_limits(limits: DhValidationLimits) -> Result<(), DhError> {
    if !(MILLER_RABIN_ROUNDS..=MAX_MILLER_RABIN_ROUNDS).contains(&limits.miller_rabin_rounds)
        || limits.max_base_attempts == 0
        || limits.max_base_attempts > MAX_BASE_ATTEMPTS
    {
        return Err(DhError::InvalidLimits);
    }
    Ok(())
}

/// Unvalidated DH parameters. Construction checks only encoding and basic
/// shape; primality and subgroup validation require an explicit RNG call.
#[derive(Clone, Eq, PartialEq)]
pub struct DhParams {
    p: [u8; DH_MODULUS_BYTES],
    g: u32,
}

impl DhParams {
    pub fn new(p: &[u8], g: u32) -> Result<Self, DhError> {
        if p.len() != DH_MODULUS_BYTES || p[0] & 0x80 == 0 {
            return Err(DhError::InvalidPrimeLength);
        }
        if p[DH_MODULUS_BYTES - 1] & 1 == 0 {
            return Err(DhError::InvalidPrime);
        }
        if !(2..=7).contains(&g) {
            return Err(DhError::InvalidGenerator);
        }
        let mut fixed = [0_u8; DH_MODULUS_BYTES];
        fixed.copy_from_slice(p);
        Ok(Self { p: fixed, g })
    }

    pub fn p(&self) -> &[u8; DH_MODULUS_BYTES] {
        &self.p
    }

    pub const fn g(&self) -> u32 {
        self.g
    }

    pub fn validate<R: RandomSource + ?Sized>(
        &self,
        random: &mut R,
    ) -> Result<ValidatedDhParams, DhError> {
        self.validate_with_limits(random, DhValidationLimits::default())
    }

    pub fn validate_with_limits<R: RandomSource + ?Sized>(
        &self,
        random: &mut R,
        limits: DhValidationLimits,
    ) -> Result<ValidatedDhParams, DhError> {
        validate_limits(limits)?;
        let p = BigUint::from_be_bytes(&self.p)?;
        validate_generator(self.g, &p)?;
        if !is_probable_prime(&p, random, limits)? {
            return Err(DhError::PrimeFailed);
        }
        let q = half_minus_one(&p)?;
        if !is_probable_prime(&q, random, limits)? {
            return Err(DhError::SafePrimeFactorFailed);
        }
        Ok(ValidatedDhParams {
            p: self.p,
            g: self.g,
        })
    }
}

impl fmt::Debug for DhParams {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DhParams")
            .field("p", &"<redacted>")
            .field("g", &self.g)
            .finish()
    }
}

/// A parameter set that has completed both safe-prime checks. The token is the
/// capability required by the public-value range checks.
pub struct ValidatedDhParams {
    p: [u8; DH_MODULUS_BYTES],
    g: u32,
}

impl ValidatedDhParams {
    pub fn p(&self) -> &[u8; DH_MODULUS_BYTES] {
        &self.p
    }

    pub const fn g(&self) -> u32 {
        self.g
    }

    /// Validates one big-endian public value. Left-zero-padding is normalized;
    /// the accepted numeric interval is strict: `2^1984 < value < p - 2^1984`.
    pub fn validate_public_value(&self, value: &[u8]) -> Result<(), DhError> {
        let p = BigUint::from_be_bytes(&self.p)?;
        let value = parse_public_value(value)?;
        validate_public_range(&p, &value)
    }

    /// Validates client `g_a` and server `g_b` in that order. Validation is
    /// read-only and does not perform DH exponentiation.
    pub fn validate_public_pair(&self, client: &[u8], server: &[u8]) -> Result<(), DhError> {
        self.validate_public_value(client)?;
        self.validate_public_value(server)
    }

    /// Derives `peer_public^secret_exponent mod p` as a fixed 256-byte,
    /// left-zero-padded shared secret. The peer value must already satisfy the
    /// strict Telegram range, and the exponent must be a fixed-width integer
    /// greater than one. The full 2048-bit exponent domain is retained because
    /// Telegram/gotd does not reduce or bound it to `p-2`. No random exponent
    /// is generated here.
    ///
    /// The exponentiation uses the fixed 512-nibble schedule and constant-time
    /// source selection/REDC helpers below. This is a source-level timing
    /// review, not a claim of formal compiler/CPU constant-time verification.
    pub fn derive_shared_secret(
        &self,
        peer_public: &[u8],
        secret_exponent: &[u8; DH_MODULUS_BYTES],
    ) -> Result<DhSharedSecret, DhError> {
        let p = BigUint::from_be_bytes(&self.p)?;
        let peer = parse_public_value(peer_public)?;
        validate_public_range(&p, &peer)?;
        let exponent = BigUint::from_be_bytes(secret_exponent)?;
        validate_secret_exponent(&exponent)?;
        let context = Montgomery::new(&p)?;
        let shared_mont = context.mod_pow_mont_ct(&peer, &exponent)?;
        let shared = context.to_normal_ct(&shared_mont)?;
        validate_shared_secret(&p, &shared)?;
        Ok(DhSharedSecret {
            value: shared.to_be_bytes(),
        })
    }

    /// Derives this parameter set's public generator value `g^b mod p` as a
    /// fixed 256-byte, left-zero-padded big-endian integer. This is the client
    /// `g_b` operation; it uses the same fixed-width secret-exponent schedule
    /// as `derive_shared_secret`, but does not apply the peer-public-value
    /// input check to the small generator itself. The resulting `g_b` must
    /// still satisfy Telegram's strict public-value range.
    pub fn derive_generator_public(
        &self,
        secret_exponent: &[u8; DH_MODULUS_BYTES],
    ) -> Result<[u8; DH_MODULUS_BYTES], DhError> {
        let p = BigUint::from_be_bytes(&self.p)?;
        let base = BigUint::from_u64(u64::from(self.g));
        let exponent = BigUint::from_be_bytes(secret_exponent)?;
        validate_secret_exponent(&exponent)?;
        let context = Montgomery::new(&p)?;
        let public_mont = context.mod_pow_mont_ct(&base, &exponent)?;
        let public = context.to_normal_ct(&public_mont)?;
        validate_public_range(&p, &public)?;
        Ok(public.to_be_bytes())
    }
}

/// An owned DH shared secret / MTProto authorization-key value. Debug output
/// is redacted and the owned value is zeroized on drop. Use `as_bytes` only at
/// an explicit persistence or cryptographic boundary; never include it in logs.
pub struct DhSharedSecret {
    value: [u8; DH_MODULUS_BYTES],
}

impl DhSharedSecret {
    pub fn as_bytes(&self) -> &[u8; DH_MODULUS_BYTES] {
        &self.value
    }

    /// Wire-format `auth_key_id` (the final eight SHA-1 bytes).
    pub fn auth_key_id(&self) -> [u8; 8] {
        crate::auth_key::auth_key_id(&self.value)
    }

    /// `auth_key_aux_hash` (the first eight SHA-1 bytes), used by nonce-hash
    /// verification and retry identifiers.
    pub fn auth_key_aux_hash(&self) -> [u8; 8] {
        crate::auth_key::auth_key_aux_hash(&self.value)
    }

    /// Converts the derived value into the existing record-layer key owner.
    /// The identifier is derived here rather than supplied by a caller.
    pub fn to_record_auth_key(&self) -> Result<crate::record::AuthKey, crate::record::RecordError> {
        crate::record::AuthKey::new(self.value, self.auth_key_id())
    }
}

impl fmt::Debug for DhSharedSecret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("DhSharedSecret(REDACTED)")
    }
}

impl Drop for DhSharedSecret {
    fn drop(&mut self) {
        self.value.zeroize();
    }
}

impl fmt::Debug for ValidatedDhParams {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ValidatedDhParams")
            .field("p", &"<redacted>")
            .field("g", &self.g)
            .finish()
    }
}

struct DhCacheEntry {
    p: [u8; DH_MODULUS_BYTES],
    g: u32,
    miller_rabin_rounds: u8,
}

impl DhCacheEntry {
    fn from_validated(value: &ValidatedDhParams, rounds: u8) -> Self {
        Self {
            p: value.p,
            g: value.g,
            miller_rabin_rounds: rounds,
        }
    }

    fn matches(&self, params: &DhParams) -> bool {
        self.p == params.p && self.g == params.g
    }

    fn matches_validated(&self, value: &ValidatedDhParams) -> bool {
        self.p == value.p && self.g == value.g
    }

    fn to_validated(&self) -> ValidatedDhParams {
        ValidatedDhParams {
            p: self.p,
            g: self.g,
        }
    }
}

impl Drop for DhCacheEntry {
    fn drop(&mut self) {
        self.p.zeroize();
        self.g.zeroize();
    }
}

/// Bounded cache keyed by the complete `(g, p)` pair, never a prefix. A full
/// cache does not reject a new valid parameter set; it simply does not retain
/// that additional entry.
pub struct DhValidationCache {
    entries: Vec<DhCacheEntry>,
}

impl DhValidationCache {
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains(&self, params: &DhParams) -> bool {
        self.entries.iter().any(|entry| entry.matches(params))
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    fn retain(&mut self, validated: &ValidatedDhParams, rounds: u8) -> Result<(), DhError> {
        if let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.matches_validated(validated))
        {
            self.entries[index].miller_rabin_rounds =
                self.entries[index].miller_rabin_rounds.max(rounds);
            return Ok(());
        }
        if self.entries.len() < DH_CACHE_CAPACITY {
            self.entries
                .try_reserve(1)
                .map_err(|_| DhError::AllocationFailed)?;
            self.entries
                .push(DhCacheEntry::from_validated(validated, rounds));
        }
        Ok(())
    }

    pub fn validate<R: RandomSource + ?Sized>(
        &mut self,
        params: &DhParams,
        random: &mut R,
    ) -> Result<ValidatedDhParams, DhError> {
        self.validate_with_limits(params, random, DhValidationLimits::default())
    }

    pub fn validate_with_limits<R: RandomSource + ?Sized>(
        &mut self,
        params: &DhParams,
        random: &mut R,
        limits: DhValidationLimits,
    ) -> Result<ValidatedDhParams, DhError> {
        validate_limits(limits)?;
        let cached = self
            .entries
            .iter()
            .find(|entry| entry.matches(params))
            .map(|entry| (entry.miller_rabin_rounds, entry.to_validated()));
        if let Some((_, validated)) =
            cached.filter(|(rounds, _)| *rounds >= limits.miller_rabin_rounds)
        {
            return Ok(validated);
        }

        let validated = params.validate_with_limits(random, limits)?;
        self.retain(&validated, limits.miller_rabin_rounds)?;
        Ok(validated)
    }
}

impl Default for DhValidationCache {
    fn default() -> Self {
        Self::new()
    }
}

fn parse_public_value(value: &[u8]) -> Result<BigUint, DhError> {
    if value.is_empty() || value.len() > DH_MODULUS_BYTES {
        return Err(DhError::InvalidPublicValue);
    }
    let mut fixed = [0_u8; DH_MODULUS_BYTES];
    fixed[DH_MODULUS_BYTES - value.len()..].copy_from_slice(value);
    BigUint::from_be_bytes(&fixed).map_err(|_| DhError::InvalidPublicValue)
}

fn validate_generator(g: u32, p: &BigUint) -> Result<(), DhError> {
    if !(2..=7).contains(&g) {
        return Err(DhError::InvalidGenerator);
    }
    let one = BigUint::one();
    let (p_minus_one, borrow) = sub_raw(p, &one);
    if borrow {
        return Err(DhError::InvalidPrime);
    }
    let generator = BigUint::from_u64(u64::from(g));
    if generator.compare(&one) != Ordering::Greater
        || generator.compare(&p_minus_one) != Ordering::Less
    {
        return Err(DhError::InvalidGenerator);
    }

    let residue_ok = match g {
        2 => p.mod_small(8) == 7,
        3 => p.mod_small(3) == 2,
        4 => true,
        5 => matches!(p.mod_small(5), 1 | 4),
        6 => matches!(p.mod_small(24), 19 | 23),
        7 => matches!(p.mod_small(7), 3 | 5 | 6),
        _ => return Err(DhError::InvalidGenerator),
    };
    if !residue_ok {
        return Err(DhError::GeneratorResidue);
    }
    Ok(())
}

fn validate_public_range(p: &BigUint, value: &BigUint) -> Result<(), DhError> {
    let one = BigUint::one();
    let (p_minus_one, borrow) = sub_raw(p, &one);
    if borrow
        || value.compare(&one) != Ordering::Greater
        || value.compare(&p_minus_one) != Ordering::Less
    {
        return Err(DhError::InvalidPublicValue);
    }

    let mut safety_min = BigUint::zero();
    safety_min.0[DH_PUBLIC_SAFETY_BITS / 64] = 1;
    let (safety_max, borrow) = sub_raw(p, &safety_min);
    if borrow
        || value.compare(&safety_min) != Ordering::Greater
        || value.compare(&safety_max) != Ordering::Less
    {
        return Err(DhError::InvalidPublicValue);
    }
    Ok(())
}

fn validate_secret_exponent(exponent: &BigUint) -> Result<(), DhError> {
    let two = BigUint::from_u64(2);
    let (_, below_two) = sub_raw_ct(exponent, &two);
    // Only the lower bound is protocol-compatible: gotd samples a full
    // 2048-bit exponent and does not reduce it to p-2. A borrow means the
    // exponent is 0 or 1 and is rejected without a variable-length encoding.
    if below_two != 0 {
        return Err(DhError::InvalidSecretExponent);
    }
    Ok(())
}

fn validate_shared_secret(p: &BigUint, shared: &BigUint) -> Result<(), DhError> {
    let two = BigUint::from_u64(2);
    let (_, below_two) = sub_raw_ct(shared, &two);
    let (p_minus_one, p_borrow) = sub_raw_ct(p, &BigUint::one());
    let (_, below_p_minus_one) = sub_raw_ct(shared, &p_minus_one);
    let invalid = below_two | (below_p_minus_one ^ 1) | p_borrow;
    if invalid != 0 {
        return Err(DhError::InvalidSharedSecret);
    }
    Ok(())
}

fn half_minus_one(p: &BigUint) -> Result<BigUint, DhError> {
    let (minus_one, borrow) = sub_raw(p, &BigUint::one());
    if borrow {
        return Err(DhError::InvalidPrime);
    }
    Ok(minus_one.shr1())
}

fn decompose_n_minus_one(n: &BigUint) -> Result<(BigUint, u32), DhError> {
    let (mut d, borrow) = sub_raw(n, &BigUint::one());
    if borrow || d.is_zero() {
        return Err(DhError::ArithmeticFailed);
    }
    let mut s = 0_u32;
    while d.0[0] & 1 == 0 {
        d = d.shr1();
        s = s.checked_add(1).ok_or(DhError::ArithmeticFailed)?;
        if s > DH_BITS as u32 {
            return Err(DhError::ArithmeticFailed);
        }
    }
    Ok((d, s))
}

/// Fixed-size unsigned integer, least-significant limb first.
#[derive(Clone, Debug, Eq, PartialEq)]
struct BigUint([u64; DH_LIMBS]);

// Fixed-limb indices are intentional parts of the arithmetic contract.
#[allow(clippy::needless_range_loop)]
impl BigUint {
    fn zero() -> Self {
        Self([0_u64; DH_LIMBS])
    }

    fn one() -> Self {
        let mut value = Self::zero();
        value.0[0] = 1;
        value
    }

    fn from_u64(value: u64) -> Self {
        let mut result = Self::zero();
        result.0[0] = value;
        result
    }

    fn from_be_bytes(input: &[u8]) -> Result<Self, DhError> {
        if input.len() > DH_MODULUS_BYTES {
            return Err(DhError::ArithmeticFailed);
        }
        let mut value = Self::zero();
        for (index, byte) in input.iter().rev().enumerate() {
            let limb = index / 8;
            let shift = (index % 8) * 8;
            value.0[limb] |= u64::from(*byte) << shift;
        }
        Ok(value)
    }

    #[allow(dead_code)]
    fn to_be_bytes(&self) -> [u8; DH_MODULUS_BYTES] {
        let mut output = [0_u8; DH_MODULUS_BYTES];
        for (index, byte) in output.iter_mut().rev().enumerate() {
            let limb = index / 8;
            let shift = (index % 8) * 8;
            *byte = (self.0[limb] >> shift) as u8;
        }
        output
    }

    fn compare(&self, other: &Self) -> Ordering {
        for index in (0..DH_LIMBS).rev() {
            match self.0[index].cmp(&other.0[index]) {
                Ordering::Equal => {}
                ordering => return ordering,
            }
        }
        Ordering::Equal
    }

    fn bit_len(&self) -> usize {
        for index in (0..DH_LIMBS).rev() {
            if self.0[index] != 0 {
                return index * 64 + (64 - self.0[index].leading_zeros() as usize);
            }
        }
        0
    }

    fn is_zero(&self) -> bool {
        self.0.iter().all(|limb| *limb == 0)
    }

    fn shr1(&self) -> Self {
        let mut output = Self::zero();
        let mut carry = 0_u64;
        for index in (0..DH_LIMBS).rev() {
            let next_carry = self.0[index] & 1;
            output.0[index] = (self.0[index] >> 1) | (carry << 63);
            carry = next_carry;
        }
        output
    }

    fn nibble(&self, index: usize) -> u8 {
        let bit = index * 4;
        ((self.0[bit / 64] >> (bit % 64)) & 0x0f) as u8
    }

    fn bit(&self, index: usize) -> bool {
        index < DH_BITS && ((self.0[index / 64] >> (index % 64)) & 1) != 0
    }

    fn mod_small(&self, divisor: u64) -> u64 {
        let mut remainder = 0_u128;
        for index in (0..DH_LIMBS).rev() {
            remainder = ((remainder << 64) | u128::from(self.0[index])) % u128::from(divisor);
        }
        remainder as u64
    }
}

impl Zeroize for BigUint {
    fn zeroize(&mut self) {
        for limb in &mut self.0 {
            limb.zeroize();
        }
    }
}

impl Drop for BigUint {
    fn drop(&mut self) {
        self.zeroize();
    }
}

#[allow(clippy::needless_range_loop)]
fn add_raw(left: &BigUint, right: &BigUint) -> (BigUint, u64) {
    let mut output = BigUint::zero();
    let mut carry = 0_u64;
    for index in 0..DH_LIMBS {
        let total = u128::from(left.0[index]) + u128::from(right.0[index]) + u128::from(carry);
        output.0[index] = total as u64;
        carry = (total >> 64) as u64;
    }
    (output, carry)
}

#[allow(clippy::needless_range_loop)]
fn sub_raw(left: &BigUint, right: &BigUint) -> (BigUint, bool) {
    let mut output = BigUint::zero();
    let mut borrow = false;
    for index in 0..DH_LIMBS {
        let (first, first_borrow) = left.0[index].overflowing_sub(right.0[index]);
        let (second, second_borrow) = first.overflowing_sub(u64::from(borrow));
        output.0[index] = second;
        borrow = first_borrow || second_borrow;
    }
    (output, borrow)
}

fn sub_wrapped(left: &BigUint, right: &BigUint) -> BigUint {
    sub_raw(left, right).0
}

fn add_mod(left: &BigUint, right: &BigUint, modulus: &BigUint) -> BigUint {
    let (sum, carry) = add_raw(left, right);
    if carry != 0 || sum.compare(modulus) != Ordering::Less {
        // Wrapped subtraction is intentional for the carry-out case.
        sub_wrapped(&sum, modulus)
    } else {
        sum
    }
}

struct Montgomery {
    modulus: BigUint,
    n_prime: u64,
    r_mod: BigUint,
    r2: BigUint,
}

impl Montgomery {
    fn new(modulus: &BigUint) -> Result<Self, DhError> {
        if modulus.is_zero()
            || modulus.0[0] & 1 == 0
            || modulus.compare(&BigUint::one()) != Ordering::Greater
        {
            return Err(DhError::ArithmeticFailed);
        }
        let n0 = modulus.0[0];
        let mut inverse = 1_u64;
        for _ in 0..6 {
            inverse = inverse.wrapping_mul(2_u64.wrapping_sub(n0.wrapping_mul(inverse)));
        }
        if n0.wrapping_mul(inverse) != 1 {
            return Err(DhError::ArithmeticFailed);
        }
        let n_prime = 0_u64.wrapping_sub(inverse);

        // R mod n and R^2 mod n are setup-only values. They are computed with
        // the simple fixed-limb add path before Montgomery multiplication is
        // available, keeping the context self-contained.
        let mut r_mod = BigUint::one();
        for _ in 0..DH_BITS {
            r_mod = add_mod(&r_mod, &r_mod, modulus);
        }
        let mut r2 = r_mod.clone();
        for _ in 0..DH_BITS {
            r2 = add_mod(&r2, &r2, modulus);
        }
        Ok(Self {
            modulus: modulus.clone(),
            n_prime,
            r_mod,
            r2,
        })
    }

    fn to_mont(&self, value: &BigUint) -> Result<BigUint, DhError> {
        if value.compare(&self.modulus) != Ordering::Less {
            return Err(DhError::ArithmeticFailed);
        }
        mont_mul(value, &self.r2, &self.modulus, self.n_prime)
    }

    fn to_normal(&self, value: &BigUint) -> Result<BigUint, DhError> {
        mont_mul(value, &BigUint::one(), &self.modulus, self.n_prime)
    }

    #[allow(clippy::needless_range_loop)]
    fn mod_pow_mont(&self, base: &BigUint, exponent: &BigUint) -> Result<BigUint, DhError> {
        if base.compare(&self.modulus) != Ordering::Less || exponent.bit_len() > DH_BITS {
            return Err(DhError::ArithmeticFailed);
        }
        // Sixteen precomputed powers reduce the fixed 2048-bit exponentiation
        // to 2048 squarings plus at most 512 table multiplications.
        let mut table: [BigUint; 16] = core::array::from_fn(|_| BigUint::zero());
        table[0] = self.r_mod.clone();
        table[1] = self.to_mont(base)?;
        for index in 2..16 {
            let next = mont_mul(&table[index - 1], &table[1], &self.modulus, self.n_prime)?;
            table[index] = next;
        }
        let mut result = table[0].clone();
        let nibble_count = exponent.bit_len().div_ceil(4);
        if nibble_count == 0 {
            return Ok(result);
        }
        for nibble_index in (0..nibble_count).rev() {
            for _ in 0..4 {
                result = mont_mul(&result, &result, &self.modulus, self.n_prime)?;
            }
            let nibble = exponent.nibble(nibble_index);
            if nibble != 0 {
                result = mont_mul(
                    &result,
                    &table[usize::from(nibble)],
                    &self.modulus,
                    self.n_prime,
                )?;
            }
        }
        Ok(result)
    }

    #[allow(dead_code)]
    fn mod_pow_normal(&self, base: &BigUint, exponent: &BigUint) -> Result<BigUint, DhError> {
        self.to_normal(&self.mod_pow_mont(base, exponent)?)
    }

    fn to_normal_ct(&self, value: &BigUint) -> Result<BigUint, DhError> {
        let (normal, valid) = mont_mul_ct(value, &BigUint::one(), &self.modulus, self.n_prime);
        if valid {
            Ok(normal)
        } else {
            Err(DhError::ArithmeticFailed)
        }
    }

    /// Fixed-work secret-exponent exponentiation. Every one of the 512
    /// nibbles performs four squarings and one multiplication, including zero
    /// nibbles. Window selection is a fixed scan with masks, never a secret
    /// table index or branch.
    fn mod_pow_mont_ct(&self, base: &BigUint, exponent: &BigUint) -> Result<BigUint, DhError> {
        // The base is the peer's public value. The exponent is fixed at 2048
        // bits by BigUint, so no secret bit-length branch is needed.
        if base.compare(&self.modulus) != Ordering::Less {
            return Err(DhError::ArithmeticFailed);
        }
        let mut table: [BigUint; 16] = core::array::from_fn(|_| BigUint::zero());
        table[0] = self.r_mod.clone();
        table[1] = self.to_mont(base)?;
        for index in 2..16 {
            let next = mont_mul(&table[index - 1], &table[1], &self.modulus, self.n_prime)?;
            table[index] = next;
        }
        let mut result = self.r_mod.clone();
        let mut valid = true;
        for nibble_index in (0..(DH_BITS / 4)).rev() {
            for _ in 0..4 {
                let (next, next_valid) = mont_mul_ct(&result, &result, &self.modulus, self.n_prime);
                result = next;
                valid &= next_valid;
            }
            let selected = select_window(&table, exponent.nibble(nibble_index));
            let (next, next_valid) = mont_mul_ct(&result, &selected, &self.modulus, self.n_prime);
            result = next;
            valid &= next_valid;
        }
        if valid {
            Ok(result)
        } else {
            Err(DhError::ArithmeticFailed)
        }
    }
}

impl Drop for Montgomery {
    fn drop(&mut self) {
        self.modulus.zeroize();
        self.n_prime.zeroize();
        self.r_mod.zeroize();
        self.r2.zeroize();
    }
}

/// Crate-internal fixed-width modular arithmetic for protocol compositions
/// such as SRP. The modulus must occupy the full 2048-bit width; this makes
/// reduction of one fixed-width input a single conditional subtraction.
pub(crate) struct ModArithmetic {
    modulus: BigUint,
    context: Montgomery,
}

impl ModArithmetic {
    pub(crate) fn new(modulus: &[u8; DH_MODULUS_BYTES]) -> Result<Self, DhError> {
        if modulus[0] & 0x80 == 0 {
            return Err(DhError::ArithmeticFailed);
        }
        let modulus = BigUint::from_be_bytes(modulus)?;
        let context = Montgomery::new(&modulus)?;
        Ok(Self { modulus, context })
    }

    fn parse(input: &[u8]) -> Result<BigUint, DhError> {
        if input.is_empty() || input.len() > DH_MODULUS_BYTES {
            return Err(DhError::InvalidPublicValue);
        }
        let mut fixed = [0_u8; DH_MODULUS_BYTES];
        fixed[DH_MODULUS_BYTES - input.len()..].copy_from_slice(input);
        BigUint::from_be_bytes(&fixed)
    }

    fn reduce(&self, value: BigUint) -> BigUint {
        if value.compare(&self.modulus) == Ordering::Less {
            value
        } else {
            sub_wrapped(&value, &self.modulus)
        }
    }

    pub(crate) fn validate_public(&self, value: &[u8]) -> Result<(), DhError> {
        let value = Self::parse(value)?;
        if value.is_zero() || value.compare(&self.modulus) != Ordering::Less {
            return Err(DhError::InvalidPublicValue);
        }
        Ok(())
    }

    pub(crate) fn pow(
        &self,
        base: &[u8],
        exponent: &[u8],
    ) -> Result<[u8; DH_MODULUS_BYTES], DhError> {
        let base = Self::parse(base)?;
        if base.compare(&self.modulus) != Ordering::Less || exponent.len() != DH_MODULUS_BYTES {
            return Err(DhError::ArithmeticFailed);
        }
        let exponent = BigUint::from_be_bytes(exponent)?;
        let result = self.context.mod_pow_mont_ct(&base, &exponent)?;
        Ok(self.context.to_normal_ct(&result)?.to_be_bytes())
    }

    pub(crate) fn mul(&self, left: &[u8], right: &[u8]) -> Result<[u8; DH_MODULUS_BYTES], DhError> {
        let left = self.reduce(Self::parse(left)?);
        let right = self.reduce(Self::parse(right)?);
        let left = self.context.to_mont(&left)?;
        let right = self.context.to_mont(&right)?;
        let product = mont_mul(&left, &right, &self.modulus, self.context.n_prime)?;
        Ok(self.context.to_normal_ct(&product)?.to_be_bytes())
    }

    pub(crate) fn sub(&self, left: &[u8], right: &[u8]) -> Result<[u8; DH_MODULUS_BYTES], DhError> {
        let left = self.reduce(Self::parse(left)?);
        let right = self.reduce(Self::parse(right)?);
        if right.is_zero() {
            return Ok(left.to_be_bytes());
        }
        let complement = sub_wrapped(&self.modulus, &right);
        Ok(add_mod(&left, &complement, &self.modulus).to_be_bytes())
    }

    pub(crate) fn modulus_minus_one(&self) -> [u8; DH_MODULUS_BYTES] {
        sub_wrapped(&self.modulus, &BigUint::one()).to_be_bytes()
    }
}

fn parse_fixed_input(input: &[u8]) -> Result<BigUint, DhError> {
    ModArithmetic::parse(input)
}

fn reduce_fixed(value: &BigUint, modulus: &BigUint) -> BigUint {
    if value.compare(modulus) == Ordering::Less {
        value.clone()
    } else {
        sub_wrapped(value, modulus)
    }
}

/// Adds two fixed-width integers modulo a full-width modulus. This helper also
/// supports the even `p - 1` exponent modulus; inputs are reduced first.
pub(crate) fn mod_add_fixed(
    left: &[u8],
    right: &[u8],
    modulus: &[u8; DH_MODULUS_BYTES],
) -> Result<[u8; DH_MODULUS_BYTES], DhError> {
    if modulus[0] & 0x80 == 0 {
        return Err(DhError::ArithmeticFailed);
    }
    let modulus_value = BigUint::from_be_bytes(modulus)?;
    let left = reduce_fixed(&parse_fixed_input(left)?, &modulus_value);
    let right = reduce_fixed(&parse_fixed_input(right)?, &modulus_value);
    Ok(add_mod(&left, &right, &modulus_value).to_be_bytes())
}

/// Multiplies two fixed-width integers modulo a full-width modulus using a
/// bounded double-and-add schedule. It is used for the even `p - 1` modulus,
/// where Montgomery setup is intentionally not applicable.
pub(crate) fn mod_mul_fixed(
    left: &[u8],
    right: &[u8],
    modulus: &[u8; DH_MODULUS_BYTES],
) -> Result<[u8; DH_MODULUS_BYTES], DhError> {
    if modulus[0] & 0x80 == 0 {
        return Err(DhError::ArithmeticFailed);
    }
    let modulus = BigUint::from_be_bytes(modulus)?;
    if modulus.is_zero() {
        return Err(DhError::ArithmeticFailed);
    }
    let left = reduce_fixed(&parse_fixed_input(left)?, &modulus);
    let right = reduce_fixed(&parse_fixed_input(right)?, &modulus);
    let mut result = BigUint::zero();
    let mut addend = left;
    for bit in 0..DH_BITS {
        if right.bit(bit) {
            result = add_mod(&result, &addend, &modulus);
        }
        addend = add_mod(&addend, &addend, &modulus);
    }
    Ok(result.to_be_bytes())
}

/// Montgomery REDC using a full 2N-limb product and N reduction rows. The
/// extra limb retains the possible carry before the final conditional subtract.
#[allow(clippy::needless_range_loop)]
fn mont_mul(
    left: &BigUint,
    right: &BigUint,
    modulus: &BigUint,
    n_prime: u64,
) -> Result<BigUint, DhError> {
    if left.compare(modulus) != Ordering::Less || right.compare(modulus) != Ordering::Less {
        return Err(DhError::ArithmeticFailed);
    }
    let mut t = [0_u64; 2 * DH_LIMBS + 1];
    for i in 0..DH_LIMBS {
        let mut carry = 0_u128;
        for j in 0..DH_LIMBS {
            let index = i + j;
            let total =
                u128::from(t[index]) + u128::from(left.0[i]) * u128::from(right.0[j]) + carry;
            t[index] = total as u64;
            carry = total >> 64;
        }
        let mut index = i + DH_LIMBS;
        while carry != 0 {
            let slot = t.get_mut(index).ok_or(DhError::ArithmeticFailed)?;
            let total = u128::from(*slot) + carry;
            *slot = total as u64;
            carry = total >> 64;
            index += 1;
        }
    }

    for i in 0..DH_LIMBS {
        let m = t[i].wrapping_mul(n_prime);
        let mut carry = 0_u128;
        for j in 0..DH_LIMBS {
            let index = i + j;
            let total = u128::from(t[index]) + u128::from(m) * u128::from(modulus.0[j]) + carry;
            t[index] = total as u64;
            carry = total >> 64;
        }
        let mut index = i + DH_LIMBS;
        while carry != 0 {
            let slot = t.get_mut(index).ok_or(DhError::ArithmeticFailed)?;
            let total = u128::from(*slot) + carry;
            *slot = total as u64;
            carry = total >> 64;
            index += 1;
        }
    }

    if t[..DH_LIMBS].iter().any(|limb| *limb != 0) {
        return Err(DhError::ArithmeticFailed);
    }
    let mut output = BigUint::zero();
    output.0.copy_from_slice(&t[DH_LIMBS..2 * DH_LIMBS]);
    let mut high = t[2 * DH_LIMBS];
    if high != 0 || output.compare(modulus) != Ordering::Less {
        let mut borrow = false;
        for index in 0..DH_LIMBS {
            let (first, first_borrow) = output.0[index].overflowing_sub(modulus.0[index]);
            let (second, second_borrow) = first.overflowing_sub(u64::from(borrow));
            output.0[index] = second;
            borrow = first_borrow || second_borrow;
        }
        high = high.wrapping_sub(u64::from(borrow));
    }
    if high != 0 {
        return Err(DhError::ArithmeticFailed);
    }
    Ok(output)
}

/// Constant-time-source subtraction returning a 0/1 borrow. The loop bounds
/// and arithmetic do not depend on the operand values.
#[allow(clippy::needless_range_loop)]
fn sub_raw_ct(left: &BigUint, right: &BigUint) -> (BigUint, u64) {
    let mut output = BigUint::zero();
    let mut borrow = 0_u64;
    for index in 0..DH_LIMBS {
        let (first, first_borrow) = left.0[index].overflowing_sub(right.0[index]);
        let (second, second_borrow) = first.overflowing_sub(borrow);
        output.0[index] = second;
        borrow = u64::from(first_borrow) | u64::from(second_borrow);
    }
    (output, borrow)
}

fn nonzero_bit(value: u64) -> u64 {
    ((value | value.wrapping_neg()) >> 63) & 1
}

fn nonzero_bit_u128(value: u128) -> u64 {
    (((value | value.wrapping_neg()) >> 127) & 1) as u64
}

/// Selects one of sixteen public window entries with a fixed mask scan. The
/// nibble is secret exponent material and is never used as an index.
#[allow(clippy::needless_range_loop)]
fn select_window(table: &[BigUint; 16], nibble: u8) -> BigUint {
    let mut selected = table[0].clone();
    for index in 1..16 {
        let different = nonzero_bit(u64::from(nibble ^ (index as u8)));
        let mask = 0_u64.wrapping_sub(different ^ 1);
        for limb in 0..DH_LIMBS {
            selected.0[limb] = (selected.0[limb] & !mask) | (table[index].0[limb] & mask);
        }
    }
    selected
}

/// Montgomery REDC with fixed carry-propagation bounds and a masked final
/// conditional subtraction. Unlike the public-value helper above, this routine
/// is intended for secret-dependent operands. Invalid arithmetic is accumulated
/// and returned only after the fixed work, rather than taking a secret-dependent
/// early exit.
#[allow(clippy::needless_range_loop)]
fn mont_mul_ct(
    left: &BigUint,
    right: &BigUint,
    modulus: &BigUint,
    n_prime: u64,
) -> (BigUint, bool) {
    let (_, left_borrow) = sub_raw_ct(left, modulus);
    let (_, right_borrow) = sub_raw_ct(right, modulus);
    let mut invalid = (left_borrow ^ 1) | (right_borrow ^ 1);
    let mut t = Zeroizing::new([0_u64; 2 * DH_LIMBS + 1]);

    for i in 0..DH_LIMBS {
        let mut carry = 0_u128;
        for j in 0..DH_LIMBS {
            let index = i + j;
            let total =
                u128::from(t[index]) + u128::from(left.0[i]) * u128::from(right.0[j]) + carry;
            t[index] = total as u64;
            carry = total >> 64;
        }
        for index in (i + DH_LIMBS)..=(2 * DH_LIMBS) {
            let total = u128::from(t[index]) + carry;
            t[index] = total as u64;
            carry = total >> 64;
        }
        invalid |= nonzero_bit_u128(carry);
    }

    for i in 0..DH_LIMBS {
        let m = t[i].wrapping_mul(n_prime);
        let mut carry = 0_u128;
        for j in 0..DH_LIMBS {
            let index = i + j;
            let total = u128::from(t[index]) + u128::from(m) * u128::from(modulus.0[j]) + carry;
            t[index] = total as u64;
            carry = total >> 64;
        }
        for index in (i + DH_LIMBS)..=(2 * DH_LIMBS) {
            let total = u128::from(t[index]) + carry;
            t[index] = total as u64;
            carry = total >> 64;
        }
        invalid |= nonzero_bit_u128(carry);
    }

    let mut low_nonzero = 0_u64;
    for index in 0..DH_LIMBS {
        low_nonzero |= t[index];
    }
    let mut output = BigUint::zero();
    output.0.copy_from_slice(&t[DH_LIMBS..2 * DH_LIMBS]);
    let high = t[2 * DH_LIMBS];
    let (reduced, borrow) = sub_raw_ct(&output, modulus);
    let subtract = nonzero_bit(high) | (borrow ^ 1);
    let subtract_mask = 0_u64.wrapping_sub(subtract);
    for index in 0..DH_LIMBS {
        output.0[index] = (output.0[index] & !subtract_mask) | (reduced.0[index] & subtract_mask);
    }
    let high_after = high.wrapping_sub(subtract & borrow);
    invalid |= nonzero_bit(low_nonzero) | nonzero_bit(high_after);
    (output, invalid == 0)
}

fn random_base<R: RandomSource + ?Sized>(
    n: &BigUint,
    maximum: &BigUint,
    random: &mut R,
    max_attempts: u16,
) -> Result<BigUint, DhError> {
    let bits = n.bit_len();
    if !(2..=DH_BITS).contains(&bits) {
        return Err(DhError::ArithmeticFailed);
    }
    let significant_bytes = bits.div_ceil(8);
    let leading = DH_MODULUS_BYTES - significant_bytes;
    let mask_bits = bits % 8;
    let two = BigUint::from_u64(2);

    for _ in 0..max_attempts {
        let mut bytes = [0_u8; DH_MODULUS_BYTES];
        random
            .fill_bytes(&mut bytes)
            .map_err(|_| DhError::RandomSourceFailed)?;
        for byte in &mut bytes[..leading] {
            *byte = 0;
        }
        if mask_bits != 0 {
            bytes[leading] &= (1_u8 << mask_bits) - 1;
        }
        let candidate = BigUint::from_be_bytes(&bytes)?;
        bytes.zeroize();
        if candidate.compare(&two) != Ordering::Less
            && candidate.compare(maximum) != Ordering::Greater
        {
            return Ok(candidate);
        }
    }
    Err(DhError::BaseExhausted)
}

fn is_probable_prime<R: RandomSource + ?Sized>(
    n: &BigUint,
    random: &mut R,
    limits: DhValidationLimits,
) -> Result<bool, DhError> {
    validate_limits(limits)?;
    let two = BigUint::from_u64(2);
    let three = BigUint::from_u64(3);
    match n.compare(&two) {
        Ordering::Less => return Ok(false),
        Ordering::Equal => return Ok(true),
        Ordering::Greater => {}
    }
    if n.compare(&three) == Ordering::Equal {
        return Ok(true);
    }
    if n.0[0] & 1 == 0 {
        return Ok(false);
    }

    for prime in SMALL_PRIMES {
        let prime_value = BigUint::from_u64(prime);
        if n.mod_small(prime) == 0 {
            return Ok(n.compare(&prime_value) == Ordering::Equal);
        }
    }

    let (d, s) = decompose_n_minus_one(n)?;
    let (n_minus_one, borrow) = sub_raw(n, &BigUint::one());
    if borrow {
        return Err(DhError::ArithmeticFailed);
    }
    let (n_minus_two, borrow) = sub_raw(n, &BigUint::from_u64(2));
    if borrow {
        return Err(DhError::ArithmeticFailed);
    }
    let context = Montgomery::new(n)?;
    let one_mont = context.r_mod.clone();
    let n_minus_one_mont = context.to_mont(&n_minus_one)?;

    for _ in 0..limits.miller_rabin_rounds {
        let base = random_base(n, &n_minus_two, random, limits.max_base_attempts)?;
        let mut x = context.mod_pow_mont(&base, &d)?;
        if x.compare(&one_mont) == Ordering::Equal
            || x.compare(&n_minus_one_mont) == Ordering::Equal
        {
            continue;
        }
        let mut passed = false;
        for _ in 1..s {
            x = mont_mul(&x, &x, &context.modulus, context.n_prime)?;
            if x.compare(&n_minus_one_mont) == Ordering::Equal {
                passed = true;
                break;
            }
            if x.compare(&one_mont) == Ordering::Equal {
                return Ok(false);
            }
        }
        if !passed {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    use alloc::vec::Vec;
    use sha2::{Digest, Sha256};

    const OFFICIAL: &[u8; 768] = include_bytes!("../tests/fixtures/dh-official.bin");

    fn nibble(byte: u8) -> u8 {
        match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            b'A'..=b'F' => byte - b'A' + 10,
            _ => panic!("invalid test hex"),
        }
    }

    fn hex(input: &str) -> Vec<u8> {
        assert_eq!(input.len() % 2, 0);
        input
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| (nibble(pair[0]) << 4) | nibble(pair[1]))
            .collect()
    }

    struct SequenceRandom {
        next: u64,
        calls: usize,
    }

    impl SequenceRandom {
        fn new(next: u64) -> Self {
            Self { next, calls: 0 }
        }
    }

    impl RandomSource for SequenceRandom {
        fn fill_bytes(&mut self, output: &mut [u8]) -> Result<(), RandomSourceError> {
            self.calls += 1;
            output.fill(0);
            for (index, byte) in output.iter_mut().rev().take(8).enumerate() {
                *byte = (self.next >> (index * 8)) as u8;
            }
            self.next = self.next.wrapping_add(1);
            Ok(())
        }
    }

    struct FailingRandom;

    impl RandomSource for FailingRandom {
        fn fill_bytes(&mut self, _output: &mut [u8]) -> Result<(), RandomSourceError> {
            Err(RandomSourceError)
        }
    }

    fn official_params() -> DhParams {
        DhParams::new(&OFFICIAL[..DH_MODULUS_BYTES], 3).unwrap()
    }

    fn official_p() -> BigUint {
        BigUint::from_be_bytes(&OFFICIAL[..DH_MODULUS_BYTES]).unwrap()
    }

    const SHARED_OFFICIAL: &[u8; 12 * DH_MODULUS_BYTES] =
        include_bytes!("../tests/fixtures/dh-shared-official.bin");

    fn shared_value(index: usize) -> &'static [u8; DH_MODULUS_BYTES] {
        SHARED_OFFICIAL[index * DH_MODULUS_BYTES..(index + 1) * DH_MODULUS_BYTES]
            .try_into()
            .unwrap()
    }

    fn shared_params() -> ValidatedDhParams {
        ValidatedDhParams {
            p: *shared_value(0),
            g: 2,
        }
    }

    #[test]
    fn fixture_and_fixed_limb_arithmetic() -> Result<(), DhError> {
        assert_eq!(OFFICIAL.len(), 3 * DH_MODULUS_BYTES);
        let expected_hash = hex("2fe8345ed85fb70cbee0bed0d4080b39889d833aef09c700e6093dd7f406bdd3");
        assert_eq!(
            Sha256::digest(OFFICIAL.as_slice()).as_slice(),
            expected_hash.as_slice()
        );

        let p = official_p();
        assert_eq!(p.bit_len(), DH_BITS);
        assert_eq!(p.to_be_bytes().as_slice(), &OFFICIAL[..DH_MODULUS_BYTES]);

        let modulus = BigUint::from_u64(23);
        let context = Montgomery::new(&modulus)?;
        assert_eq!(context.r_mod.0[0], 4);
        assert_eq!(context.r2.0[0], 16);
        assert_eq!(context.n_prime, 3_208_129_404_123_400_281);
        let base = BigUint::from_u64(5);
        let exponent = BigUint::from_u64(13);
        let result = context.mod_pow_normal(&base, &exponent)?;
        assert_eq!(result.0[0], 21); // 5^13 mod 23

        let left = context.to_mont(&BigUint::from_u64(5))?;
        let right = context.to_mont(&BigUint::from_u64(7))?;
        assert_eq!(left.0[0], 20);
        assert_eq!(right.0[0], 5);
        let product = mont_mul(&left, &right, &modulus, context.n_prime)?;
        assert_eq!(product.0[0], 2);
        let normal = context.to_normal(&product)?;
        assert_eq!(normal.0[0], 12); // 5 * 7 mod 23 = 35 mod 23

        // Cross several window nibbles and compare with independent u64 pow.
        for exponent in 0..=255_u64 {
            let mut expected = 1_u64;
            let mut factor = 5_u64;
            let mut remaining = exponent;
            while remaining != 0 {
                if remaining & 1 != 0 {
                    expected = expected * factor % 23;
                }
                factor = factor * factor % 23;
                remaining >>= 1;
            }
            let actual =
                context.mod_pow_normal(&BigUint::from_u64(5), &BigUint::from_u64(exponent))?;
            assert_eq!(actual, BigUint::from_u64(expected), "exponent {exponent}");
        }
        Ok(())
    }

    #[test]
    fn generator_rules_cover_every_official_case() {
        for (g, p) in [
            (2, 1031),
            (3, 1001),
            (4, 1009),
            (5, 1001),
            (6, 1027),
            (7, 1011),
        ] {
            assert_eq!(validate_generator(g, &BigUint::from_u64(p)), Ok(()));
        }
        for (g, p) in [(2, 1033), (3, 1003), (5, 1003), (6, 1029), (7, 1015)] {
            assert_eq!(
                validate_generator(g, &BigUint::from_u64(p)),
                Err(DhError::GeneratorResidue)
            );
        }
        for g in [0, 1, 8, u32::MAX] {
            assert_eq!(
                validate_generator(g, &BigUint::from_u64(1009)),
                Err(DhError::InvalidGenerator)
            );
        }
        assert_eq!(
            validate_generator(4, &BigUint::from_u64(5)),
            Err(DhError::InvalidGenerator)
        );
    }

    #[test]
    fn public_range_is_strict_at_both_boundaries() -> Result<(), DhError> {
        let p = official_p();
        let one = BigUint::one();
        let mut safety_min = BigUint::zero();
        safety_min.0[DH_PUBLIC_SAFETY_BITS / 64] = 1;
        let (safety_max, borrow) = sub_raw(&p, &safety_min);
        assert!(!borrow);
        let (min_plus_one, carry) = add_raw(&safety_min, &one);
        assert_eq!(carry, 0);
        let (max_minus_one, borrow) = sub_raw(&safety_max, &one);
        assert!(!borrow);
        let (p_minus_one, borrow) = sub_raw(&p, &one);
        assert!(!borrow);

        for value in [&min_plus_one, &max_minus_one] {
            assert_eq!(validate_public_range(&p, value), Ok(()));
        }
        let zero = BigUint::zero();
        for value in [&zero, &one, &safety_min, &safety_max, &p_minus_one] {
            assert_eq!(
                validate_public_range(&p, value),
                Err(DhError::InvalidPublicValue)
            );
        }

        let client = parse_public_value(&OFFICIAL[DH_MODULUS_BYTES..2 * DH_MODULUS_BYTES])?;
        let server = parse_public_value(&OFFICIAL[2 * DH_MODULUS_BYTES..])?;
        assert_eq!(validate_public_range(&p, &client), Ok(()));
        assert_eq!(validate_public_range(&p, &server), Ok(()));
        assert!(matches!(
            parse_public_value(&[]),
            Err(DhError::InvalidPublicValue)
        ));
        assert!(matches!(
            parse_public_value(&[0_u8; DH_MODULUS_BYTES + 1]),
            Err(DhError::InvalidPublicValue)
        ));
        Ok(())
    }

    #[test]
    fn small_safe_primes_and_composites_exercise_miller_rabin() -> Result<(), DhError> {
        for prime in [563_u64, 587, 719] {
            let p = BigUint::from_u64(prime);
            let q = half_minus_one(&p)?;
            let mut p_random = SequenceRandom::new(2);
            let mut q_random = SequenceRandom::new(2);
            assert!(is_probable_prime(
                &p,
                &mut p_random,
                DhValidationLimits::default()
            )?);
            assert!(is_probable_prime(
                &q,
                &mut q_random,
                DhValidationLimits::default()
            )?);
        }

        // Both factors are above the small-prime table, so this composite
        // must be rejected by Miller–Rabin rather than trial division.
        let composite = BigUint::from_u64(563 * 587);
        let mut random = SequenceRandom::new(2);
        assert!(!is_probable_prime(
            &composite,
            &mut random,
            DhValidationLimits::default()
        )?);

        for value in [0_u64, 1, 4, 15, 527] {
            let n = BigUint::from_u64(value);
            let mut random = SequenceRandom::new(2);
            assert!(!is_probable_prime(
                &n,
                &mut random,
                DhValidationLimits::default()
            )?);
        }

        // 13 is prime but is not a safe prime because its Sophie Germain
        // cofactor is 6. Keep that distinction explicit in the tests.
        let unsafe_prime = BigUint::from_u64(13);
        let mut random = SequenceRandom::new(2);
        assert!(is_probable_prime(
            &unsafe_prime,
            &mut random,
            DhValidationLimits::default()
        )?);
        let cofactor = half_minus_one(&unsafe_prime)?;
        assert!(!is_probable_prime(
            &cofactor,
            &mut random,
            DhValidationLimits::default()
        )?);
        Ok(())
    }

    #[test]
    fn random_failures_limits_and_redaction_fail_closed() -> Result<(), DhError> {
        let n = BigUint::from_u64(563);
        let mut failing = FailingRandom;
        assert_eq!(
            is_probable_prime(&n, &mut failing, DhValidationLimits::default()),
            Err(DhError::RandomSourceFailed)
        );
        let mut zero = SequenceRandom::new(0);
        assert_eq!(
            is_probable_prime(&n, &mut zero, DhValidationLimits::new(40, 2)),
            Err(DhError::BaseExhausted)
        );
        for limits in [
            DhValidationLimits::new(39, 256),
            DhValidationLimits::new(65, 256),
            DhValidationLimits::new(40, 0),
            DhValidationLimits::new(40, 257),
        ] {
            assert_eq!(validate_limits(limits), Err(DhError::InvalidLimits));
        }

        let params = official_params();
        let debug = format!("{params:?}");
        assert!(!debug.contains("c71caeb9"));
        assert!(debug.contains("<redacted>"));
        assert!(matches!(
            DhParams::new(&[0_u8; DH_MODULUS_BYTES - 1], 3),
            Err(DhError::InvalidPrimeLength)
        ));
        assert!(matches!(
            DhParams::new(&[0_u8; DH_MODULUS_BYTES], 3),
            Err(DhError::InvalidPrimeLength)
        ));
        let mut even = [0_u8; DH_MODULUS_BYTES];
        even[0] = 0x80;
        assert!(matches!(
            DhParams::new(&even, 3),
            Err(DhError::InvalidPrime)
        ));
        assert!(matches!(
            DhParams::new(&OFFICIAL[..DH_MODULUS_BYTES], 1),
            Err(DhError::InvalidGenerator)
        ));
        Ok(())
    }

    #[test]
    fn cache_retention_is_bounded_and_upgrades_rounds() -> Result<(), DhError> {
        let mut cache = DhValidationCache::new();
        let mut validated_values = Vec::new();
        for index in 0..DH_CACHE_CAPACITY {
            let mut p = [0_u8; DH_MODULUS_BYTES];
            p[0] = 0x80;
            p[1] = index as u8;
            p[DH_MODULUS_BYTES - 1] = 1;
            let validated = ValidatedDhParams { p, g: 3 };
            cache.retain(&validated, MILLER_RABIN_ROUNDS)?;
            validated_values.push(validated);
        }
        assert_eq!(cache.len(), DH_CACHE_CAPACITY);

        let mut extra_p = [0_u8; DH_MODULUS_BYTES];
        extra_p[0] = 0x80;
        extra_p[1] = u8::MAX;
        extra_p[DH_MODULUS_BYTES - 1] = 1;
        let extra = ValidatedDhParams { p: extra_p, g: 4 };
        cache.retain(&extra, MILLER_RABIN_ROUNDS)?;
        assert_eq!(cache.len(), DH_CACHE_CAPACITY);
        assert!(
            !cache
                .entries
                .iter()
                .any(|entry| entry.matches_validated(&extra))
        );

        let first = &validated_values[0];
        cache.entries[0].miller_rabin_rounds = MILLER_RABIN_ROUNDS;
        cache.retain(first, MAX_MILLER_RABIN_ROUNDS)?;
        assert_eq!(
            cache.entries[0].miller_rabin_rounds,
            MAX_MILLER_RABIN_ROUNDS
        );
        cache.retain(first, MILLER_RABIN_ROUNDS)?;
        assert_eq!(
            cache.entries[0].miller_rabin_rounds,
            MAX_MILLER_RABIN_ROUNDS
        );
        Ok(())
    }

    #[test]
    fn official_safe_prime_cache_and_public_values() -> Result<(), DhError> {
        let params = official_params();
        let mut cache = DhValidationCache::new();
        let mut random = SequenceRandom::new(2);
        let validated = cache.validate(&params, &mut random)?;
        // Forty distinct bases for p and forty for (p - 1) / 2.
        assert_eq!(random.calls, 2 * usize::from(MILLER_RABIN_ROUNDS));
        assert_eq!(cache.len(), 1);
        assert!(cache.contains(&params));
        validated.validate_public_pair(
            &OFFICIAL[DH_MODULUS_BYTES..2 * DH_MODULUS_BYTES],
            &OFFICIAL[2 * DH_MODULUS_BYTES..],
        )?;

        // A cache hit must not need another random source call.
        let mut failing = FailingRandom;
        let cached = cache.validate(&params, &mut failing)?;
        assert_eq!(cached.p(), params.p());
        assert_eq!(cached.g(), 3);

        // A cached 40-round result is not a hit for a 64-round request.
        assert!(matches!(
            cache.validate_with_limits(
                &params,
                &mut failing,
                DhValidationLimits::new(MAX_MILLER_RABIN_ROUNDS, MAX_BASE_ATTEMPTS),
            ),
            Err(DhError::RandomSourceFailed)
        ));
        assert_eq!(cache.entries[0].miller_rabin_rounds, MILLER_RABIN_ROUNDS);

        let other_generator = DhParams::new(&OFFICIAL[..DH_MODULUS_BYTES], 4)?;
        assert!(!cache.contains(&other_generator));
        let mut changed = [0_u8; DH_MODULUS_BYTES];
        changed.copy_from_slice(&OFFICIAL[..DH_MODULUS_BYTES]);
        changed[10] ^= 1;
        let other_prime = DhParams::new(&changed, 3)?;
        assert!(!cache.contains(&other_prime));
        cache.clear();
        assert!(cache.is_empty());

        // Independent full-width oracle: Fermat for the official prime.
        // For odd p, 2^(p-2) is the inverse of 2, not one; use p-1.
        let p = official_p();
        let context = Montgomery::new(&p)?;
        assert_eq!(context.r_mod.0[0], 17_177_616_406_121_821_093);
        assert_eq!(context.r_mod.0[31], 4_099_209_447_888_271_099);
        assert_eq!(context.r2.0[0], 7_684_742_501_675_953_542);
        assert_eq!(context.r2.0[31], 4_192_836_979_247_231_999);
        assert_eq!(context.to_normal(&context.r_mod)?, BigUint::one());
        assert_eq!(context.to_normal(&context.r2)?, context.r_mod);
        assert_eq!(context.to_mont(&BigUint::one())?, context.r_mod);
        let base_mont = context.to_mont(&BigUint::from_u64(2))?;
        assert_eq!(base_mont.0[0], 15_908_488_738_534_090_570);
        assert_eq!(base_mont.0[31], 8_198_418_895_776_542_198);
        let round_trip = context.to_normal(&base_mont)?;
        assert_eq!(round_trip.0[0], 2);
        assert!(round_trip.0[1..].iter().all(|limb| *limb == 0));
        let public = BigUint::from_be_bytes(&OFFICIAL[DH_MODULUS_BYTES..2 * DH_MODULUS_BYTES])?;
        assert_eq!(context.to_normal(&context.to_mont(&public)?)?, public);
        let small = context.mod_pow_normal(&BigUint::from_u64(2), &BigUint::from_u64(13))?;
        assert_eq!(small.0[0], 8192);
        let exponent = sub_raw(&p, &BigUint::from_u64(1)).0;
        let result = context.mod_pow_normal(&BigUint::from_u64(2), &exponent)?;
        assert_eq!(result.0[0], 1);
        assert!(result.0[1..].iter().all(|limb| *limb == 0));
        Ok(())
    }

    #[test]
    fn constant_time_schedule_matches_public_oracle() -> Result<(), DhError> {
        for modulus in [23_u64, 563] {
            let context = Montgomery::new(&BigUint::from_u64(modulus))?;
            for exponent in [0_u64, 1, 2, 13, 255, 256] {
                let base = BigUint::from_u64(5);
                let exponent = BigUint::from_u64(exponent);
                let expected = context.mod_pow_normal(&base, &exponent)?;
                let actual = context.to_normal_ct(&context.mod_pow_mont_ct(&base, &exponent)?)?;
                assert_eq!(actual, expected, "modulus {modulus} exponent {exponent:?}");
            }
            let modulus_value = BigUint::from_u64(modulus);
            let (_, valid) = mont_mul_ct(
                &modulus_value,
                &BigUint::one(),
                &modulus_value,
                context.n_prime,
            );
            assert!(!valid);
            assert!(matches!(
                context.to_normal_ct(&modulus_value),
                Err(DhError::ArithmeticFailed)
            ));
        }
        Ok(())
    }

    #[test]
    fn shared_secret_and_auth_key_metadata_match_independent_vectors() -> Result<(), DhError> {
        assert_eq!(SHARED_OFFICIAL.len(), 12 * DH_MODULUS_BYTES);
        assert_eq!(
            Sha256::digest(SHARED_OFFICIAL.as_slice()).as_slice(),
            hex("EB439E04E80032A7CD9062C19FABF21ABCDA0B1C2BE89343A8AE958AE2584A39").as_slice()
        );
        let params = shared_params();

        // gotd TestGAB's fixed b: server-side g_a^b mod p.
        let server = params.derive_shared_secret(shared_value(1), shared_value(2))?;
        assert_eq!(server.as_bytes(), shared_value(4));
        assert_eq!(
            server.auth_key_id().as_slice(),
            hex("91094CE16EE2EE73").as_slice()
        );
        assert_eq!(
            server.auth_key_aux_hash().as_slice(),
            hex("02E23EBC3A797CF0").as_slice()
        );
        let record_key = server.to_record_auth_key().unwrap();
        assert_eq!(record_key.id(), server.auth_key_id());
        let rendered = format!("{server:?}");
        assert!(rendered.contains("REDACTED"));
        assert!(!rendered.contains("AB96E207"));

        // Independent client exponent a and public g_b = 2^b mod p. The
        // client-side g_b^a and server-side (2^a)^b derivations must agree.
        let client = params.derive_shared_secret(shared_value(3), shared_value(5))?;
        assert_eq!(client.as_bytes(), shared_value(7));
        let client_server = params.derive_shared_secret(shared_value(6), shared_value(2))?;
        assert_eq!(client_server.as_bytes(), shared_value(7));

        // The second gotd deterministic vector covers another full-width
        // exponent and shared-secret value.
        let random = params.derive_shared_secret(shared_value(1), shared_value(8))?;
        assert_eq!(random.as_bytes(), shared_value(9));

        // Deterministic full-width regression: the shared value starts with
        // 0x00, but its wire representation must retain all 256 bytes.
        let leading = params.derive_shared_secret(shared_value(1), shared_value(10))?;
        assert_eq!(leading.as_bytes(), shared_value(11));
        assert_eq!(leading.as_bytes()[0], 0);
        assert_eq!(leading.as_bytes().len(), DH_MODULUS_BYTES);
        Ok(())
    }

    #[test]
    fn secret_exponent_and_degenerate_values_fail_closed() -> Result<(), DhError> {
        let params = shared_params();
        let zero = [0_u8; DH_MODULUS_BYTES];
        assert!(matches!(
            params.derive_shared_secret(shared_value(1), &zero),
            Err(DhError::InvalidSecretExponent)
        ));
        let mut one = [0_u8; DH_MODULUS_BYTES];
        one[DH_MODULUS_BYTES - 1] = 1;
        assert!(matches!(
            params.derive_shared_secret(shared_value(1), &one),
            Err(DhError::InvalidSecretExponent)
        ));
        // A full-width exponent greater than p-1 remains valid input. For
        // this peer, p-1 produces the degenerate shared value 1 and is thus
        // rejected at the shared-value gate rather than by exponent parsing.
        let mut p_minus_one = *shared_value(0);
        p_minus_one[DH_MODULUS_BYTES - 1] -= 1;
        assert!(matches!(
            params.derive_shared_secret(shared_value(1), &p_minus_one),
            Err(DhError::InvalidSharedSecret)
        ));
        assert!(matches!(
            params.derive_shared_secret(&[0_u8; DH_MODULUS_BYTES], shared_value(2)),
            Err(DhError::InvalidPublicValue)
        ));

        let p = official_p();
        assert!(matches!(
            validate_shared_secret(&p, &BigUint::zero()),
            Err(DhError::InvalidSharedSecret)
        ));
        assert!(matches!(
            validate_shared_secret(&p, &BigUint::one()),
            Err(DhError::InvalidSharedSecret)
        ));
        let (p_minus_one, borrow) = sub_raw(&p, &BigUint::one());
        assert!(!borrow);
        assert!(matches!(
            validate_shared_secret(&p, &p_minus_one),
            Err(DhError::InvalidSharedSecret)
        ));
        Ok(())
    }
}
