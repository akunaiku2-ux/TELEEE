//! Lab-only, in-memory storage for caller-encrypted session blobs.
//!
//! This is a deterministic test adapter, not an encrypted vault or a persistent
//! production store. Callers must encrypt session material before calling the
//! existing `SessionStore` trait. No socket, login, randomness, or clock is used.

use alloc::vec::Vec;
use core::fmt;
use std::sync::{Mutex, MutexGuard};

use stg_store_api::{AccountScope, MAX_SESSION_BYTES, SessionStore, StoreError};
use zeroize::Zeroizing;

/// Maximum distinct account scopes retained by the Lab adapter.
pub const MAX_LAB_SESSIONS: usize = 64;

struct LabSessionEntry {
    scope: AccountScope,
    encrypted: Zeroizing<Vec<u8>>,
}

/// A bounded, Lab-only `SessionStore` backed by process memory.
///
/// The values are opaque bytes supplied by the caller and must already be
/// encrypted. This type provides no encryption, persistence, or production
/// secret-storage guarantee. Dropping, replacing, deleting, or clearing entries
/// zeroizes their buffers through `Zeroizing`.
pub struct LabSessionStore {
    entries: Mutex<Vec<LabSessionEntry>>,
}

impl LabSessionStore {
    pub fn new() -> Self {
        Self {
            entries: Mutex::new(Vec::new()),
        }
    }

    /// Returns the number of retained scopes, or a redacted backend error.
    pub fn len(&self) -> Result<usize, StoreError> {
        Ok(self.lock()?.len())
    }

    /// Returns whether no scopes are retained.
    pub fn is_empty(&self) -> Result<bool, StoreError> {
        Ok(self.lock()?.is_empty())
    }

    /// Drops all entries; their `Zeroizing` buffers are zeroized on drop.
    pub fn clear(&self) -> Result<(), StoreError> {
        self.lock()?.clear();
        Ok(())
    }

    fn lock(&self) -> Result<MutexGuard<'_, Vec<LabSessionEntry>>, StoreError> {
        self.entries.lock().map_err(|_| StoreError::Backend)
    }
}

impl Default for LabSessionStore {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for LabSessionStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.entries.lock() {
            Ok(entries) => f
                .debug_struct("LabSessionStore")
                .field("entries", &entries.len())
                .finish(),
            Err(_) => f.write_str("LabSessionStore(REDACTED)"),
        }
    }
}

impl SessionStore for LabSessionStore {
    fn load_session(&self, scope: &AccountScope) -> Result<Option<Vec<u8>>, StoreError> {
        let entries = self.lock()?;
        let Some(entry) = entries.iter().find(|entry| entry.scope == *scope) else {
            return Ok(None);
        };
        let mut output = Vec::new();
        output
            .try_reserve_exact(entry.encrypted.len())
            .map_err(|_| StoreError::Backend)?;
        output.extend_from_slice(entry.encrypted.as_slice());
        // The trait returns an owned Vec; its zeroization lifecycle belongs to
        // the caller. The store never retains this copy.
        Ok(Some(output))
    }

    fn save_session(&self, scope: &AccountScope, encrypted: &[u8]) -> Result<(), StoreError> {
        if encrypted.is_empty() || encrypted.len() > MAX_SESSION_BYTES {
            return Err(StoreError::InvalidArgument);
        }
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(encrypted.len())
            .map_err(|_| StoreError::Backend)?;
        bytes.extend_from_slice(encrypted);
        // The guard zeroizes this copy on every error path before it is stored.
        let encrypted = Zeroizing::new(bytes);
        let mut entries = self.lock()?;
        if let Some(index) = entries
            .iter()
            .position(|entry| entry.scope == *scope)
        {
            let previous = core::mem::replace(&mut entries[index].encrypted, encrypted);
            drop(previous);
            return Ok(());
        }
        if entries.len() >= MAX_LAB_SESSIONS {
            return Err(StoreError::InvalidArgument);
        }
        entries.try_reserve(1).map_err(|_| StoreError::Backend)?;
        entries.push(LabSessionEntry {
            scope: *scope,
            encrypted,
        });
        Ok(())
    }

    fn delete_session(&self, scope: &AccountScope) -> Result<(), StoreError> {
        let mut entries = self.lock()?;
        let Some(index) = entries
            .iter()
            .position(|entry| entry.scope == *scope)
        else {
            return Err(StoreError::NotFound);
        };
        let entry = entries.remove(index);
        drop(entry);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use stg_store_api::{Environment, OwnerKind};

    fn scope(owner_id: u64) -> AccountScope {
        AccountScope::new(
            [owner_id as u8; 16],
            OwnerKind::User,
            owner_id,
            2,
            Environment::Test,
        )
    }

    #[test]
    fn round_trip_is_owned_and_scope_isolated() -> Result<(), StoreError> {
        let store = LabSessionStore::new();
        let first = scope(7);
        let mut input = [1_u8, 2, 3, 4];
        store.save_session(&first, &input)?;
        input[0] = 9;

        let mut loaded = store
            .load_session(&first)?
            .ok_or(StoreError::NotFound)?;
        assert_eq!(loaded, vec![1, 2, 3, 4]);
        loaded[0] = 9;
        assert_eq!(store.load_session(&first)?, Some(vec![1, 2, 3, 4]));
        assert_eq!(store.load_session(&scope(8))?, None);
        assert_eq!(store.len()?, 1);
        Ok(())
    }

    #[test]
    fn replace_delete_and_clear_have_explicit_semantics() -> Result<(), StoreError> {
        let store = LabSessionStore::new();
        let scope = scope(11);
        store.save_session(&scope, &[1, 2])?;
        store.save_session(&scope, &[3, 4])?;
        assert_eq!(store.load_session(&scope)?, Some(vec![3, 4]));
        assert_eq!(store.len()?, 1);

        store.delete_session(&scope)?;
        assert_eq!(store.load_session(&scope)?, None);
        assert_eq!(store.delete_session(&scope), Err(StoreError::NotFound));

        store.save_session(&scope, &[5])?;
        store.clear()?;
        assert!(store.is_empty()?);
        assert_eq!(store.load_session(&scope)?, None);
        Ok(())
    }

    #[test]
    fn byte_and_entry_limits_fail_closed() -> Result<(), StoreError> {
        let store = LabSessionStore::new();
        assert_eq!(
            store.save_session(&scope(1), &[]),
            Err(StoreError::InvalidArgument)
        );
        let oversized = vec![0_u8; MAX_SESSION_BYTES + 1];
        assert_eq!(
            store.save_session(&scope(1), &oversized),
            Err(StoreError::InvalidArgument)
        );

        for owner in 1..=(MAX_LAB_SESSIONS as u64) {
            store.save_session(&scope(owner), &[owner as u8])?;
        }
        assert_eq!(store.len()?, MAX_LAB_SESSIONS);
        assert_eq!(
            store.save_session(&scope(MAX_LAB_SESSIONS as u64 + 1), &[1]),
            Err(StoreError::InvalidArgument)
        );
        // Replacing an existing scope remains valid at capacity.
        store.save_session(&scope(1), &[9])?;
        assert_eq!(store.load_session(&scope(1))?, Some(vec![9]));
        Ok(())
    }

    #[test]
    fn debug_output_does_not_expose_session_bytes() -> Result<(), StoreError> {
        let store = LabSessionStore::new();
        store.save_session(&scope(1), b"lab-secret-canary")?;
        let debug = format!("{store:?}");
        assert!(!debug.contains("lab-secret-canary"));
        assert!(debug.contains('1'));
        Ok(())
    }
}
