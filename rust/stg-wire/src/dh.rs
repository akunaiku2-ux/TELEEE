#![forbid(unsafe_code)]

//! Bounded DH parameter and public-value validation for BAB 8.3.
//!
//! This module is Sans-I/O and `no_std + alloc`. It validates a 2048-bit
//! safe-prime modulus, the Telegram generator/residue rules, and strict public
//! value ranges. Primality uses small trial division followed by at least 40
//! Miller–Rabin rounds with bases sampled from an injected `RandomSource`.
//! No socket, OS RNG, private exponent, DH exponentiation, or live operation is
//! implemented here.

extern crate alloc;

use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt;

use zeroize::Zeroize;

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
}

impl Drop for Montgomery {
    fn drop(&mut self) {
        self.modulus.zeroize();
        self.n_prime.zeroize();
        self.r_mod.zeroize();
        self.r2.zeroize();
    }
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
}
