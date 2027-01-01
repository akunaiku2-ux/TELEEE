#![forbid(unsafe_code)]

//! Network configuration primitives and the explicit-rustls G0 spike.
//!
//! No socket is opened by this crate yet. The client configuration uses the
//! ring provider and compiled-in Mozilla roots directly; it never installs or
//! invokes a platform certificate verifier.

use std::sync::Arc;

pub mod dc;
pub mod migration;
pub use dc::{DcWireError, DcWireId};

/// Offset used by the pinned gotd Test DC key-exchange and Obfuscated2 paths.
pub const TEST_DC_OFFSET: i32 = 10_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DcId {
    logical: i32,
    test: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DcError {
    InvalidDataCenter,
}

impl DcId {
    pub fn production(dc: u8) -> Result<Self, DcError> {
        if !(1..=5).contains(&dc) {
            return Err(DcError::InvalidDataCenter);
        }
        Ok(Self {
            logical: i32::from(dc),
            test: false,
        })
    }

    /// Test DCs retain their logical DC ID; the test flag is carried separately.
    pub fn test(dc: u8) -> Result<Self, DcError> {
        if !(1..=5).contains(&dc) {
            return Err(DcError::InvalidDataCenter);
        }
        Ok(Self {
            logical: i32::from(dc),
            test: true,
        })
    }

    /// Returns the logical DC ID, never an encoded transport/key-exchange ID.
    pub const fn get(self) -> i32 {
        self.logical
    }

    pub const fn is_test(self) -> bool {
        self.test
    }

    /// gotd's MTProto connection options use DC + 10000 for every Test DC key
    /// exchange. Keep this separate from the logical ID used for account scope.
    /// Media-only/negative wire IDs are handled separately by `dc::DcWireId`.
    pub const fn key_exchange_id(self) -> i32 {
        if self.test {
            TEST_DC_OFFSET + self.logical
        } else {
            self.logical
        }
    }

    /// Obfuscated2 adds the test offset only when the transport is obfuscated.
    /// Plain test connections and production connections use the logical ID.
    pub const fn obfuscated_handshake_id(self, obfuscated: bool) -> i32 {
        if self.test && obfuscated {
            TEST_DC_OFFSET + self.logical
        } else {
            self.logical
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum NetError {
    #[error("rustls could not configure the requested protocol versions")]
    Tls(#[from] rustls::Error),
    #[error("the compiled-in root store is empty")]
    EmptyRoots,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TlsReport {
    pub root_count: usize,
    pub explicit_provider: bool,
    pub platform_verifier_used: bool,
}

fn roots() -> rustls::RootCertStore {
    rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned())
}

fn config_with_roots(roots: rustls::RootCertStore) -> Result<rustls::ClientConfig, NetError> {
    if roots.roots.is_empty() {
        return Err(NetError::EmptyRoots);
    }
    let provider = rustls::crypto::ring::default_provider();
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(config)
}

/// Builds the production TLS configuration without ambient trust or provider discovery.
pub fn client_config() -> Result<rustls::ClientConfig, NetError> {
    config_with_roots(roots())
}

/// Non-networked check used to force rustls/ring and roots into Android link tests.
pub fn diagnostic_self_check() -> Result<TlsReport, NetError> {
    let roots = roots();
    let root_count = roots.roots.len();
    let _config = config_with_roots(roots)?;
    Ok(TlsReport {
        root_count,
        explicit_provider: true,
        platform_verifier_used: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_and_production_dc_ids_cannot_mix() -> Result<(), DcError> {
        let production = DcId::production(2)?;
        let test = DcId::test(2)?;
        assert_eq!(production.get(), 2);
        assert_eq!(test.get(), 2);
        assert!(!production.is_test());
        assert!(test.is_test());
        assert_eq!(test.key_exchange_id(), 10_002);
        assert_eq!(test.obfuscated_handshake_id(true), 10_002);
        assert_eq!(test.obfuscated_handshake_id(false), 2);
        assert_eq!(production.key_exchange_id(), 2);
        assert_eq!(production.obfuscated_handshake_id(true), 2);
        assert_eq!(DcId::production(0), Err(DcError::InvalidDataCenter));
        Ok(())
    }

    #[test]
    fn explicit_tls_configuration_builds() -> Result<(), NetError> {
        let report = diagnostic_self_check()?;
        assert!(report.root_count > 0);
        assert!(report.explicit_provider);
        assert!(!report.platform_verifier_used);
        let _config = client_config()?;
        Ok(())
    }
}
