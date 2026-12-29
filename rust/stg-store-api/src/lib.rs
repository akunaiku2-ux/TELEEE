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
