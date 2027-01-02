#![forbid(unsafe_code)]

//! Telegram SRP password proof primitives.
//!
//! This module is Sans-I/O and `no_std`. It implements the gotd-compatible
//! `PH1 -> PBKDF2-HMAC-SHA512 -> PH2` password derivation and the client proof
//! for a server-supplied 2048-bit modulus and public value. Callers must obtain
//! `ValidatedDhParams` through the DH safe-prime validation path. No socket,
//! OS random source, durable credential store, or live Test DC operation is
//! performed here.
//!
//! The explicit-exponent entry point is deterministic for mock servers and
//! reference vectors. Production callers should use [`client_proof`] with a
//! CSPRNG-backed [`RandomSource`]. Secret intermediates are zeroized on drop;
//! this is source-level hygiene, not a claim of compiler/CPU constant-time
//! verification.

extern crate alloc;

use core::fmt;

use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256, Sha512};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use crate::dh::{DH_MODULUS_BYTES, DhError, ValidatedDhParams, mod_add_fixed, mod_mul_fixed};
use crate::record::{RandomSource, RandomSourceError};

pub const SRP_HASH_BYTES: usize = 32;
pub const SRP_PBKDF2_BYTES: usize = 64;
pub const SRP_PBKDF2_ITERATIONS: u32 = 100_000;
pub const MAX_PASSWORD_BYTES: usize = 1_024;
pub const MAX_SALT_BYTES: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SrpError {
    Dh(DhError),
    RandomSourceFailed,
    InvalidInputLength,
    InvalidServerValue,
    InvalidScramblingParameter,
    InvalidSecretExponent,
    HmacInitializationFailed,
}

impl fmt::Display for SrpError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Dh(error) => return write!(formatter, "SRP parameter/arithmetic error: {error}"),
            Self::RandomSourceFailed => "injected SRP random source failed",
            Self::InvalidInputLength => "SRP password or salt exceeds its local bound",
            Self::InvalidServerValue => "SRP server public value is malformed or out of range",
            Self::InvalidScramblingParameter => "SRP scrambling parameter must be nonzero",
            Self::InvalidSecretExponent => "SRP secret exponent must be nonzero",
            Self::HmacInitializationFailed => "SRP HMAC initialization failed",
        };
        formatter.write_str(text)
    }
}

impl From<DhError> for SrpError {
    fn from(error: DhError) -> Self {
        Self::Dh(error)
    }
}

impl From<RandomSourceError> for SrpError {
    fn from(_: RandomSourceError) -> Self {
        Self::RandomSourceFailed
    }
}

/// A client SRP proof. `a` is the fixed-width, left-zero-padded `g^a mod p`
/// value and `m1` is the 32-byte Telegram proof digest.
#[derive(Clone, Eq, PartialEq)]
pub struct SrpAnswer {
    a: [u8; DH_MODULUS_BYTES],
    m1: [u8; SRP_HASH_BYTES],
}

impl SrpAnswer {
    pub const fn a(&self) -> &[u8; DH_MODULUS_BYTES] {
        &self.a
    }

    pub const fn m1(&self) -> &[u8; SRP_HASH_BYTES] {
        &self.m1
    }

    pub fn into_parts(self) -> ([u8; DH_MODULUS_BYTES], [u8; SRP_HASH_BYTES]) {
        (self.a, self.m1)
    }
}

impl fmt::Debug for SrpAnswer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SrpAnswer(REDACTED)")
    }
}

fn sha256(parts: &[&[u8]]) -> [u8; SRP_HASH_BYTES] {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part);
    }
    let digest = hasher.finalize();
    let mut output = [0_u8; SRP_HASH_BYTES];
    output.copy_from_slice(digest.as_slice());
    output
}

fn salt_hash(data: &[u8], salt: &[u8]) -> [u8; SRP_HASH_BYTES] {
    sha256(&[salt, data, salt])
}

fn hmac_sha512(key: &[u8], parts: &[&[u8]]) -> Result<[u8; SRP_PBKDF2_BYTES], SrpError> {
    let mut mac = <Hmac<Sha512> as KeyInit>::new_from_slice(key)
        .map_err(|_| SrpError::HmacInitializationFailed)?;
    for part in parts {
        mac.update(part);
    }
    let digest = mac.finalize().into_bytes();
    let mut output = [0_u8; SRP_PBKDF2_BYTES];
    output.copy_from_slice(digest.as_slice());
    Ok(output)
}

/// PBKDF2 with HMAC-SHA512 and exactly one 64-byte output block. Keeping the
/// block count at one makes the iteration schedule explicit and bounded.
fn pbkdf2_sha512(
    password: &[u8],
    salt: &[u8],
) -> Result<Zeroizing<[u8; SRP_PBKDF2_BYTES]>, SrpError> {
    let block_index = 1_u32.to_be_bytes();
    let mut u = Zeroizing::new(hmac_sha512(password, &[salt, &block_index])?);
    let mut result = Zeroizing::new([0_u8; SRP_PBKDF2_BYTES]);
    result[..].copy_from_slice(&u[..]);
    for _ in 1..SRP_PBKDF2_ITERATIONS {
        u = Zeroizing::new(hmac_sha512(password, &[&u[..]])?);
        for (output, next) in result.iter_mut().zip(u.iter()) {
            *output ^= *next;
        }
    }
    Ok(result)
}

fn left_pad(input: &[u8]) -> Result<[u8; DH_MODULUS_BYTES], SrpError> {
    if input.is_empty() || input.len() > DH_MODULUS_BYTES {
        return Err(SrpError::InvalidServerValue);
    }
    let mut output = [0_u8; DH_MODULUS_BYTES];
    output[DH_MODULUS_BYTES - input.len()..].copy_from_slice(input);
    Ok(output)
}

fn generator_bytes(generator: u32) -> [u8; DH_MODULUS_BYTES] {
    let mut output = [0_u8; DH_MODULUS_BYTES];
    output[DH_MODULUS_BYTES - 4..].copy_from_slice(&generator.to_be_bytes());
    output
}

fn is_zero(bytes: &[u8]) -> bool {
    bytes.iter().all(|byte| *byte == 0)
}

fn zero_mask(bytes: &[u8]) -> u8 {
    let mut accumulator = 0_u8;
    for byte in bytes {
        accumulator |= *byte;
    }
    0_u8.wrapping_sub(accumulator.ct_eq(&0).unwrap_u8())
}

fn validate_scrambling_parameter(value: &[u8; SRP_HASH_BYTES]) -> Result<(), SrpError> {
    if is_zero(value) {
        Err(SrpError::InvalidScramblingParameter)
    } else {
        Ok(())
    }
}

fn validate_inputs(
    password: &[u8],
    salt1: &[u8],
    salt2: &[u8],
    server_b: &[u8],
    exponent: &[u8; DH_MODULUS_BYTES],
) -> Result<(), SrpError> {
    if password.len() > MAX_PASSWORD_BYTES
        || salt1.len() > MAX_SALT_BYTES
        || salt2.len() > MAX_SALT_BYTES
    {
        return Err(SrpError::InvalidInputLength);
    }
    if is_zero(exponent) {
        return Err(SrpError::InvalidSecretExponent);
    }
    if server_b.is_empty() || server_b.len() > DH_MODULUS_BYTES {
        return Err(SrpError::InvalidServerValue);
    }
    Ok(())
}

/// Computes a deterministic client proof using a caller-supplied 2048-bit
/// secret exponent. The exponent is borrowed and is not modified or zeroized
/// by this function. A nonzero exponent of one is accepted so the official
/// gotd vector can be replayed exactly; production randomness must be
/// cryptographically secure.
pub fn client_proof_with_exponent(
    params: &ValidatedDhParams,
    password: &[u8],
    salt1: &[u8],
    salt2: &[u8],
    server_b: &[u8],
    exponent: &[u8; DH_MODULUS_BYTES],
) -> Result<SrpAnswer, SrpError> {
    validate_inputs(password, salt1, salt2, server_b, exponent)?;
    let arithmetic = crate::dh::ModArithmetic::new(params.p())?;
    let server_b = left_pad(server_b)?;
    arithmetic
        .validate_public(&server_b)
        .map_err(|_| SrpError::InvalidServerValue)?;

    let generator = generator_bytes(params.g());
    let modulus = params.p();

    // A = g^a mod p.
    let a = arithmetic.pow(&generator, exponent)?;

    // u = H(A | B), with both public values in canonical 256-byte form.
    let u = sha256(&[&a[..], &server_b[..]]);
    validate_scrambling_parameter(&u)?;

    // PH1, PBKDF2-HMAC-SHA512(PH1, salt1, 100000), then PH2.
    let inner = Zeroizing::new(salt_hash(password, salt1));
    let ph1 = Zeroizing::new(salt_hash(&inner[..], salt2));
    let derived = pbkdf2_sha512(&ph1[..], salt1)?;
    let ph2 = Zeroizing::new(salt_hash(&derived[..], salt2));
    let mut x = Zeroizing::new([0_u8; DH_MODULUS_BYTES]);
    x[DH_MODULUS_BYTES - SRP_HASH_BYTES..].copy_from_slice(&ph2[..]);

    // v = g^x mod p and k = H(P | g), both using canonical big-endian bytes.
    let v = Zeroizing::new(arithmetic.pow(&generator, &x[..])?);
    let k = sha256(&[modulus, &generator[..]]);
    let kv = Zeroizing::new(arithmetic.mul(&k, &v[..])?);
    let t = Zeroizing::new(arithmetic.sub(&server_b, &kv[..])?);

    // S = (B - k*v)^(a + u*x) mod p. Exponent reduction modulo p-1 is
    // equivalent for the nonzero exponent required above. If B-k*v is zero,
    // mask the 0^0 result when reduction makes the exponent zero: the original
    // exponent is positive, so the correct result is zero rather than one.
    let exponent_modulus = arithmetic.modulus_minus_one();
    let ux = Zeroizing::new(mod_mul_fixed(&u, &ph2[..], &exponent_modulus)?);
    let reduced_exponent = Zeroizing::new(mod_add_fixed(exponent, &ux[..], &exponent_modulus)?);
    let mut sa = Zeroizing::new(arithmetic.pow(&t[..], &reduced_exponent[..])?);
    let degenerate_zero = zero_mask(&t[..]) & zero_mask(&reduced_exponent[..]);
    for byte in sa.iter_mut() {
        *byte &= !degenerate_zero;
    }

    let ka = sha256(&[&sa[..]]);
    let hp = sha256(&[&modulus[..]]);
    let hg = sha256(&[&generator[..]]);
    let mut xor_hp_hg = [0_u8; SRP_HASH_BYTES];
    for (output, (left, right)) in xor_hp_hg.iter_mut().zip(hp.iter().zip(hg.iter())) {
        *output = *left ^ *right;
    }
    let h_salt1 = sha256(&[salt1]);
    let h_salt2 = sha256(&[salt2]);
    let m1 = sha256(&[
        &xor_hp_hg[..],
        &h_salt1[..],
        &h_salt2[..],
        &a[..],
        &server_b[..],
        &ka[..],
    ]);

    Ok(SrpAnswer { a, m1 })
}

/// Generates a fresh 2048-bit exponent from the injected CSPRNG adapter and
/// computes the client proof. The adapter must provide cryptographically
/// secure random bytes; deterministic adapters are only for tests/mock servers.
pub fn client_proof<R: RandomSource + ?Sized>(
    params: &ValidatedDhParams,
    password: &[u8],
    salt1: &[u8],
    salt2: &[u8],
    server_b: &[u8],
    random: &mut R,
) -> Result<SrpAnswer, SrpError> {
    let mut exponent = Zeroizing::new([0_u8; DH_MODULUS_BYTES]);
    random.fill_bytes(&mut exponent[..])?;
    client_proof_with_exponent(params, password, salt1, salt2, server_b, &*exponent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    use alloc::vec::Vec;

    const OFFICIAL: &[u8; 1_118] = include_bytes!("../tests/fixtures/srp-official.bin");

    struct SequenceRandom {
        next: u64,
    }

    impl SequenceRandom {
        fn new(next: u64) -> Self {
            Self { next }
        }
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

    struct FailingRandom;

    impl RandomSource for FailingRandom {
        fn fill_bytes(&mut self, _output: &mut [u8]) -> Result<(), RandomSourceError> {
            Err(RandomSourceError)
        }
    }

    fn hex(input: &str) -> Vec<u8> {
        assert_eq!(input.len() % 2, 0);
        input
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| {
                let nibble = |byte: u8| match byte {
                    b'0'..=b'9' => byte - b'0',
                    b'a'..=b'f' => byte - b'a' + 10,
                    b'A'..=b'F' => byte - b'A' + 10,
                    _ => panic!("invalid test hex"),
                };
                (nibble(pair[0]) << 4) | nibble(pair[1])
            })
            .collect()
    }

    fn official_params() -> Result<ValidatedDhParams, SrpError> {
        let params = crate::dh::DhParams::new(&OFFICIAL[62..318], 3)?;
        let mut random = SequenceRandom::new(2);
        Ok(params.validate(&mut random)?)
    }

    #[test]
    fn official_gotd_vector_matches_a_and_m1() -> Result<(), SrpError> {
        assert_eq!(
            sha256(&[&OFFICIAL[..]]).as_slice(),
            hex("6601DE65C7C3243E198C9BF2BAD90D867A3886E83AA6E46A6D9B531358BA4AE9").as_slice()
        );
        let params = official_params()?;
        let exponent: &[u8; DH_MODULUS_BYTES] = OFFICIAL[574..830].try_into().unwrap();
        let expected_a: &[u8; DH_MODULUS_BYTES] = OFFICIAL[830..1_086].try_into().unwrap();
        let expected_m1: &[u8; SRP_HASH_BYTES] = OFFICIAL[1_086..1_118].try_into().unwrap();
        let answer = client_proof_with_exponent(
            &params,
            &OFFICIAL[0..6],
            &OFFICIAL[6..46],
            &OFFICIAL[46..62],
            &OFFICIAL[318..574],
            exponent,
        )?;
        assert_eq!(answer.a(), expected_a);
        assert_eq!(answer.m1(), expected_m1);
        assert_eq!(
            answer.m1().as_slice(),
            hex("999DF906BDA2C6CBB52F503406EBA2D0D0503ACE0CC302C38F13EE5010AD4051").as_slice()
        );
        Ok(())
    }

    #[test]
    fn invalid_inputs_and_random_fail_closed() -> Result<(), SrpError> {
        let params = official_params()?;
        let exponent = [0_u8; DH_MODULUS_BYTES];
        assert_eq!(
            client_proof_with_exponent(
                &params,
                b"password",
                b"salt1",
                b"salt2",
                &[1_u8; DH_MODULUS_BYTES],
                &exponent,
            ),
            Err(SrpError::InvalidSecretExponent)
        );
        let mut one = [0_u8; DH_MODULUS_BYTES];
        one[DH_MODULUS_BYTES - 1] = 1;
        assert_eq!(
            client_proof_with_exponent(
                &params,
                b"password",
                b"salt1",
                b"salt2",
                &[0_u8; DH_MODULUS_BYTES],
                &one,
            ),
            Err(SrpError::InvalidServerValue)
        );
        assert_eq!(
            client_proof_with_exponent(
                &params,
                b"password",
                b"salt1",
                b"salt2",
                &[1_u8; DH_MODULUS_BYTES + 1],
                &one,
            ),
            Err(SrpError::InvalidServerValue)
        );
        assert_eq!(
            validate_scrambling_parameter(&[0_u8; SRP_HASH_BYTES]),
            Err(SrpError::InvalidScramblingParameter)
        );
        assert_eq!(
            client_proof(
                &params,
                b"password",
                b"salt1",
                b"salt2",
                &[1_u8; 256],
                &mut FailingRandom
            ),
            Err(SrpError::RandomSourceFailed)
        );
        Ok(())
    }

    #[test]
    fn answer_debug_is_redacted() -> Result<(), SrpError> {
        let params = official_params()?;
        let exponent: &[u8; DH_MODULUS_BYTES] = OFFICIAL[574..830].try_into().unwrap();
        let answer = client_proof_with_exponent(
            &params,
            &OFFICIAL[0..6],
            &OFFICIAL[6..46],
            &OFFICIAL[46..62],
            &OFFICIAL[318..574],
            exponent,
        )?;
        let debug = format!("{answer:?}");
        assert!(debug.contains("REDACTED"));
        assert!(!debug.contains("123123"));
        Ok(())
    }
}
