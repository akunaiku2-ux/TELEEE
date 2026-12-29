#![no_std]
#![forbid(unsafe_code)]

//! Hybrid post-quantum building blocks and a deterministic G0 diagnostic.
//!
//! The diagnostic uses fixed test seeds and deterministic encapsulation. It is
//! not a key-management implementation and never emits key material. Production
//! key generation must use a fallible CSPRNG adapter in G2.

use core::fmt;
use ml_dsa::{MlDsa65, Signer, SigningKey, Verifier};
use ml_kem::{Decapsulate, MlKem768};
use subtle::ConstantTimeEq;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::Zeroize;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PqcError {
    SharedSecretMismatch,
    NonContributorySharedSecret,
    SignatureFailed,
    SignatureVerificationFailed,
}

impl fmt::Display for PqcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::SharedSecretMismatch => "hybrid shared-secret round trip failed",
            Self::NonContributorySharedSecret => "X25519 shared secret is non-contributory",
            Self::SignatureFailed => "ML-DSA signing failed",
            Self::SignatureVerificationFailed => "ML-DSA verification failed",
        };
        f.write_str(text)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PqcReport {
    pub ml_kem_768: bool,
    pub ml_dsa_65: bool,
    pub x25519: bool,
    pub deterministic_test_only: bool,
}

/// Runs non-networked primitive checks used by the G0 Android link spike.
pub fn diagnostic_self_check() -> Result<PqcReport, PqcError> {
    // Fixed all-zero seeds are intentional test inputs, not production keys.
    // Zeroize the byte copies after constructing the deterministic test keys.
    let mut kem_seed_bytes = [0_u8; 64];
    let kem_seed = ml_kem::Seed::from(kem_seed_bytes);
    let decapsulation_key = ml_kem::DecapsulationKey::<MlKem768>::from_seed(kem_seed);
    kem_seed_bytes.zeroize();
    let encapsulation_key = decapsulation_key.encapsulation_key();
    let message: ml_kem::B32 = Default::default();
    let (ciphertext, sent) = encapsulation_key.encapsulate_deterministic(&message);
    let received = decapsulation_key.decapsulate(&ciphertext);
    let sent_bytes = sent.as_slice();
    let received_bytes = received.as_slice();
    let kem_ok = bool::from(sent_bytes.ct_eq(received_bytes));
    if !kem_ok {
        return Err(PqcError::SharedSecretMismatch);
    }

    let mut dsa_seed_bytes = [0_u8; 32];
    let dsa_seed = ml_dsa::Seed::from(dsa_seed_bytes);
    let signing_key = SigningKey::<MlDsa65>::from_seed(&dsa_seed);
    dsa_seed_bytes.zeroize();
    let message = b"stg-g0-diagnostic";
    let signature = signing_key
        .try_sign(message)
        .map_err(|_| PqcError::SignatureFailed)?;
    // With `alloc`, ml-dsa 0.1.3 exposes the precomputed verifying key through
    // AsRef rather than the old Keypair::verifying_key method.
    let verifying_key = signing_key.as_ref();
    verifying_key
        .verify(message, &signature)
        .map_err(|_| PqcError::SignatureVerificationFailed)?;

    let alice = StaticSecret::from([7_u8; 32]);
    let bob = StaticSecret::from([11_u8; 32]);
    let alice_public = PublicKey::from(&alice);
    let bob_public = PublicKey::from(&bob);
    let alice_shared = alice.diffie_hellman(&bob_public);
    let bob_shared = bob.diffie_hellman(&alice_public);
    if !alice_shared.was_contributory() || !bob_shared.was_contributory() {
        return Err(PqcError::NonContributorySharedSecret);
    }
    let x25519_ok = bool::from(
        alice_shared
            .as_bytes()
            .as_slice()
            .ct_eq(bob_shared.as_bytes().as_slice()),
    );
    if !x25519_ok {
        return Err(PqcError::SharedSecretMismatch);
    }

    Ok(PqcReport {
        ml_kem_768: true,
        ml_dsa_65: true,
        x25519: true,
        deterministic_test_only: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_diagnostic_passes() -> Result<(), PqcError> {
        let report = diagnostic_self_check()?;
        assert!(report.ml_kem_768);
        assert!(report.ml_dsa_65);
        assert!(report.x25519);
        assert!(report.deterministic_test_only);
        Ok(())
    }

    #[test]
    fn diagnostic_is_reproducible() -> Result<(), PqcError> {
        assert_eq!(diagnostic_self_check()?, diagnostic_self_check()?);
        Ok(())
    }
}
