#![deny(unsafe_op_in_unsafe_fn)]

//! UniFFI 0.32.2 boundary for Android arm64-v8a.
//!
//! Business rules remain in `stg-core`. This crate only maps types/errors,
//! owns the engine handle, and contains the panic/unwind boundary. The pinned
//! UniFFI macros emit the small C ABI surface; ADR-0008 records that exception.
//! No handwritten unsafe operation is introduced here.

use core::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};

use stg_core::{
    Authenticated as CoreAuthenticated, ConnectionStatus as CoreConnectionStatus,
    ConnectionSubstate as CoreConnectionSubstate, CoreError, Engine, EngineState, ErrorCode,
    ErrorInfo, LoginChallenge as CoreLoginChallenge, LoginOutcome as CoreLoginOutcome,
    QrChallenge as CoreQrChallenge, SelfCheckReport, VersionInfo,
};
use zeroize::Zeroizing;

/// Stable error metadata exposed as an owned UniFFI record. Backend error
/// strings are deliberately not copied into this record.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct FfiErrorInfo {
    pub code: String,
    pub retry: String,
    pub action: String,
}

impl FfiErrorInfo {
    fn internal() -> Self {
        Self {
            code: ErrorCode::Internal.as_str().to_owned(),
            retry: "conditional".to_owned(),
            action: "report_redacted_diagnostic".to_owned(),
        }
    }
}

impl From<ErrorInfo> for FfiErrorInfo {
    fn from(info: ErrorInfo) -> Self {
        Self {
            code: info.code.as_str().to_owned(),
            retry: info.retry.to_owned(),
            action: info.action.to_owned(),
        }
    }
}

/// Opaque phone-login challenge. UI passes `id` unchanged to the continuation
/// methods and must not interpret or log it.
#[derive(Clone, Eq, PartialEq, uniffi::Record)]
pub struct LoginChallenge {
    pub id: String,
}

impl fmt::Debug for LoginChallenge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LoginChallenge(REDACTED)")
    }
}

/// Result of verifying a login code.
#[derive(Clone, Eq, PartialEq, uniffi::Enum)]
pub enum LoginOutcome {
    PasswordRequired,
    Authenticated { account_ref: String },
}

impl fmt::Debug for LoginOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PasswordRequired => f.write_str("PasswordRequired"),
            Self::Authenticated { .. } => f.write_str("Authenticated(REDACTED)"),
        }
    }
}

/// Successful password-login result, mapped by UI to the authenticated variant.
#[derive(Clone, Eq, PartialEq, uniffi::Record)]
pub struct Authenticated {
    pub account_ref: String,
}

impl fmt::Debug for Authenticated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Authenticated(REDACTED)")
    }
}

/// QR challenge with a relative lifetime for the UI countdown.
#[derive(Clone, Eq, PartialEq, uniffi::Record)]
pub struct QrChallenge {
    pub login_url: String,
    pub expires_in_seconds: u32,
}

impl fmt::Debug for QrChallenge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("QrChallenge(REDACTED)")
    }
}

impl From<CoreLoginChallenge> for LoginChallenge {
    fn from(value: CoreLoginChallenge) -> Self {
        Self { id: value.id }
    }
}

impl From<CoreLoginOutcome> for LoginOutcome {
    fn from(value: CoreLoginOutcome) -> Self {
        match value {
            CoreLoginOutcome::PasswordRequired => Self::PasswordRequired,
            CoreLoginOutcome::Authenticated { account_ref } => Self::Authenticated { account_ref },
        }
    }
}

impl From<CoreAuthenticated> for Authenticated {
    fn from(value: CoreAuthenticated) -> Self {
        Self {
            account_ref: value.account_ref,
        }
    }
}

impl From<CoreQrChallenge> for QrChallenge {
    fn from(value: CoreQrChallenge) -> Self {
        Self {
            login_url: value.login_url,
            expires_in_seconds: value.expires_in_seconds,
        }
    }
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum StgError {
    #[error("network error")]
    Network { info: FfiErrorInfo },
    #[error("rate limited for {seconds} seconds")]
    RateLimit { seconds: u64, info: FfiErrorInfo },
    #[error("authentication required")]
    Authentication { info: FfiErrorInfo },
    #[error("permission denied")]
    Permission { info: FfiErrorInfo },
    #[error("record not found")]
    NotFound { info: FfiErrorInfo },
    #[error("conflicting state")]
    Conflict { info: FfiErrorInfo },
    #[error("integrity verification failed")]
    Integrity { info: FfiErrorInfo },
    #[error("cryptographic operation failed")]
    Crypto { info: FfiErrorInfo },
    #[error("storage is full")]
    StorageFull { info: FfiErrorInfo },
    #[error("database error")]
    Database { info: FfiErrorInfo },
    #[error("safe read-only mode")]
    ReadOnly { info: FfiErrorInfo },
    #[error("operation cancelled")]
    Cancelled { info: FfiErrorInfo },
    #[error("invalid argument")]
    InvalidArgument { info: FfiErrorInfo },
    #[error("unsupported operation")]
    Unsupported { info: FfiErrorInfo },
    #[error("operation is not implemented: {operation} (target {target_wave})")]
    NotImplemented {
        operation: String,
        target_wave: String,
        info: FfiErrorInfo,
    },
    #[error("invalid engine state")]
    InvalidState { info: FfiErrorInfo },
    #[error("internal FFI error")]
    Internal { info: FfiErrorInfo },
}

impl StgError {
    /// Returns the stable metadata carried by this error.
    pub fn info(&self) -> &FfiErrorInfo {
        match self {
            Self::Network { info }
            | Self::Authentication { info }
            | Self::Permission { info }
            | Self::NotFound { info }
            | Self::Conflict { info }
            | Self::Integrity { info }
            | Self::Crypto { info }
            | Self::StorageFull { info }
            | Self::Database { info }
            | Self::ReadOnly { info }
            | Self::Cancelled { info }
            | Self::InvalidArgument { info }
            | Self::Unsupported { info }
            | Self::InvalidState { info }
            | Self::Internal { info } => info,
            Self::RateLimit { info, .. } | Self::NotImplemented { info, .. } => info,
        }
    }

    /// Maps a non-special stable code. RateLimit and NotImplemented need their
    /// original payload and are handled before this helper is called.
    fn from_code(code: ErrorCode, info: FfiErrorInfo) -> Option<Self> {
        match code {
            ErrorCode::Network => Some(Self::Network { info }),
            ErrorCode::RateLimit | ErrorCode::NotImplemented => None,
            ErrorCode::Authentication => Some(Self::Authentication { info }),
            ErrorCode::Permission => Some(Self::Permission { info }),
            ErrorCode::NotFound => Some(Self::NotFound { info }),
            ErrorCode::Conflict => Some(Self::Conflict { info }),
            ErrorCode::Integrity => Some(Self::Integrity { info }),
            ErrorCode::Crypto => Some(Self::Crypto { info }),
            ErrorCode::StorageFull => Some(Self::StorageFull { info }),
            ErrorCode::Database => Some(Self::Database { info }),
            ErrorCode::ReadOnly => Some(Self::ReadOnly { info }),
            ErrorCode::Cancelled => Some(Self::Cancelled { info }),
            ErrorCode::InvalidArgument => Some(Self::InvalidArgument { info }),
            ErrorCode::Unsupported => Some(Self::Unsupported { info }),
            ErrorCode::InvalidState => Some(Self::InvalidState { info }),
            ErrorCode::Internal => Some(Self::Internal { info }),
        }
    }
}

impl From<CoreError> for StgError {
    fn from(error: CoreError) -> Self {
        let code = error.info().code;
        let info = FfiErrorInfo::from(error.info());
        match error {
            CoreError::RateLimit { seconds } => Self::RateLimit { seconds, info },
            CoreError::NotImplemented {
                operation,
                target_wave,
            } => Self::NotImplemented {
                operation,
                target_wave: target_wave.to_owned(),
                info,
            },
            _ => match Self::from_code(code, info) {
                Some(mapped) => mapped,
                None => Self::Internal {
                    info: FfiErrorInfo::internal(),
                },
            },
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct FfiVersionInfo {
    pub core_version: String,
    pub pinned_tl_layer: u32,
    pub android_target: String,
    pub rust_toolchain: String,
}

impl From<VersionInfo> for FfiVersionInfo {
    fn from(info: VersionInfo) -> Self {
        Self {
            core_version: info.core_version.to_owned(),
            pinned_tl_layer: info.pinned_tl_layer,
            android_target: info.android_target.to_owned(),
            rust_toolchain: info.rust_toolchain.to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum FfiConnectionSubstate {
    NotConnected,
    Handshaking,
    Initializing,
    Ready,
}

impl From<CoreConnectionSubstate> for FfiConnectionSubstate {
    fn from(value: CoreConnectionSubstate) -> Self {
        match value {
            CoreConnectionSubstate::NotConnected => Self::NotConnected,
            CoreConnectionSubstate::Handshaking => Self::Handshaking,
            CoreConnectionSubstate::Initializing => Self::Initializing,
            CoreConnectionSubstate::Ready => Self::Ready,
        }
    }
}

/// Connection snapshot for the Lab header. `None` means unreported; it never
/// means that a live Test DC or physical-device check succeeded.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct FfiConnectionStatus {
    pub dc_id: Option<i32>,
    pub clock_skew_ms: Option<i64>,
    pub substate: FfiConnectionSubstate,
}

impl From<CoreConnectionStatus> for FfiConnectionStatus {
    fn from(value: CoreConnectionStatus) -> Self {
        Self {
            dc_id: value.dc_id(),
            clock_skew_ms: value.clock_skew_ms(),
            substate: value.substate().into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Record)]
pub struct FfiSelfCheckReport {
    pub storage: bool,
    pub pqc: bool,
    pub tls: bool,
}

impl From<SelfCheckReport> for FfiSelfCheckReport {
    fn from(report: SelfCheckReport) -> Self {
        Self {
            storage: report.storage,
            pqc: report.pqc,
            tls: report.tls,
        }
    }
}

#[derive(uniffi::Object)]
pub struct StgEngine {
    inner: Mutex<Engine>,
}

fn boundary<T, F>(operation: F) -> Result<T, StgError>
where
    F: FnOnce() -> Result<T, StgError>,
{
    match catch_unwind(AssertUnwindSafe(operation)) {
        Ok(result) => result,
        Err(_payload) => Err(StgError::Internal {
            info: FfiErrorInfo::internal(),
        }),
    }
}

impl StgEngine {
    fn with_engine<T, F>(&self, operation: F) -> Result<T, StgError>
    where
        F: FnOnce(&mut Engine) -> Result<T, CoreError>,
    {
        let mut guard = self.inner.lock().map_err(|_| StgError::Internal {
            info: FfiErrorInfo::internal(),
        })?;
        operation(&mut guard).map_err(StgError::from)
    }
}

#[uniffi::export]
impl StgEngine {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(Engine::new()),
        })
    }

    pub fn initialize(&self) -> Result<(), StgError> {
        boundary(|| self.with_engine(Engine::initialize))
    }

    pub fn shutdown(&self) -> Result<(), StgError> {
        boundary(|| {
            self.with_engine(|engine| {
                engine.shutdown();
                Ok(())
            })
        })
    }

    pub fn state(&self) -> Result<String, StgError> {
        boundary(|| {
            self.with_engine(|engine| {
                let state = match engine.state() {
                    EngineState::New => "new",
                    EngineState::Ready => "ready",
                    EngineState::Stopped => "stopped",
                };
                Ok(state.to_owned())
            })
        })
    }

    pub fn version_info(&self) -> FfiVersionInfo {
        stg_core::version_info().into()
    }

    /// Returns the current connection snapshot. `NotConnected` and missing
    /// fields are honest defaults; this method does not open a socket.
    pub fn connection_status(&self) -> Result<FfiConnectionStatus, StgError> {
        boundary(|| {
            self.with_engine(|engine| Ok(FfiConnectionStatus::from(engine.connection_status())))
        })
    }

    /// Blocking diagnostic; Kotlin must call this on a worker thread.
    pub fn self_check(&self) -> Result<FfiSelfCheckReport, StgError> {
        boundary(|| {
            self.with_engine(|engine| Engine::self_check(engine))
                .map(Into::into)
        })
    }

    /// Starts the typed G1 phone-login surface. The current implementation is
    /// an honest `NotImplemented` stub and never opens a network connection.
    pub fn start_phone_login(&self, phone_e164: String) -> Result<LoginChallenge, StgError> {
        let phone_e164 = Zeroizing::new(phone_e164);
        boundary(move || {
            self.with_engine(move |engine| engine.start_phone_login(phone_e164))
                .map(Into::into)
        })
    }

    /// Verifies a code against the opaque challenge id. OTP material is
    /// zeroized on every return path and is never logged or retained.
    pub fn verify_login_code(
        &self,
        challenge: String,
        code: String,
    ) -> Result<LoginOutcome, StgError> {
        let challenge = Zeroizing::new(challenge);
        let code = Zeroizing::new(code);
        boundary(move || {
            self.with_engine(move |engine| engine.verify_login_code(challenge, code))
                .map(Into::into)
        })
    }

    /// Submits the 2FA password for the same opaque challenge. The password is
    /// zeroized on every return path and is never logged or retained.
    pub fn submit_login_password(
        &self,
        challenge: String,
        password: String,
    ) -> Result<Authenticated, StgError> {
        let challenge = Zeroizing::new(challenge);
        let password = Zeroizing::new(password);
        boundary(move || {
            self.with_engine(move |engine| engine.submit_login_password(challenge, password))
                .map(Into::into)
        })
    }

    /// Starts the typed G1 QR-login surface. No QR token or network request is
    /// fabricated while the operation remains a `NotImplemented` stub.
    pub fn start_qr_login(&self) -> Result<QrChallenge, StgError> {
        boundary(move || {
            self.with_engine(|engine| engine.start_qr_login())
                .map(Into::into)
        })
    }
}

uniffi::setup_scaffolding!();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffi_lifecycle_and_version() -> Result<(), StgError> {
        let engine = StgEngine::new();
        engine.initialize()?;
        assert_eq!(engine.state()?, "ready".to_owned());
        assert_eq!(engine.version_info().pinned_tl_layer, 237);
        engine.shutdown()?;
        engine.shutdown()?;
        assert_eq!(engine.state()?, "stopped".to_owned());
        Ok(())
    }

    #[test]
    fn connection_status_defaults_to_unreported() -> Result<(), StgError> {
        let engine = StgEngine::new();
        let status = engine.connection_status()?;
        assert_eq!(status.dc_id, None);
        assert_eq!(status.clock_skew_ms, None);
        assert_eq!(status.substate, FfiConnectionSubstate::NotConnected);
        Ok(())
    }

    #[test]
    fn panic_boundary_becomes_internal_error() {
        let result = boundary(|| -> Result<(), StgError> {
            std::panic::panic_any("ffi boundary test");
        });
        assert!(matches!(result, Err(StgError::Internal { .. })));
    }

    fn assert_auth_stub<T>(result: Result<T, StgError>, expected: &str) {
        match result {
            Err(StgError::NotImplemented {
                operation,
                target_wave,
                info,
            }) => {
                assert_eq!(operation.as_str(), expected);
                assert_eq!(target_wave, "G1");
                assert_eq!(info.code, "NOT_IMPLEMENTED");
                assert_eq!(info.action, "do_not_assume_success");
            }
            Err(other) => panic!("unexpected auth error: {other}"),
            Ok(_) => panic!("auth stub returned success"),
        }
    }

    #[test]
    fn auth_surface_returns_typed_g1_stubs() {
        let engine = StgEngine::new();
        assert_auth_stub(
            engine.start_phone_login("+1-555-0100".to_owned()),
            "start_phone_login",
        );
        assert_auth_stub(
            engine.verify_login_code("opaque-challenge".to_owned(), "123456".to_owned()),
            "verify_login_code",
        );
        assert_auth_stub(
            engine
                .submit_login_password("opaque-challenge".to_owned(), "password-canary".to_owned()),
            "submit_login_password",
        );
        assert_auth_stub(engine.start_qr_login(), "start_qr_login");
    }

    #[test]
    fn auth_records_are_owned_and_redacted() {
        let challenge = LoginChallenge {
            id: "challenge-canary".to_owned(),
        };
        assert!(!format!("{challenge:?}").contains("challenge-canary"));
        let outcome = LoginOutcome::Authenticated {
            account_ref: "account-canary".to_owned(),
        };
        assert!(!format!("{outcome:?}").contains("account-canary"));
        let authenticated = Authenticated {
            account_ref: "account-canary".to_owned(),
        };
        assert!(!format!("{authenticated:?}").contains("account-canary"));
        let qr = QrChallenge {
            login_url: "https://example.invalid/token-canary".to_owned(),
            expires_in_seconds: 90,
        };
        assert_eq!(qr.expires_in_seconds, 90);
        assert!(!format!("{qr:?}").contains("token-canary"));
    }

    #[test]
    fn stable_error_mapping_preserves_rate_limit_and_metadata() {
        let error = StgError::from(CoreError::RateLimit { seconds: 9 });
        assert!(matches!(&error, StgError::RateLimit { seconds: 9, .. }));
        assert_eq!(error.info().code.as_str(), "RATE_LIMIT");
        assert_eq!(error.info().retry, "after_delay");
    }

    #[test]
    fn not_implemented_preserves_operation_and_metadata() {
        let error = StgError::from(CoreError::NotImplemented {
            operation: "future drive operation".to_owned(),
            target_wave: "G2",
        });
        assert!(matches!(&error, StgError::NotImplemented { .. }));
        if let StgError::NotImplemented {
            operation,
            target_wave,
            ..
        } = &error
        {
            assert_eq!(operation.as_str(), "future drive operation");
            assert_eq!(target_wave.as_str(), "G2");
        }
        assert_eq!(
            error.to_string(),
            "operation is not implemented: future drive operation (target G2)"
        );
        assert_eq!(error.info().code.as_str(), "NOT_IMPLEMENTED");
        assert_eq!(error.info().action.as_str(), "do_not_assume_success");
    }

    #[test]
    fn stable_errors_have_metadata_without_backend_details() {
        let cases = [
            (CoreError::Authentication, ErrorCode::Authentication),
            (CoreError::Permission, ErrorCode::Permission),
            (CoreError::NotFound, ErrorCode::NotFound),
            (CoreError::Conflict, ErrorCode::Conflict),
            (CoreError::Integrity, ErrorCode::Integrity),
            (CoreError::StorageFull, ErrorCode::StorageFull),
            (CoreError::Database, ErrorCode::Database),
            (CoreError::ReadOnly, ErrorCode::ReadOnly),
            (CoreError::Cancelled, ErrorCode::Cancelled),
            (CoreError::InvalidArgument, ErrorCode::InvalidArgument),
            (CoreError::Unsupported, ErrorCode::Unsupported),
            (CoreError::InvalidState, ErrorCode::InvalidState),
            (CoreError::Internal, ErrorCode::Internal),
        ];
        for (core, expected) in cases {
            let error = StgError::from(core);
            assert_eq!(error.info().code.as_str(), expected.as_str());
            assert!(!error.info().retry.is_empty());
            assert!(!error.info().action.is_empty());
        }
    }
}
