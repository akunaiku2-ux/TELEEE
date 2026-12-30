#![forbid(unsafe_code)]

use std::fmt;
use std::process::ExitCode;

use stg_core::{CoreError, Engine};
use stg_lab::LabError;

#[derive(Debug)]
enum ProbeError {
    Core(CoreError),
    Lab(LabError),
    NotImplemented {
        operation: &'static str,
        target_wave: &'static str,
    },
    InvalidArgument(&'static str),
    DiagnosticFailed(&'static str),
}

impl fmt::Display for ProbeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Core(error) => write!(f, "core error: {error}"),
            Self::Lab(error) => write!(f, "lab error: {error}"),
            Self::NotImplemented {
                operation,
                target_wave,
            } => write!(f, "not implemented: {operation} (target {target_wave})"),
            Self::InvalidArgument(message) => f.write_str(message),
            Self::DiagnosticFailed(message) => f.write_str(message),
        }
    }
}

impl From<CoreError> for ProbeError {
    fn from(error: CoreError) -> Self {
        Self::Core(error)
    }
}

impl From<LabError> for ProbeError {
    fn from(error: LabError) -> Self {
        Self::Lab(error)
    }
}

fn self_check() -> Result<(), ProbeError> {
    let mut engine = Engine::new();
    engine.initialize()?;
    let report = engine.self_check()?;
    if !(report.storage && report.pqc && report.tls) {
        return Err(ProbeError::DiagnosticFailed(
            "one or more local diagnostics failed",
        ));
    }
    println!("storage=ok pqc=ok tls=ok live_test_dc=not-run");
    Ok(())
}

fn pqc_bench() -> Result<(), ProbeError> {
    let report = stg_lab::pqc_self_check()?;
    if !(report.ml_kem_768 && report.ml_dsa_65 && report.x25519) {
        return Err(ProbeError::DiagnosticFailed("PQC diagnostic failed"));
    }
    println!("pqc=ok deterministic_test_only=true benchmark=not-run");
    Ok(())
}

fn live_test_dc(operation: &'static str) -> Result<(), ProbeError> {
    if !matches!(std::env::var("STG_TEST_DC_ONLY").as_deref(), Ok("1")) {
        return Err(ProbeError::InvalidArgument(
            "live probes require STG_TEST_DC_ONLY=1",
        ));
    }
    Err(ProbeError::NotImplemented {
        operation,
        target_wave: "G1",
    })
}

fn run() -> Result<(), ProbeError> {
    let mut arguments = std::env::args();
    let _program = arguments.next();
    let operation = match arguments.next() {
        Some(operation) => operation,
        None => "self-check".to_owned(),
    };
    if arguments.next().is_some() {
        return Err(ProbeError::InvalidArgument("usage: stg-probe [OPERATION]"));
    }
    match operation.as_str() {
        "self-check" => self_check(),
        "pqc-bench" => pqc_bench(),
        "handshake-testdc" => live_test_dc("live Test DC handshake"),
        "config-testdc" => live_test_dc("live Test DC config"),
        "login-smoke-testdc" => live_test_dc("live Test DC login smoke"),
        _ => Err(ProbeError::InvalidArgument("unknown probe operation")),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
