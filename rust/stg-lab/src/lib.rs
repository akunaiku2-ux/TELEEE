#![forbid(unsafe_code)]

//! Protocol Lab diagnostics and experiment state.
//!
//! No experiment in this crate opens a socket. Live Test DC operations remain
//! explicit `NotImplemented` results until their protocol implementations exist.

extern crate alloc;

mod pending;
mod session;

pub use pending::{LabPendingRequestStore, MAX_LAB_PENDING_REQUESTS};
pub use session::{LabSessionStore, MAX_LAB_SESSIONS};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExperimentStatus {
    Planned,
    Isolated,
    Passed,
    Failed,
    Blocked,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Experiment {
    name: alloc::string::String,
    status: ExperimentStatus,
    requires_test_dc: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum LabError {
    #[error("invalid experiment name")]
    InvalidExperimentName,
    #[error("duplicate experiment")]
    DuplicateExperiment,
    #[error("experiment not found")]
    ExperimentNotFound,
    #[error("invalid experiment transition")]
    InvalidTransition,
    #[error("PQC diagnostic failed")]
    PqcFailed,
    #[error("TLS diagnostic failed")]
    TlsFailed,
    #[error("operation is not implemented: {operation} (target {target_wave})")]
    NotImplemented {
        operation: &'static str,
        target_wave: &'static str,
    },
}

impl Experiment {
    pub fn new(
        name: impl Into<alloc::string::String>,
        requires_test_dc: bool,
    ) -> Result<Self, LabError> {
        let name = name.into();
        if name.is_empty() || name.len() > 128 {
            return Err(LabError::InvalidExperimentName);
        }
        Ok(Self {
            name,
            status: ExperimentStatus::Planned,
            requires_test_dc,
        })
    }

    pub fn transition(&mut self, next: ExperimentStatus) -> Result<(), LabError> {
        use ExperimentStatus::{Blocked, Failed, Isolated, Passed};
        let valid = matches!(
            (self.status, next),
            (_, Blocked) | (_, Failed) | (ExperimentStatus::Planned, Isolated) | (Isolated, Passed)
        );
        if valid {
            self.status = next;
            Ok(())
        } else {
            Err(LabError::InvalidTransition)
        }
    }

    pub const fn requires_test_dc(&self) -> bool {
        self.requires_test_dc
    }

    pub const fn status(&self) -> ExperimentStatus {
        self.status
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LabReport {
    pub pqc: bool,
    pub tls: bool,
    pub live_test_dc: bool,
}

pub fn pqc_self_check() -> Result<stg_pqc::PqcReport, LabError> {
    stg_pqc::diagnostic_self_check().map_err(|_| LabError::PqcFailed)
}

pub fn tls_self_check() -> Result<stg_net::TlsReport, LabError> {
    stg_net::diagnostic_self_check().map_err(|_| LabError::TlsFailed)
}

pub fn diagnostic_self_check() -> Result<LabReport, LabError> {
    let pqc = pqc_self_check()?;
    let tls = tls_self_check()?;
    Ok(LabReport {
        pqc: pqc.ml_kem_768 && pqc.ml_dsa_65 && pqc.x25519,
        tls: tls.explicit_provider && !tls.platform_verifier_used && tls.root_count > 0,
        live_test_dc: false,
    })
}

/// Live probes are intentionally unavailable in G0; no network request is sent.
pub fn live_test_dc_probe(operation: &'static str) -> Result<(), LabError> {
    Err(LabError::NotImplemented {
        operation,
        target_wave: "G1",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_experiment_requires_isolated_transition() -> Result<(), LabError> {
        let mut experiment = Experiment::new("test-dc-handshake", true)?;
        assert_eq!(
            experiment.transition(ExperimentStatus::Passed),
            Err(LabError::InvalidTransition)
        );
        experiment.transition(ExperimentStatus::Isolated)?;
        experiment.transition(ExperimentStatus::Passed)?;
        assert!(experiment.requires_test_dc());
        Ok(())
    }

    #[test]
    fn diagnostics_do_not_claim_live_exchange() -> Result<(), LabError> {
        let report = diagnostic_self_check()?;
        assert!(report.pqc && report.tls);
        assert!(!report.live_test_dc);
        assert_eq!(
            live_test_dc_probe("handshake"),
            Err(LabError::NotImplemented {
                operation: "handshake",
                target_wave: "G1",
            })
        );
        Ok(())
    }
}
