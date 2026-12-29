#![forbid(unsafe_code)]

//! Account-scoped drive identifiers and bounded resume state.

use stg_store_api::{AccountScope, StoreError};

pub const MAX_PARTS: usize = 1_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FileId(pub [u8; 16]);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScopedFileId {
    pub scope: AccountScope,
    pub file_id: FileId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResumeSet {
    scope: AccountScope,
    completed: Vec<bool>,
}

impl ResumeSet {
    pub fn new(scope: AccountScope, part_count: usize) -> Result<Self, StoreError> {
        if part_count == 0 || part_count > MAX_PARTS {
            return Err(StoreError::InvalidArgument);
        }
        let mut completed = Vec::new();
        completed
            .try_reserve(part_count)
            .map_err(|_| StoreError::Backend)?;
        completed.resize(part_count, false);
        Ok(Self { scope, completed })
    }

    pub fn mark(&mut self, part: usize, complete: bool) -> Result<(), StoreError> {
        let slot = self.completed.get_mut(part).ok_or(StoreError::NotFound)?;
        *slot = complete;
        Ok(())
    }

    pub fn is_complete(&self, part: usize) -> Result<bool, StoreError> {
        self.completed
            .get(part)
            .copied()
            .ok_or(StoreError::NotFound)
    }

    pub fn completed_count(&self) -> usize {
        self.completed.iter().filter(|complete| **complete).count()
    }

    pub fn is_complete_file(&self) -> bool {
        self.completed.iter().all(|complete| *complete)
    }

    pub const fn scope(&self) -> &AccountScope {
        &self.scope
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stg_store_api::{Environment, OwnerKind};

    fn scope() -> AccountScope {
        AccountScope::new([3; 16], OwnerKind::User, 9, 2, Environment::Production)
    }

    #[test]
    fn resume_is_bounded_and_scoped() -> Result<(), StoreError> {
        let mut resume = ResumeSet::new(scope(), 3)?;
        resume.mark(0, true)?;
        resume.mark(2, true)?;
        assert_eq!(resume.completed_count(), 2);
        assert!(!resume.is_complete_file());
        resume.mark(1, true)?;
        assert!(resume.is_complete_file());
        assert_eq!(resume.mark(3, true), Err(StoreError::NotFound));
        assert!(ResumeSet::new(scope(), 0).is_err());
        Ok(())
    }
}
