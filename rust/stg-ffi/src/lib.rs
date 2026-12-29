#![deny(unsafe_op_in_unsafe_fn)]

//! UniFFI 0.32.2 boundary for Android arm64-v8a.
//!
//! Business rules remain in `stg-core`. This crate only maps types/errors,
//! owns the engine handle, and contains the panic/unwind boundary. The pinned
//! UniFFI macros emit the small C ABI surface; ADR-0008 records that exception.
//! No handwritten unsafe operation is introduced here.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};

use stg_core::{CoreError, Engine, EngineState, SelfCheckReport, VersionInfo};

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum StgError {
    #[error("network error")]
    Network,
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
    Crypto,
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
    #[error("operation is not implemented: {operation}")]
    NotImplemented { operation: String },
    #[error("invalid engine state")]
    InvalidState,
    #[error("internal FFI error")]
    Internal,
}

impl From<CoreError> for StgError {
    fn from(error: CoreError) -> Self {
        match error {
            CoreError::Network => Self::Network,
            CoreError::RateLimit { seconds } => Self::RateLimit { seconds },
            CoreError::Authentication => Self::Authentication,
            CoreError::Permission => Self::Permission,
            CoreError::NotFound => Self::NotFound,
            CoreError::Conflict => Self::Conflict,
            CoreError::Integrity => Self::Integrity,
            CoreError::Crypto => Self::Crypto,
            CoreError::StorageFull => Self::StorageFull,
            CoreError::Database => Self::Database,
            CoreError::ReadOnly => Self::ReadOnly,
            CoreError::Cancelled => Self::Cancelled,
            CoreError::InvalidArgument => Self::InvalidArgument,
            CoreError::Unsupported => Self::Unsupported,
            CoreError::NotImplemented { operation } => Self::NotImplemented { operation },
            CoreError::InvalidState => Self::InvalidState,
            CoreError::Internal => Self::Internal,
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
        Err(_payload) => Err(StgError::Internal),
    }
}

impl StgEngine {
    fn with_engine<T, F>(&self, operation: F) -> Result<T, StgError>
    where
        F: FnOnce(&mut Engine) -> Result<T, CoreError>,
    {
        let mut guard = self.inner.lock().map_err(|_| StgError::Internal)?;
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
    fn stable_error_mapping_preserves_rate_limit() {
        let error = StgError::from(CoreError::RateLimit { seconds: 9 });
        assert!(matches!(error, StgError::RateLimit { seconds: 9 }));
    }
}
