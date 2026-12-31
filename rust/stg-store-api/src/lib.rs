#![no_std]
#![forbid(unsafe_code)]

//! Database-agnostic storage contracts shared by protocol and domain crates.
//!
//! These traits are synchronous at the boundary so pure protocol code does not
//! depend on an async runtime. Async adapters belong in `stg-store`/`stg-net`.
//! Values are opaque bytes; callers must encrypt secret values before storage.

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Environment {
    Production,
    Test,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OwnerKind {
    User,
    Bot,
}

/// Every Telegram handle and session is namespaced by this complete identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountScope {
    pub account_id: [u8; 16],
    pub owner_kind: OwnerKind,
    pub owner_id: u64,
    pub dc_id: u8,
    pub environment: Environment,
}

impl AccountScope {
    pub const fn new(
        account_id: [u8; 16],
        owner_kind: OwnerKind,
        owner_id: u64,
        dc_id: u8,
        environment: Environment,
    ) -> Self {
        Self {
            account_id,
            owner_kind,
            owner_id,
            dc_id,
            environment,
        }
    }

    pub const fn is_test(&self) -> bool {
        matches!(self.environment, Environment::Test)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoreError {
    NotFound,
    Conflict,
    Integrity,
    ReadOnly,
    Cancelled,
    InvalidArgument,
    Backend,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::NotFound => "storage record not found",
            Self::Conflict => "storage version conflict",
            Self::Integrity => "storage integrity check failed",
            Self::ReadOnly => "account is in safe read-only mode",
            Self::Cancelled => "storage operation cancelled",
            Self::InvalidArgument => "invalid storage argument",
            Self::Backend => "storage backend failure",
        };
        f.write_str(text)
    }
}

/// Maximum encrypted pending-request blob accepted by the storage contract.
/// The plaintext request body is serialized and encrypted by the caller before
/// it crosses this boundary; this limit does not authorize plaintext storage.
pub const MAX_PENDING_REQUEST_BYTES: usize = 1024 * 1024;
/// Protocol-side upper bound for retained pending requests. Adapters may impose
/// a lower explicit capacity, but must never exceed this bound.
pub const MAX_PENDING_REQUESTS: usize = 1_024;
/// Maximum number of entries returned by one pending-request list operation.
pub const MAX_PENDING_REQUEST_PAGE: usize = 256;

/// Caller-owned request identifier. Zero is reserved and cannot be stored.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct PendingRequestId(u64);

impl PendingRequestId {
    pub const fn new(value: u64) -> Result<Self, StoreError> {
        if value == 0 {
            Err(StoreError::InvalidArgument)
        } else {
            Ok(Self(value))
        }
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A pending request is namespaced by account, session, and request ID.
/// Including the session prevents an old session's request from colliding with
/// a new session after an explicit session replacement.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct PendingRequestKey {
    session_id: i64,
    request_id: PendingRequestId,
}

impl PendingRequestKey {
    pub const fn new(session_id: i64, request_id: PendingRequestId) -> Result<Self, StoreError> {
        if session_id == 0 {
            Err(StoreError::InvalidArgument)
        } else {
            Ok(Self {
                session_id,
                request_id,
            })
        }
    }

    pub const fn session_id(self) -> i64 {
        self.session_id
    }

    pub const fn request_id(self) -> PendingRequestId {
        self.request_id
    }
}

/// An owned encrypted pending-request value and its optimistic version.
///
/// The returned buffer belongs to the caller. Implementations must zeroize
/// their retained copies where the backend permits it; callers remain
/// responsible for zeroizing this owned copy after use.
#[derive(Eq, PartialEq)]
pub struct PendingRequestRecord {
    version: u64,
    encrypted: Vec<u8>,
}

impl PendingRequestRecord {
    pub fn new(version: u64, encrypted: Vec<u8>) -> Result<Self, StoreError> {
        if version == 0 || encrypted.is_empty() || encrypted.len() > MAX_PENDING_REQUEST_BYTES {
            return Err(StoreError::InvalidArgument);
        }
        Ok(Self { version, encrypted })
    }

    pub const fn version(&self) -> u64 {
        self.version
    }

    pub fn encrypted(&self) -> &[u8] {
        &self.encrypted
    }

    pub fn into_encrypted(self) -> Vec<u8> {
        self.encrypted
    }
}

impl fmt::Debug for PendingRequestRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PendingRequestRecord")
            .field("version", &self.version)
            .field("encrypted_bytes", &self.encrypted.len())
            .field("encrypted", &"REDACTED")
            .finish()
    }
}

/// One key and its owned encrypted record in a pending-request page.
#[derive(Debug, Eq, PartialEq)]
pub struct PendingRequestEntry {
    key: PendingRequestKey,
    record: PendingRequestRecord,
}

impl PendingRequestEntry {
    pub fn new(key: PendingRequestKey, record: PendingRequestRecord) -> Self {
        Self { key, record }
    }

    pub const fn key(&self) -> PendingRequestKey {
        self.key
    }

    pub const fn record(&self) -> &PendingRequestRecord {
        &self.record
    }

    pub fn into_record(self) -> PendingRequestRecord {
        self.record
    }
}

/// A bounded page of pending requests. `next_after` is the last returned key
/// when another page exists, and `None` at the end of the result set.
#[derive(Debug, Eq, PartialEq)]
pub struct PendingRequestPage {
    entries: Vec<PendingRequestEntry>,
    next_after: Option<PendingRequestKey>,
}

impl PendingRequestPage {
    pub fn new(
        entries: Vec<PendingRequestEntry>,
        next_after: Option<PendingRequestKey>,
    ) -> Result<Self, StoreError> {
        if entries.len() > MAX_PENDING_REQUEST_PAGE
            || (entries.is_empty() && next_after.is_some())
            || (next_after.is_some() && entries.last().map(|entry| entry.key) != next_after)
        {
            return Err(StoreError::InvalidArgument);
        }
        Ok(Self {
            entries,
            next_after,
        })
    }

    pub fn entries(&self) -> &[PendingRequestEntry] {
        &self.entries
    }

    pub const fn next_after(&self) -> Option<PendingRequestKey> {
        self.next_after
    }

    pub fn into_entries(self) -> Vec<PendingRequestEntry> {
        self.entries
    }
}

/// Storage contract for opaque, caller-encrypted pending-request state.
///
/// This trait defines boundaries only. It does not serialize request bodies,
/// encrypt them, perform network I/O, or provide durability by itself. A
/// production implementation must additionally provide its durability and
/// encryption guarantees; the Lab adapter in `stg-lab` is process-memory only.
/// Creation refuses accidental replacement: an existing request ID returns
/// `Conflict`. Compare-and-swap and delete require the caller's current
/// version, preventing a stale writer from overwriting or deleting a newer
/// request.
pub trait PendingRequestStore {
    /// Lists one scope in deterministic `(session_id, request_id)` order.
    /// `after` is an exclusive cursor and `limit` must be in `1..=256`.
    /// `next_after` is present exactly when more entries remain; pass it as
    /// `after` to retrieve the next page without duplicates or omissions.
    fn list_pending_requests(
        &self,
        scope: &AccountScope,
        after: Option<PendingRequestKey>,
        limit: usize,
    ) -> Result<PendingRequestPage, StoreError>;

    fn load_pending_request(
        &self,
        scope: &AccountScope,
        key: PendingRequestKey,
    ) -> Result<Option<PendingRequestRecord>, StoreError>;

    /// Creates a new request and returns version 1. An existing key returns
    /// `Conflict`; empty/oversized values and capacity failures are rejected.
    fn create_pending_request(
        &self,
        scope: &AccountScope,
        key: PendingRequestKey,
        encrypted: &[u8],
    ) -> Result<u64, StoreError>;

    /// Replaces exactly `expected_version` and returns the next version.
    /// A missing key returns `NotFound`; a stale version returns `Conflict`.
    fn compare_and_swap_pending_request(
        &self,
        scope: &AccountScope,
        key: PendingRequestKey,
        expected_version: u64,
        encrypted: &[u8],
    ) -> Result<u64, StoreError>;

    /// Deletes only the requested version. A missing key returns `NotFound`;
    /// a stale version returns `Conflict`.
    fn delete_pending_request(
        &self,
        scope: &AccountScope,
        key: PendingRequestKey,
        expected_version: u64,
    ) -> Result<(), StoreError>;
}

pub trait SessionStore {
    fn load_session(&self, scope: &AccountScope) -> Result<Option<Vec<u8>>, StoreError>;
    fn save_session(&self, scope: &AccountScope, encrypted: &[u8]) -> Result<(), StoreError>;
    fn delete_session(&self, scope: &AccountScope) -> Result<(), StoreError>;
}

pub trait PeerAccessStore {
    fn get_access_hash(
        &self,
        scope: &AccountScope,
        peer_id: i64,
    ) -> Result<Option<i64>, StoreError>;
    fn put_access_hash(
        &self,
        scope: &AccountScope,
        peer_id: i64,
        hash: i64,
    ) -> Result<(), StoreError>;
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct UpdateState {
    pub pts: i32,
    pub qts: i32,
    pub seq: i32,
    pub date: i32,
}

pub trait UpdateStateStore {
    fn get_state(&self, scope: &AccountScope) -> Result<UpdateState, StoreError>;
    fn compare_and_swap_state(
        &self,
        scope: &AccountScope,
        expected: UpdateState,
        next: UpdateState,
    ) -> Result<(), StoreError>;
}

/// Binary catalog cursor and item identifiers are both exactly 16 bytes.
/// The aliases keep their API roles distinct even though their representation matches.
pub type CatalogCursor = [u8; 16];
pub type ItemId = [u8; 16];
pub const MAX_CATALOG_PAGE: usize = 1_000;
pub const MAX_SESSION_BYTES: usize = 1024 * 1024;
pub const MAX_VAULT_VALUE_BYTES: usize = 1024 * 1024;
pub const MAX_DELTA_ENTRIES: usize = 1_000;
pub const MAX_DELTA_BATCH_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CatalogPage {
    pub next_cursor: Option<CatalogCursor>,
    pub items: usize,
}

pub trait CatalogStore {
    fn page(
        &self,
        scope: &AccountScope,
        after: Option<CatalogCursor>,
        limit: usize,
    ) -> Result<CatalogPage, StoreError>;
}

pub trait KvVaultStore {
    fn get_encrypted(
        &self,
        scope: &AccountScope,
        key: &[u8],
    ) -> Result<Option<Vec<u8>>, StoreError>;
    fn put_encrypted(
        &self,
        scope: &AccountScope,
        key: &[u8],
        value: &[u8],
    ) -> Result<(), StoreError>;
}

pub trait VersionStore {
    fn head_version(
        &self,
        scope: &AccountScope,
        item_id: ItemId,
    ) -> Result<Option<u64>, StoreError>;
    fn put_version(
        &self,
        scope: &AccountScope,
        item_id: ItemId,
        version: u64,
        encrypted: &[u8],
    ) -> Result<(), StoreError>;
}

pub trait SyncLogStore {
    fn append_delta(
        &self,
        scope: &AccountScope,
        sequence: u64,
        signed_delta: &[u8],
    ) -> Result<(), StoreError>;
    fn delta_after(
        &self,
        scope: &AccountScope,
        sequence: u64,
        limit: usize,
    ) -> Result<Vec<Vec<u8>>, StoreError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{format, vec};

    #[test]
    fn pending_record_redacts_bytes_and_validates_metadata() {
        let record = PendingRequestRecord::new(1, b"encrypted-canary".to_vec()).unwrap();
        let debug = format!("{record:?}");
        assert!(debug.contains("encrypted_bytes"));
        assert!(!debug.contains("encrypted-canary"));
        assert_eq!(PendingRequestId::new(0), Err(StoreError::InvalidArgument));
        let request_id = PendingRequestId::new(1).unwrap();
        assert_eq!(
            PendingRequestKey::new(0, request_id),
            Err(StoreError::InvalidArgument)
        );
        let key = PendingRequestKey::new(7, request_id).unwrap();
        assert_eq!(key.session_id(), 7);
        assert_eq!(key.request_id(), request_id);
        assert_eq!(record.version(), 1);
        assert_eq!(record.encrypted(), b"encrypted-canary");
        assert_eq!(
            PendingRequestRecord::new(0, vec![1]),
            Err(StoreError::InvalidArgument)
        );
        assert_eq!(
            PendingRequestRecord::new(1, Vec::new()),
            Err(StoreError::InvalidArgument)
        );
        assert_eq!(
            PendingRequestRecord::new(1, vec![0; MAX_PENDING_REQUEST_BYTES + 1]),
            Err(StoreError::InvalidArgument)
        );
    }

    #[test]
    fn pending_page_validates_cursor_and_redacts_records() {
        let request_id = PendingRequestId::new(1).unwrap();
        let key = PendingRequestKey::new(7, request_id).unwrap();
        let record = PendingRequestRecord::new(1, b"page-secret".to_vec()).unwrap();
        let page = PendingRequestPage::new(vec![PendingRequestEntry::new(key, record)], Some(key))
            .unwrap();
        assert_eq!(page.entries().len(), 1);
        assert_eq!(page.next_after(), Some(key));
        assert!(!format!("{page:?}").contains("page-secret"));
        assert_eq!(
            PendingRequestPage::new(Vec::new(), Some(key)),
            Err(StoreError::InvalidArgument)
        );
        assert!(
            PendingRequestPage::new(Vec::new(), None)
                .unwrap()
                .entries()
                .is_empty()
        );
    }

    #[test]
    fn scope_separates_owner_and_environment() {
        let first = AccountScope::new([1; 16], OwnerKind::User, 7, 2, Environment::Production);
        let second = AccountScope::new([1; 16], OwnerKind::Bot, 7, 2, Environment::Production);
        let test = AccountScope::new([1; 16], OwnerKind::User, 7, 2, Environment::Test);
        assert_ne!(first, second);
        assert_ne!(first, test);
        assert!(test.is_test());
    }

    #[test]
    fn update_state_is_explicit() {
        let state = UpdateState {
            pts: 4,
            qts: 8,
            seq: 2,
            date: 10,
        };
        assert_eq!(
            state,
            UpdateState {
                pts: 4,
                qts: 8,
                seq: 2,
                date: 10
            }
        );
    }
}
