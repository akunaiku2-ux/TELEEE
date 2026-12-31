#![forbid(unsafe_code)]

//! Async-engine facade foundation. G0 exposes lifecycle and diagnostics only.

use stg_net::NetError;
use stg_pqc::PqcError;
use stg_store::StoreError as BackendStoreError;
use stg_store_api::StoreError as ApiStoreError;
use zeroize::Zeroizing;

pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BRAND: &str = "TELEEE";
pub const ANDROID_APPLICATION_ID: &str = "io.github.akunaiku2ux.teleee";
pub const PINNED_TL_LAYER: u32 = 237;
pub const ANDROID_TARGET: &str = "aarch64-linux-android";
pub const RUST_TOOLCHAIN: &str = "1.89.0";
pub const AUTH_TARGET_WAVE: &str = "G1";

/// Stable, UI-independent error categories. The wrapper variants below retain
/// their concrete cause; this enum describes only the category exposed to callers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ErrorCode {
    Network,
    RateLimit,
    Authentication,
    Permission,
    NotFound,
    Conflict,
    Integrity,
    Crypto,
    StorageFull,
    Database,
    ReadOnly,
    Cancelled,
    InvalidArgument,
    Unsupported,
    NotImplemented,
    InvalidState,
    Internal,
}

impl ErrorCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Network => "NETWORK",
            Self::RateLimit => "RATE_LIMIT",
            Self::Authentication => "AUTHENTICATION",
            Self::Permission => "PERMISSION",
            Self::NotFound => "NOT_FOUND",
            Self::Conflict => "CONFLICT",
            Self::Integrity => "INTEGRITY",
            Self::Crypto => "CRYPTO",
            Self::StorageFull => "STORAGE_FULL",
            Self::Database => "DATABASE",
            Self::ReadOnly => "READ_ONLY",
            Self::Cancelled => "CANCELLED",
            Self::InvalidArgument => "INVALID_ARGUMENT",
            Self::Unsupported => "UNSUPPORTED",
            Self::NotImplemented => "NOT_IMPLEMENTED",
            Self::InvalidState => "INVALID_STATE",
            Self::Internal => "INTERNAL",
        }
    }
}

/// Stable metadata attached to every core error. `retry` is `yes`, `no`,
/// `conditional`, or `after_delay`; `action` is a stable recovery token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ErrorInfo {
    pub code: ErrorCode,
    pub retry: &'static str,
    pub action: &'static str,
}

/// Opaque login challenge returned by the phone-login surface.
///
/// The FFI continuation methods accept its `id` as an owned string, as required
/// by the UI handoff. The value is never parsed or logged by core.
#[derive(Clone, Eq, PartialEq)]
pub struct LoginChallenge {
    pub id: String,
}

impl core::fmt::Debug for LoginChallenge {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("LoginChallenge(REDACTED)")
    }
}

/// Result of verifying a phone login code.
#[derive(Clone, Eq, PartialEq)]
pub enum LoginOutcome {
    PasswordRequired,
    Authenticated { account_ref: String },
}

impl core::fmt::Debug for LoginOutcome {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::PasswordRequired => f.write_str("PasswordRequired"),
            Self::Authenticated { .. } => f.write_str("Authenticated(REDACTED)"),
        }
    }
}

/// Successful password-login result. UI maps this to the authenticated variant
/// of `LoginOutcome` without interpreting `account_ref`.
#[derive(Clone, Eq, PartialEq)]
pub struct Authenticated {
    pub account_ref: String,
}

impl core::fmt::Debug for Authenticated {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("Authenticated(REDACTED)")
    }
}

/// QR login challenge with a relative lifetime for UI countdown.
#[derive(Clone, Eq, PartialEq)]
pub struct QrChallenge {
    pub login_url: String,
    pub expires_in_seconds: u32,
}

impl core::fmt::Debug for QrChallenge {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("QrChallenge(REDACTED)")
    }
}

const fn error_info(code: ErrorCode, retry: &'static str, action: &'static str) -> ErrorInfo {
    ErrorInfo {
        code,
        retry,
        action,
    }
}

fn api_store_info(error: &ApiStoreError) -> ErrorInfo {
    match error {
        ApiStoreError::NotFound => error_info(ErrorCode::NotFound, "no", "check_identity"),
        ApiStoreError::Conflict => error_info(ErrorCode::Conflict, "yes", "reload_and_retry"),
        ApiStoreError::Integrity => {
            error_info(ErrorCode::Integrity, "no", "recover_from_last_known_good")
        }
        ApiStoreError::ReadOnly => error_info(ErrorCode::ReadOnly, "no", "explicit_mode_change"),
        ApiStoreError::Cancelled => error_info(ErrorCode::Cancelled, "yes", "start_new_operation"),
        ApiStoreError::InvalidArgument => error_info(ErrorCode::InvalidArgument, "no", "fix_input"),
        ApiStoreError::Backend => {
            error_info(ErrorCode::Database, "conditional", "inspect_redacted_cause")
        }
    }
}

fn backend_store_info(error: &BackendStoreError) -> ErrorInfo {
    match error {
        BackendStoreError::Sqlite(_)
        | BackendStoreError::Kv(_)
        | BackendStoreError::Io(_)
        | BackendStoreError::Runtime(_) => {
            error_info(ErrorCode::Database, "conditional", "inspect_redacted_cause")
        }
        BackendStoreError::Integrity => {
            error_info(ErrorCode::Integrity, "no", "recover_from_last_known_good")
        }
        BackendStoreError::UnsupportedSchemaVersion => {
            error_info(ErrorCode::Unsupported, "no", "use_another_feature")
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("network error")]
    Network(NetError),
    #[error("rate limited for {seconds} seconds")]
    RateLimit { seconds: u64 },
    #[error("authentication required")]
    Authentication,
    #[error("permission denied")]
    Permission,
    #[error("record not found")]
    NotFound,
    #[error("conflicting state")]
    Conflict,
    #[error("integrity verification failed")]
    Integrity,
    #[error("cryptographic operation failed")]
    Crypto(PqcError),
    #[error("storage is full")]
    StorageFull,
    #[error("database error")]
    Database,
    #[error("safe read-only mode")]
    ReadOnly,
    #[error("operation cancelled")]
    Cancelled,
    #[error("invalid argument")]
    InvalidArgument,
    #[error("unsupported operation")]
    Unsupported,
    #[error("operation is not implemented: {operation} (target {target_wave})")]
    NotImplemented {
        operation: String,
        target_wave: &'static str,
    },
    #[error("invalid engine state")]
    InvalidState,
    #[error("internal error")]
    Internal,
    /// Database-agnostic storage cause, retained until the stable category is selected.
    #[error("storage operation failed")]
    Storage(ApiStoreError),
    /// Concrete storage backend cause, retained until the stable category is selected.
    #[error("storage backend operation failed")]
    Backend(BackendStoreError),
}

impl CoreError {
    /// Returns stable metadata without exposing backend strings or secrets.
    pub fn info(&self) -> ErrorInfo {
        match self {
            Self::Network(_) => error_info(ErrorCode::Network, "yes", "check_network"),
            Self::RateLimit { .. } => {
                error_info(ErrorCode::RateLimit, "after_delay", "wait_seconds")
            }
            Self::Authentication => error_info(ErrorCode::Authentication, "no", "relogin"),
            Self::Permission => error_info(ErrorCode::Permission, "no", "check_permission"),
            Self::NotFound => error_info(ErrorCode::NotFound, "no", "check_identity"),
            Self::Conflict => error_info(ErrorCode::Conflict, "yes", "reload_and_retry"),
            Self::Integrity => {
                error_info(ErrorCode::Integrity, "no", "recover_from_last_known_good")
            }
            Self::Crypto(_) => error_info(ErrorCode::Crypto, "no", "do_not_fallback_plaintext"),
            Self::StorageFull => error_info(ErrorCode::StorageFull, "conditional", "free_space"),
            Self::Database => {
                error_info(ErrorCode::Database, "conditional", "inspect_redacted_cause")
            }
            Self::ReadOnly => error_info(ErrorCode::ReadOnly, "no", "explicit_mode_change"),
            Self::Cancelled => error_info(ErrorCode::Cancelled, "yes", "start_new_operation"),
            Self::InvalidArgument => error_info(ErrorCode::InvalidArgument, "no", "fix_input"),
            Self::Unsupported => error_info(ErrorCode::Unsupported, "no", "use_another_feature"),
            Self::NotImplemented { .. } => {
                error_info(ErrorCode::NotImplemented, "no", "do_not_assume_success")
            }
            Self::InvalidState => error_info(ErrorCode::InvalidState, "no", "check_lifecycle"),
            Self::Internal => error_info(
                ErrorCode::Internal,
                "conditional",
                "report_redacted_diagnostic",
            ),
            Self::Storage(error) => api_store_info(error),
            Self::Backend(error) => backend_store_info(error),
        }
    }
}

fn auth_not_implemented(operation: &str) -> CoreError {
    CoreError::NotImplemented {
        operation: operation.to_owned(),
        target_wave: AUTH_TARGET_WAVE,
    }
}

impl From<BackendStoreError> for CoreError {
    fn from(error: BackendStoreError) -> Self {
        Self::Backend(error)
    }
}

impl From<ApiStoreError> for CoreError {
    fn from(error: ApiStoreError) -> Self {
        Self::Storage(error)
    }
}

impl From<PqcError> for CoreError {
    fn from(error: PqcError) -> Self {
        Self::Crypto(error)
    }
}

impl From<NetError> for CoreError {
    fn from(error: NetError) -> Self {
        Self::Network(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VersionInfo {
    pub core_version: &'static str,
    pub pinned_tl_layer: u32,
    pub android_target: &'static str,
    pub rust_toolchain: &'static str,
}

pub const fn version_info() -> VersionInfo {
    VersionInfo {
        core_version: CORE_VERSION,
        pinned_tl_layer: PINNED_TL_LAYER,
        android_target: ANDROID_TARGET,
        rust_toolchain: RUST_TOOLCHAIN,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EngineState {
    New,
    Ready,
    Stopped,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SelfCheckReport {
    pub storage: bool,
    pub pqc: bool,
    pub tls: bool,
}

pub struct Engine {
    state: EngineState,
}

impl Engine {
    pub const fn new() -> Self {
        Self {
            state: EngineState::New,
        }
    }

    /// Initializes local state only; no network connection is attempted.
    pub fn initialize(&mut self) -> Result<(), CoreError> {
        match self.state {
            EngineState::New => {
                self.state = EngineState::Ready;
                Ok(())
            }
            EngineState::Ready => Ok(()),
            EngineState::Stopped => Err(CoreError::InvalidState),
        }
    }

    /// Idempotent shutdown. It does not delete accounts or cached data.
    pub fn shutdown(&mut self) {
        self.state = EngineState::Stopped;
    }

    pub const fn state(&self) -> EngineState {
        self.state
    }

    /// Typed G1 auth stubs. They do not change engine state, retain input, or
    /// open a network connection. Secret inputs are zeroized when dropped.
    pub fn start_phone_login(
        &mut self,
        _phone_e164: Zeroizing<String>,
    ) -> Result<LoginChallenge, CoreError> {
        Err(auth_not_implemented("start_phone_login"))
    }

    pub fn verify_login_code(
        &mut self,
        _challenge: Zeroizing<String>,
        _code: Zeroizing<String>,
    ) -> Result<LoginOutcome, CoreError> {
        Err(auth_not_implemented("verify_login_code"))
    }

    pub fn submit_login_password(
        &mut self,
        _challenge: Zeroizing<String>,
        _password: Zeroizing<String>,
    ) -> Result<Authenticated, CoreError> {
        Err(auth_not_implemented("submit_login_password"))
    }

    pub fn start_qr_login(&mut self) -> Result<QrChallenge, CoreError> {
        Err(auth_not_implemented("start_qr_login"))
    }

    /// Runs explicit, blocking diagnostics. Android callers must use a worker thread.
    pub fn self_check(&self) -> Result<SelfCheckReport, CoreError> {
        if self.state != EngineState::Ready {
            return Err(CoreError::InvalidState);
        }
        let storage = stg_store::diagnostic_self_check()?;
        let pqc = stg_pqc::diagnostic_self_check()?;
        let tls = stg_net::diagnostic_self_check()?;
        Ok(SelfCheckReport {
            storage: storage.sqlite_fts5_trigram && storage.surreal_kv_versioned_read,
            pqc: pqc.ml_kem_768 && pqc.ml_dsa_65 && pqc.x25519,
            tls: tls.explicit_provider && !tls.platform_verifier_used && tls.root_count > 0,
        })
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle_is_idempotent_where_specified() -> Result<(), CoreError> {
        let mut engine = Engine::new();
        engine.initialize()?;
        engine.initialize()?;
        assert_eq!(engine.state(), EngineState::Ready);
        engine.shutdown();
        engine.shutdown();
        assert_eq!(engine.state(), EngineState::Stopped);
        assert!(matches!(engine.initialize(), Err(CoreError::InvalidState)));
        Ok(())
    }

    #[test]
    fn version_identifies_pinned_inputs() {
        let info = version_info();
        assert_eq!(info.pinned_tl_layer, 237);
        assert_eq!(info.android_target, "aarch64-linux-android");
        assert_eq!(BRAND, "TELEEE");
        assert_eq!(ANDROID_APPLICATION_ID, "io.github.akunaiku2ux.teleee");
    }

    #[test]
    fn diagnostics_run_only_when_ready() -> Result<(), CoreError> {
        let mut engine = Engine::new();
        assert!(matches!(engine.self_check(), Err(CoreError::InvalidState)));
        engine.initialize()?;
        let report = engine.self_check()?;
        assert!(report.storage && report.pqc && report.tls);
        Ok(())
    }

    #[test]
    fn not_implemented_retains_operation_and_target_wave() {
        let error = CoreError::NotImplemented {
            operation: "future drive operation".to_owned(),
            target_wave: "G2",
        };
        assert!(matches!(&error, CoreError::NotImplemented { .. }));
        if let CoreError::NotImplemented {
            operation,
            target_wave,
        } = &error
        {
            assert_eq!(operation.as_str(), "future drive operation");
            assert_eq!(*target_wave, "G2");
        }
        assert_eq!(error.info().code, ErrorCode::NotImplemented);
    }

    fn assert_auth_stub<T>(result: Result<T, CoreError>, expected: &str) {
        match result {
            Err(CoreError::NotImplemented {
                operation,
                target_wave,
            }) => {
                assert_eq!(operation.as_str(), expected);
                assert_eq!(target_wave, AUTH_TARGET_WAVE);
            }
            Err(other) => panic!("unexpected auth error: {other}"),
            Ok(_) => panic!("auth stub returned success"),
        }
    }

    #[test]
    fn auth_operations_are_typed_g1_stubs() {
        let mut engine = Engine::new();
        assert_auth_stub(
            engine.start_phone_login(Zeroizing::new("+1-555-0100".to_owned())),
            "start_phone_login",
        );
        assert_auth_stub(
            engine.verify_login_code(
                Zeroizing::new("opaque-challenge".to_owned()),
                Zeroizing::new("123456".to_owned()),
            ),
            "verify_login_code",
        );
        assert_auth_stub(
            engine.submit_login_password(
                Zeroizing::new("opaque-challenge".to_owned()),
                Zeroizing::new("password-canary".to_owned()),
            ),
            "submit_login_password",
        );
        assert_auth_stub(engine.start_qr_login(), "start_qr_login");
        assert_eq!(engine.state(), EngineState::New);
    }

    #[test]
    fn auth_debug_output_is_redacted() {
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
    fn error_metadata_and_causes_are_preserved() {
        let backend = CoreError::from(BackendStoreError::Integrity);
        assert!(matches!(backend, CoreError::Backend(_)));
        assert_eq!(backend.info().code, ErrorCode::Integrity);

        let api = CoreError::from(ApiStoreError::ReadOnly);
        assert!(matches!(api, CoreError::Storage(_)));
        assert_eq!(api.info().code, ErrorCode::ReadOnly);

        let network = CoreError::from(NetError::EmptyRoots);
        assert!(matches!(network, CoreError::Network(_)));
        assert_eq!(network.info().code, ErrorCode::Network);

        let crypto = CoreError::from(PqcError::SignatureFailed);
        assert!(matches!(crypto, CoreError::Crypto(_)));
        assert_eq!(crypto.info().code, ErrorCode::Crypto);

        let limited = CoreError::RateLimit { seconds: 9 };
        assert_eq!(limited.info().code, ErrorCode::RateLimit);
        assert_eq!(limited.info().retry, "after_delay");
    }
}
