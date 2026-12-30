#![forbid(unsafe_code)]

//! Account-scoped chat and Ghost Chat contracts.
//!
//! G0 defines identity and envelope bounds. Messaging, key exchange, and
//! encryption are deliberately not implemented or reported as successful.

use stg_store_api::{AccountScope, StoreError};

pub const MAX_GHOST_RECIPIENTS: usize = 32;
pub const GHOST_ENVELOPE_VERSION: u8 = 1;
pub const CHAT_TARGET_WAVE: &str = "G3";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GhostChatMode {
    Disabled,
    Classical,
    Hybrid,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChatOperation {
    SendMessage,
    SendMedia,
    GhostChatHandshake,
    SharedClipboard,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChatError {
    InvalidArgument,
    ReadOnly,
    Integrity,
    NotImplemented {
        operation: ChatOperation,
        target_wave: &'static str,
    },
    Storage(StoreError),
}

impl From<StoreError> for ChatError {
    fn from(error: StoreError) -> Self {
        Self::Storage(error)
    }
}

impl core::fmt::Display for ChatError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidArgument => f.write_str("invalid chat argument"),
            Self::ReadOnly => f.write_str("chat is in safe read-only mode"),
            Self::Integrity => f.write_str("chat integrity check failed"),
            Self::NotImplemented {
                operation,
                target_wave,
            } => {
                write!(
                    f,
                    "chat operation is not implemented: {operation:?} (target {target_wave})"
                )
            }
            Self::Storage(error) => write!(f, "chat storage error: {error}"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChatScope {
    pub account: AccountScope,
    pub chat_id: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GhostEnvelopeHeader {
    pub version: u8,
    pub recipients: usize,
}

impl GhostEnvelopeHeader {
    pub fn new(mode: GhostChatMode, recipients: usize) -> Result<Self, ChatError> {
        if mode == GhostChatMode::Disabled || recipients == 0 || recipients > MAX_GHOST_RECIPIENTS {
            return Err(ChatError::InvalidArgument);
        }
        Ok(Self {
            version: GHOST_ENVELOPE_VERSION,
            recipients,
        })
    }

    pub fn validate_version(self) -> Result<(), ChatError> {
        if self.version != GHOST_ENVELOPE_VERSION {
            return Err(ChatError::InvalidArgument);
        }
        Ok(())
    }
}

pub fn not_implemented(operation: ChatOperation) -> ChatError {
    ChatError::NotImplemented {
        operation,
        target_wave: CHAT_TARGET_WAVE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stg_store_api::{Environment, OwnerKind};

    fn scope() -> AccountScope {
        AccountScope::new([5; 16], OwnerKind::User, 12, 2, Environment::Production)
    }

    #[test]
    fn ghost_envelope_is_versioned_and_bounded() -> Result<(), ChatError> {
        let header = GhostEnvelopeHeader::new(GhostChatMode::Hybrid, 2)?;
        assert_eq!(header.version, GHOST_ENVELOPE_VERSION);
        header.validate_version()?;
        assert_eq!(
            GhostEnvelopeHeader::new(GhostChatMode::Hybrid, 0),
            Err(ChatError::InvalidArgument)
        );
        assert_eq!(
            GhostEnvelopeHeader::new(GhostChatMode::Hybrid, MAX_GHOST_RECIPIENTS + 1),
            Err(ChatError::InvalidArgument)
        );
        Ok(())
    }

    #[test]
    fn chat_scope_contains_account_identity() {
        let chat = ChatScope {
            account: scope(),
            chat_id: 99,
        };
        assert_eq!(chat.account, scope());
        assert_eq!(
            not_implemented(ChatOperation::SendMessage),
            ChatError::NotImplemented {
                operation: ChatOperation::SendMessage,
                target_wave: "G3",
            }
        );
        assert_eq!(CHAT_TARGET_WAVE, "G3");
    }
}
