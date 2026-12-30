#![deny(unsafe_op_in_unsafe_fn)]

//! UniFFI 0.32.2 boundary for Android arm64-v8a.
//!
//! Business rules remain in `stg-core`. This crate only maps types/errors,
//! owns the engine handle, and contains the panic/unwind boundary. The pinned
//! UniFFI macros emit the small C ABI surface; ADR-0008 records that exception.
//! No handwritten unsafe operation is introduced here.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};

use stg_core::{
    CoreError, Engine, EngineState, ErrorCode, ErrorInfo, SelfCheckReport, VersionInfo,
};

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

    /// Blocking diagnostic; Kotlin must call this on a worker thread.
    pub fn self_check(&self) -> Result<FfiSelfCheckReport, StgError> {
        boundary(|| {
            self.with_engine(|engine| Engine::self_check(engine))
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
    fn panic_boundary_becomes_internal_error() {
        let result = boundary(|| -> Result<(), StgError> {
            std::panic::panic_any("ffi boundary test");
        });
        assert!(matches!(result, Err(StgError::Internal { .. })));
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
        assert!(matches!(
            &error,
            StgError::NotImplemented { .. }
        ));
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
