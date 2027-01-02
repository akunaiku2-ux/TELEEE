#![forbid(unsafe_code)]

//! Bounded Pollard-rho/Brent factorization for the authorization-key `pq`.
//!
//! The input is an unsigned 64-bit modulus. A successful result contains two
//! distinct prime factors in `p < q` order and proves `p * q == pq` with
//! 128-bit arithmetic. The implementation is deterministic: callers may use the
//! default seed schedule or provide an explicit seed. It performs no RNG, socket,
//! allocation, RSA, DH, or live network operation.
//!
//! The iteration and seed limits are local anti-DoS bounds, not Telegram protocol
//! constants. The fixed small-divisor pass and the deterministic 64-bit
//! Miller-Rabin check are separate bounded validation work. This module does not
//! perform the later DH safe-prime check, which requires its own 40-round policy.

extern crate alloc;

use core::fmt;

use zeroize::Zeroize;

/// Maximum Brent polynomial evaluations for one seed. This is a local resource
/// bound, not a Telegram server limit.
pub const MAX_ITERATIONS_PER_SEED: u32 = 1_000_000;
/// Maximum deterministic fallback seeds. This is also a local resource bound.
pub const MAX_SEED_ATTEMPTS: u8 = 8;

const BRENT_BATCH: u64 = 128;
const TRIAL_DIVISION_LIMIT: u64 = 255;
const SEED_DOMAIN: u64 = 0xd1b5_4a32_d192_ed03;
const SEED_STEP: u64 = 0x9e37_79b9_7f4a_7c15;
const MIX_MULTIPLIER_1: u64 = 0xbf58_476d_1ce4_e5b9;
const MIX_MULTIPLIER_2: u64 = 0x94d0_49bb_1331_11eb;
const SMALL_PRIMES: [u64; 12] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];
// These bases are deterministic for every unsigned 64-bit integer. They are
// used only for pq factor validation, not for the later DH safe-prime gate.
const MILLER_RABIN_BASES: [u64; 7] = [2, 325, 9375, 28178, 450775, 9780504, 1795265022];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PqError {
    InvalidLimits,
    InvalidModulus,
    NotSemiprime,
    InvalidFactorization,
    IterationLimit,
    SeedExhausted,
}

impl fmt::Display for PqError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::InvalidLimits => "factorization limits must be nonzero and within local bounds",
            Self::InvalidModulus => {
                "pq must be an odd integer of at least 15 for distinct odd prime factors"
            }
            Self::NotSemiprime => "pq is not a product of two distinct prime factors",
            Self::InvalidFactorization => "factorization returned an invalid factor",
            Self::IterationLimit => "factorization exhausted its Brent iteration budget",
            Self::SeedExhausted => "factorization exhausted its deterministic seed budget",
        };
        formatter.write_str(text)
    }
}

/// Caller-configurable, hard-capped factorization work limits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FactorizationLimits {
    max_iterations: u32,
    max_seeds: u8,
}

impl FactorizationLimits {
    pub const fn new(max_iterations: u32, max_seeds: u8) -> Self {
        Self {
            max_iterations,
            max_seeds,
        }
    }

    pub const fn max_iterations(self) -> u32 {
        self.max_iterations
    }

    pub const fn max_seeds(self) -> u8 {
        self.max_seeds
    }
}

impl Default for FactorizationLimits {
    fn default() -> Self {
        Self::new(MAX_ITERATIONS_PER_SEED, MAX_SEED_ATTEMPTS)
    }
}

/// Validated factors of one authorization-key modulus.
///
/// The fields are private so callers cannot construct a value that violates the
/// `p < q`, primality, or product invariants. Debug output redacts all numeric
/// factor material while retaining non-sensitive work metadata. The stored
/// values are zeroized on drop; getters return copies that callers must dispose
/// of separately if they retain them.
#[derive(Eq, PartialEq)]
pub struct PqFactors {
    pq: u64,
    p: u64,
    q: u64,
    iterations: u64,
    attempts: u8,
}

impl PqFactors {
    pub const fn pq(&self) -> u64 {
        self.pq
    }

    pub const fn p(&self) -> u64 {
        self.p
    }

    pub const fn q(&self) -> u64 {
        self.q
    }

    /// Returns the validated original modulus. It is stored rather than
    /// recomputed so this getter cannot overflow or hide a product mismatch.
    pub const fn product(&self) -> u64 {
        self.pq
    }

    /// Total Brent polynomial evaluations across all attempted seeds.
    pub const fn iterations(&self) -> u64 {
        self.iterations
    }

    /// Number of deterministic seeds used, including the successful seed.
    pub const fn attempts(&self) -> u8 {
        self.attempts
    }
}

impl fmt::Debug for PqFactors {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PqFactors")
            .field("pq", &"<redacted>")
            .field("p", &"<redacted>")
            .field("q", &"<redacted>")
            .field("iterations", &self.iterations)
            .field("attempts", &self.attempts)
            .finish()
    }
}

impl Drop for PqFactors {
    fn drop(&mut self) {
        self.pq.zeroize();
        self.p.zeroize();
        self.q.zeroize();
    }
}

/// Factors `pq` with the deterministic default seed schedule.
pub fn factor_pq(pq: u64, limits: FactorizationLimits) -> Result<PqFactors, PqError> {
    factor_pq_with_seed(pq, 0, limits)
}

/// Factors `pq` using an explicit initial seed and deterministic fallback seeds.
///
/// The seed is test/reproducibility input, not a claim of CSPRNG quality. A
/// production handshake may supply a caller-generated CSPRNG seed. Every seed
/// uses the same hard iteration cap, and all seeds are bounded by `limits`.
pub fn factor_pq_with_seed(
    pq: u64,
    seed: u64,
    limits: FactorizationLimits,
) -> Result<PqFactors, PqError> {
    validate_limits(limits)?;
    validate_modulus(pq)?;
    if is_prime(pq) {
        return Err(PqError::NotSemiprime);
    }

    // The smallest divisor found by this fixed ascending pass is prime. A
    // composite cofactor is rejected by make_factors rather than recursively
    // accepting a non-semiprime input.
    if let Some(factor) = small_factor(pq) {
        return make_factors(pq, factor, 0, 1);
    }

    let mut total_iterations = 0_u64;
    let mut hit_iteration_limit = false;
    for attempt in 0..limits.max_seeds {
        let (c, y) = attempt_parameters(pq, seed, u64::from(attempt));
        let outcome = brent_attempt(pq, c, y, limits.max_iterations);
        total_iterations = total_iterations
            .checked_add(outcome.iterations)
            .ok_or(PqError::IterationLimit)?;
        if let Some(factor) = outcome.factor {
            return make_factors(pq, factor, total_iterations, attempt + 1);
        }
        hit_iteration_limit |= outcome.hit_iteration_limit;
    }

    if hit_iteration_limit {
        Err(PqError::IterationLimit)
    } else {
        Err(PqError::SeedExhausted)
    }
}

fn validate_limits(limits: FactorizationLimits) -> Result<(), PqError> {
    if limits.max_iterations == 0
        || limits.max_iterations > MAX_ITERATIONS_PER_SEED
        || limits.max_seeds == 0
        || limits.max_seeds > MAX_SEED_ATTEMPTS
    {
        return Err(PqError::InvalidLimits);
    }
    Ok(())
}

fn validate_modulus(pq: u64) -> Result<(), PqError> {
    // Telegram's pq is the product of two different odd primes. The smallest
    // such product is 3 * 5 = 15; even and smaller values fail before rho.
    if pq < 15 || pq % 2 == 0 {
        return Err(PqError::InvalidModulus);
    }
    Ok(())
}

fn small_factor(pq: u64) -> Option<u64> {
    let mut divisor = 3_u64;
    while divisor <= TRIAL_DIVISION_LIMIT {
        if pq % divisor == 0 {
            return Some(divisor);
        }
        divisor += 2;
    }
    None
}

fn make_factors(pq: u64, factor: u64, iterations: u64, attempts: u8) -> Result<PqFactors, PqError> {
    if factor <= 1 || factor >= pq || pq % factor != 0 {
        return Err(PqError::InvalidFactorization);
    }
    let other = pq / factor;
    let (p, q) = if factor < other {
        (factor, other)
    } else {
        (other, factor)
    };
    if p <= 1 || q <= 1 || p >= q || u128::from(p) * u128::from(q) != u128::from(pq) {
        return Err(PqError::NotSemiprime);
    }
    if !is_prime(p) || !is_prime(q) {
        return Err(PqError::NotSemiprime);
    }
    Ok(PqFactors {
        pq,
        p,
        q,
        iterations,
        attempts,
    })
}

struct AttemptOutcome {
    factor: Option<u64>,
    iterations: u64,
    hit_iteration_limit: bool,
}

/// One Brent attempt. The fallback from `ys` handles a batch whose accumulated
/// product has gcd `n`; all polynomial evaluations share the same hard cap.
fn brent_attempt(modulus: u64, c: u64, mut y: u64, max_iterations: u32) -> AttemptOutcome {
    let limit = u64::from(max_iterations);
    let mut g = 1_u64;
    let mut r = 1_u64;
    let mut x = 0_u64;
    let mut ys = y;
    let mut iterations = 0_u64;

    while g == 1 {
        if iterations >= limit {
            return AttemptOutcome {
                factor: None,
                iterations,
                hit_iteration_limit: true,
            };
        }
        x = y;
        for _ in 0..r {
            if iterations >= limit {
                return AttemptOutcome {
                    factor: None,
                    iterations,
                    hit_iteration_limit: true,
                };
            }
            y = polynomial(y, c, modulus);
            iterations += 1;
        }

        let mut k = 0_u64;
        while k < r && g == 1 {
            if iterations >= limit {
                return AttemptOutcome {
                    factor: None,
                    iterations,
                    hit_iteration_limit: true,
                };
            }
            ys = y;
            let block = core::cmp::min(BRENT_BATCH, r - k);
            let mut product = 1_u64;
            for _ in 0..block {
                if iterations >= limit {
                    return AttemptOutcome {
                        factor: None,
                        iterations,
                        hit_iteration_limit: true,
                    };
                }
                y = polynomial(y, c, modulus);
                iterations += 1;
                product = mul_mod(product, x.abs_diff(y), modulus);
            }
            g = gcd(product, modulus);
            k += block;
        }
        if g != 1 {
            break;
        }
        r = r.saturating_mul(2).min(limit);
    }

    if g == modulus {
        loop {
            if iterations >= limit {
                return AttemptOutcome {
                    factor: None,
                    iterations,
                    hit_iteration_limit: true,
                };
            }
            ys = polynomial(ys, c, modulus);
            iterations += 1;
            g = gcd(x.abs_diff(ys), modulus);
            if g > 1 {
                break;
            }
        }
    }

    AttemptOutcome {
        factor: if g > 1 && g < modulus { Some(g) } else { None },
        iterations,
        hit_iteration_limit: false,
    }
}

fn polynomial(value: u64, c: u64, modulus: u64) -> u64 {
    // For value,c < modulus <= u64::MAX, value^2 + c is below 2^128:
    // (2^64-2)^2 + (2^64-2) < 2^128. Thus this is the full-range anti-overflow
    // path, including moduli above i64::MAX.
    let next = u128::from(value) * u128::from(value) + u128::from(c);
    (next % u128::from(modulus)) as u64
}

fn mul_mod(a: u64, b: u64, modulus: u64) -> u64 {
    // Both operands are reduced below modulus, so their product fits u128 for
    // every unsigned 64-bit modulus.
    ((u128::from(a) * u128::from(b)) % u128::from(modulus)) as u64
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}

fn mod_pow(mut base: u64, mut exponent: u64, modulus: u64) -> u64 {
    let mut result = 1_u64 % modulus;
    base %= modulus;
    while exponent != 0 {
        if exponent & 1 == 1 {
            result = mul_mod(result, base, modulus);
        }
        exponent >>= 1;
        if exponent != 0 {
            base = mul_mod(base, base, modulus);
        }
    }
    result
}

/// Deterministic Miller-Rabin for the complete u64 domain. This is deliberately
/// separate from the later DH safe-prime requirement of 40 random rounds.
fn is_prime(value: u64) -> bool {
    if value < 2 {
        return false;
    }
    for prime in SMALL_PRIMES {
        if value % prime == 0 {
            return value == prime;
        }
    }

    let mut d = value - 1;
    let mut s = 0_u32;
    while d & 1 == 0 {
        d >>= 1;
        s += 1;
    }

    for base in MILLER_RABIN_BASES {
        let base = base % value;
        if base == 0 {
            continue;
        }
        let mut x = mod_pow(base, d, value);
        if x == 1 || x == value - 1 {
            continue;
        }
        let mut reached_minus_one = false;
        for _ in 1..s {
            x = mul_mod(x, x, value);
            if x == value - 1 {
                reached_minus_one = true;
                break;
            }
        }
        if !reached_minus_one {
            return false;
        }
    }
    true
}

fn next_random(state: &mut u64) -> u64 {
    *state = state.wrapping_add(SEED_STEP);
    let mut value = *state;
    value = (value ^ (value >> 30)).wrapping_mul(MIX_MULTIPLIER_1);
    value = (value ^ (value >> 27)).wrapping_mul(MIX_MULTIPLIER_2);
    value ^ (value >> 31)
}

fn attempt_parameters(pq: u64, seed: u64, attempt: u64) -> (u64, u64) {
    let mut state = seed ^ pq ^ SEED_DOMAIN ^ attempt.wrapping_mul(SEED_STEP);
    let first = next_random(&mut state);
    let second = next_random(&mut state);
    // pq >= 15 makes both ranges nonempty. c is in 1..pq and y is in 2..pq-1.
    (1 + first % (pq - 1), 2 + second % (pq - 3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;

    const OFFICIAL_PQ: u64 = 0x17ed_4894_1a08_f981;
    const OFFICIAL_P: u64 = 0x494c_553b;
    const OFFICIAL_Q: u64 = 0x5391_1073;
    const LARGE_P: u64 = 4_294_967_279;
    const LARGE_Q: u64 = 4_294_967_291;
    const LARGE_PQ: u64 = 18_446_743_979_220_271_189;

    #[test]
    fn official_telegram_vector_matches_independent_factors() {
        let factors = factor_pq_with_seed(OFFICIAL_PQ, 0, FactorizationLimits::default()).unwrap();
        assert_eq!(factors.p(), OFFICIAL_P);
        assert_eq!(factors.q(), OFFICIAL_Q);
        assert_eq!(factors.product(), OFFICIAL_PQ);
        assert_eq!(
            u128::from(factors.p()) * u128::from(factors.q()),
            u128::from(OFFICIAL_PQ)
        );
        assert!(factors.p() < factors.q());
        assert!(factors.iterations() > 0);
    }

    #[test]
    fn small_and_large_semiprimes_are_validated() {
        for (pq, p, q) in [
            (15, 3, 5),
            (378_221, 613, 617),
            (LARGE_PQ, LARGE_P, LARGE_Q),
        ] {
            let factors = factor_pq(pq, FactorizationLimits::default()).unwrap();
            assert_eq!(factors.p(), p);
            assert_eq!(factors.q(), q);
            assert_eq!(factors.product(), pq);
            assert_eq!(u128::from(p) * u128::from(q), u128::from(pq));
            assert!(is_prime(p));
            assert!(is_prime(q));
        }
        assert!(LARGE_PQ > i64::MAX as u64);
    }

    #[test]
    fn repeated_calls_are_deterministic() {
        let limits = FactorizationLimits::default();
        let first = factor_pq_with_seed(OFFICIAL_PQ, 0x1234_5678_9abc_def0, limits).unwrap();
        let second = factor_pq_with_seed(OFFICIAL_PQ, 0x1234_5678_9abc_def0, limits).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn fallback_seed_is_used_and_iteration_budget_is_enforced() {
        // Independent Python model: seed zero misses this budget, while seed
        // one finds the official factors after 15,614 further evaluations.
        let factors =
            factor_pq_with_seed(OFFICIAL_PQ, 0, FactorizationLimits::new(16_384, 2)).unwrap();
        assert_eq!(factors.p(), OFFICIAL_P);
        assert_eq!(factors.q(), OFFICIAL_Q);
        assert_eq!(factors.attempts(), 2);
        assert!(matches!(
            factor_pq_with_seed(OFFICIAL_PQ, 0, FactorizationLimits::new(16_384, 1)),
            Err(PqError::IterationLimit)
        ));
    }

    #[test]
    fn invalid_moduli_non_semiprimes_and_limits_fail_closed() {
        for pq in [0, 1, 2, 4, 6, 9, 14] {
            assert!(matches!(
                factor_pq(pq, FactorizationLimits::default()),
                Err(PqError::InvalidModulus)
            ));
        }
        for pq in [17, 25, 27, 105] {
            assert!(matches!(
                factor_pq(pq, FactorizationLimits::default()),
                Err(PqError::NotSemiprime)
            ));
        }
        for limits in [
            FactorizationLimits::new(0, 1),
            FactorizationLimits::new(1, 0),
            FactorizationLimits::new(MAX_ITERATIONS_PER_SEED + 1, 1),
            FactorizationLimits::new(1, MAX_SEED_ATTEMPTS + 1),
        ] {
            assert!(matches!(factor_pq(15, limits), Err(PqError::InvalidLimits)));
        }
    }

    #[test]
    fn full_u64_modular_arithmetic_does_not_overflow() {
        let modulus = u64::MAX;
        assert_eq!(mul_mod(modulus - 1, modulus - 1, modulus), 1);
        assert_eq!(mul_mod(modulus - 2, modulus - 2, modulus), 4);
        assert_eq!(polynomial(modulus - 1, modulus - 1, modulus), 0);
        assert_eq!(gcd(0, modulus), modulus);
    }

    #[test]
    fn debug_output_redacts_factor_material() {
        let factors = factor_pq(15, FactorizationLimits::default()).unwrap();
        let rendered = format!("{factors:?}");
        assert!(rendered.contains("redacted"));
        assert!(!rendered.contains(&format!("{}", factors.p())));
        assert!(!rendered.contains(&format!("{}", factors.q())));
    }
}
