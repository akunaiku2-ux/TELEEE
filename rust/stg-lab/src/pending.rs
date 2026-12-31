//! Lab-only, process-memory storage for encrypted pending requests.
//!
//! This adapter implements compare-and-swap semantics for deterministic
//! protocol tests. It is not durable storage and does not encrypt request
//! bodies. Callers must serialize and encrypt each body before calling it.

use alloc::vec::Vec;
use core::fmt;
use std::sync::{Mutex, MutexGuard};

use stg_store_api::{
    AccountScope, MAX_PENDING_REQUEST_BYTES, PendingRequestKey, PendingRequestRecord,
    PendingRequestStore, StoreError,
};
use zeroize::Zeroizing;

/// Maximum distinct pending requests retained by the Lab adapter.
pub const MAX_LAB_PENDING_REQUESTS: usize = 64;

struct LabPendingEntry {
    scope: AccountScope,
    key: PendingRequestKey,
    version: u64,
    encrypted: Zeroizing<Vec<u8>>,
}

/// A bounded in-memory `PendingRequestStore` with optimistic versioning.
///
/// Values are owned copies. Replacing or deleting an entry zeroizes its stored
/// buffer. The `load` method's returned `Vec` is owned by the caller and is not
/// automatically zeroized when it is dropped.
pub struct LabPendingRequestStore {
    entries: Mutex<Vec<LabPendingEntry>>,
}

impl LabPendingRequestStore {
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(Vec::new()),
        }
    }

    pub fn len(&self) -> Result<usize, StoreError> {
        Ok(self.lock()?.len())
    }

    pub fn is_empty(&self) -> Result<bool, StoreError> {
        Ok(self.lock()?.is_empty())
    }

    /// Drops all entries and zeroizes their retained buffers.
    pub fn clear(&self) -> Result<(), StoreError> {
        self.lock()?.clear();
        Ok(())
    }

    fn lock(&self) -> Result<MutexGuard<'_, Vec<LabPendingEntry>>, StoreError> {
        self.entries.lock().map_err(|_| StoreError::Backend)
    }
}

impl Default for LabPendingRequestStore {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for LabPendingRequestStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.entries.lock() {
            Ok(entries) => f
                .debug_struct("LabPendingRequestStore")
                .field("entries", &entries.len())
                .finish(),
            Err(_) => f.write_str("LabPendingRequestStore(REDACTED)"),
        }
    }
}

fn validate_value(encrypted: &[u8]) -> Result<Zeroizing<Vec<u8>>, StoreError> {
    if encrypted.is_empty() || encrypted.len() > MAX_PENDING_REQUEST_BYTES {
        return Err(StoreError::InvalidArgument);
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(encrypted.len())
        .map_err(|_| StoreError::Backend)?;
    bytes.extend_from_slice(encrypted);
    Ok(Zeroizing::new(bytes))
}

fn next_version(version: u64) -> Result<u64, StoreError> {
    version.checked_add(1).ok_or(StoreError::Backend)
}

impl PendingRequestStore for LabPendingRequestStore {
    fn load_pending_request(
        &self,
        scope: &AccountScope,
        key: PendingRequestKey,
    ) -> Result<Option<PendingRequestRecord>, StoreError> {
        let entries = self.lock()?;
        let Some(entry) = entries
            .iter()
            .find(|entry| entry.scope == *scope && entry.key == key)
        else {
            return Ok(None);
        };
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(entry.encrypted.len())
            .map_err(|_| StoreError::Backend)?;
        bytes.extend_from_slice(entry.encrypted.as_slice());
        PendingRequestRecord::new(entry.version, bytes).map(Some)
    }

    fn create_pending_request(
        &self,
        scope: &AccountScope,
        key: PendingRequestKey,
        encrypted: &[u8],
    ) -> Result<u64, StoreError> {
        let encrypted = validate_value(encrypted)?;
        let mut entries = self.lock()?;
        if entries
            .iter()
            .any(|entry| entry.scope == *scope && entry.key == key)
        {
            return Err(StoreError::Conflict);
        }
        if entries.len() >= MAX_LAB_PENDING_REQUESTS {
            return Err(StoreError::InvalidArgument);
        }
        entries.try_reserve(1).map_err(|_| StoreError::Backend)?;
        entries.push(LabPendingEntry {
            scope: *scope,
            key,
            version: 1,
            encrypted,
        });
        Ok(1)
    }

    fn compare_and_swap_pending_request(
        &self,
        scope: &AccountScope,
        key: PendingRequestKey,
        expected_version: u64,
        encrypted: &[u8],
    ) -> Result<u64, StoreError> {
        if expected_version == 0 {
            return Err(StoreError::InvalidArgument);
        }
        let encrypted = validate_value(encrypted)?;
        let mut entries = self.lock()?;
        let Some(entry) = entries
            .iter_mut()
            .find(|entry| entry.scope == *scope && entry.key == key)
        else {
            return Err(StoreError::NotFound);
        };
        if entry.version != expected_version {
            return Err(StoreError::Conflict);
        }
        let version = next_version(entry.version)?;
        let previous = core::mem::replace(&mut entry.encrypted, encrypted);
        entry.version = version;
        drop(previous);
        Ok(version)
    }

    fn delete_pending_request(
        &self,
        scope: &AccountScope,
        key: PendingRequestKey,
        expected_version: u64,
    ) -> Result<(), StoreError> {
        if expected_version == 0 {
            return Err(StoreError::InvalidArgument);
        }
        let mut entries = self.lock()?;
        let Some(index) = entries
            .iter()
            .position(|entry| entry.scope == *scope && entry.key == key)
        else {
            return Err(StoreError::NotFound);
        };
        if entries[index].version != expected_version {
            return Err(StoreError::Conflict);
        }
        let entry = entries.remove(index);
        drop(entry);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use stg_store_api::{Environment, OwnerKind, PendingRequestId};

    fn scope(owner_id: u64) -> AccountScope {
        AccountScope::new(
            [owner_id as u8; 16],
            OwnerKind::User,
            owner_id,
            2,
            Environment::Test,
        )
    }

    fn key(session_id: i64, request_id: u64) -> PendingRequestKey {
        let request_id = PendingRequestId::new(request_id).unwrap();
        PendingRequestKey::new(session_id, request_id).unwrap()
    }

    #[test]
    fn create_load_and_scope_session_isolation() -> Result<(), StoreError> {
        let store = LabPendingRequestStore::new();
        let first = scope(7);
        let mut input = b"encrypted-request".to_vec();
        assert_eq!(store.create_pending_request(&first, key(1, 1), &input)?, 1);
        input[0] = b'X';
        let record = store
            .load_pending_request(&first, key(1, 1))?
            .ok_or(StoreError::NotFound)?;
        assert_eq!(record.version(), 1);
        assert_eq!(record.encrypted(), b"encrypted-request");
        assert_eq!(store.load_pending_request(&scope(8), key(1, 1))?, None);
        assert_eq!(store.load_pending_request(&first, key(2, 1))?, None);
        // The same numeric request ID in a replacement session is a new key.
        assert_eq!(store.create_pending_request(&first, key(2, 1), b"new")?, 1);
        assert_eq!(
            store.create_pending_request(&first, key(1, 1), b"other"),
            Err(StoreError::Conflict)
        );
        Ok(())
    }

    #[test]
    fn compare_and_swap_rejects_stale_writers() -> Result<(), StoreError> {
        let store = LabPendingRequestStore::new();
        let scope = scope(11);
        store.create_pending_request(&scope, key(9, 2), b"one")?;
        assert_eq!(
            store.compare_and_swap_pending_request(&scope, key(9, 2), 0, b"bad"),
            Err(StoreError::InvalidArgument)
        );
        assert_eq!(
            store.compare_and_swap_pending_request(&scope, key(9, 2), 2, b"stale"),
            Err(StoreError::Conflict)
        );
        assert_eq!(
            store.compare_and_swap_pending_request(&scope, key(9, 2), 1, b"two")?,
            2
        );
        assert_eq!(
            store.compare_and_swap_pending_request(&scope, key(9, 2), 1, b"stale"),
            Err(StoreError::Conflict)
        );
        assert_eq!(
            store
                .load_pending_request(&scope, key(9, 2))?
                .unwrap()
                .encrypted(),
            b"two"
        );
        assert_eq!(
            store.delete_pending_request(&scope, key(9, 2), 1),
            Err(StoreError::Conflict)
        );
        store.delete_pending_request(&scope, key(9, 2), 2)?;
        assert_eq!(store.load_pending_request(&scope, key(9, 2))?, None);
        assert_eq!(
            store.delete_pending_request(&scope, key(9, 2), 2),
            Err(StoreError::NotFound)
        );
        Ok(())
    }

    #[test]
    fn invalid_values_and_capacity_fail_closed() -> Result<(), StoreError> {
        let store = LabPendingRequestStore::new();
        assert_eq!(
            store.create_pending_request(&scope(1), key(1, 1), b""),
            Err(StoreError::InvalidArgument)
        );
        let oversized = vec![0; MAX_PENDING_REQUEST_BYTES + 1];
        assert_eq!(
            store.create_pending_request(&scope(1), key(1, 1), &oversized),
            Err(StoreError::InvalidArgument)
        );
        for request in 1..=(MAX_LAB_PENDING_REQUESTS as u64) {
            store.create_pending_request(&scope(1), key(1, request), &[request as u8])?;
        }
        assert_eq!(store.len()?, MAX_LAB_PENDING_REQUESTS);
        assert_eq!(
            store.create_pending_request(&scope(1), key(1, 100), b"overflow"),
            Err(StoreError::InvalidArgument)
        );
        // Replacement remains valid at capacity. Deleting one entry makes room
        // for an independent scope without changing the capacity rule.
        assert_eq!(
            store.compare_and_swap_pending_request(&scope(1), key(1, 1), 1, b"new")?,
            2
        );
        store.delete_pending_request(&scope(1), key(1, 1), 2)?;
        assert_eq!(
            store.create_pending_request(&scope(2), key(1, 1), b"other")?,
            1
        );
        Ok(())
    }

    #[test]
    fn debug_output_does_not_expose_request_bytes() -> Result<(), StoreError> {
        let store = LabPendingRequestStore::new();
        store.create_pending_request(&scope(1), key(1, 1), b"pending-secret-canary")?;
        let debug = format!("{store:?}");
        assert!(!debug.contains("pending-secret-canary"));
        assert!(debug.contains('1'));
        store.clear()?;
        assert!(store.is_empty()?);
        Ok(())
    }
}
