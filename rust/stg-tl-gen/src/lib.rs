#![forbid(unsafe_code)]

//! Host-side schema profile, parser, validator, and generator types for G1.

mod metadata;
mod schema;

pub use schema::{
    Category, CrcException, CrcPolicy, CrcStatus, Definition, DefinitionChange, DefinitionEntry,
    Flag, LayerDiff, MAX_SCHEMA_BYTES, Parameter, ParameterKind, Schema, SchemaError, TypeRef,
    ValidationReport, canonicalize_definition, crc32_ieee, diff_schemas,
    diff_schemas_with_required_symbols, generate_constructor_metadata, generate_registry,
    parse_schema, transitive_closure,
};

use core::fmt;
use core::str::FromStr;

pub const PINNED_SCHEMA_LAYER: u32 = 237;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SchemaProfile {
    BotWorker,
    DriveOnly,
    ChatFull,
}

impl SchemaProfile {
    pub const ALL: [Self; 3] = [Self::BotWorker, Self::DriveOnly, Self::ChatFull];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BotWorker => "bot-worker",
            Self::DriveOnly => "drive-only",
            Self::ChatFull => "chat-full",
        }
    }

    /// Function roots introduced by this profile. The lists are deliberately
    /// explicit: a profile must fail at schema validation time if a pinned
    /// symbol disappears, rather than silently becoming smaller.
    pub const fn required_symbols(self) -> &'static [&'static str] {
        match self {
            Self::BotWorker => &[
                "req_pq_multi",
                "req_DH_params",
                "req_pq",
                "set_client_DH_params",
                "destroy_auth_key",
                "invokeAfterMsg",
                "invokeAfterMsgs",
                "initConnection",
                "invokeWithLayer",
                "invokeWithoutUpdates",
                "upload.saveFilePart",
                "upload.saveBigFilePart",
                "upload.getFile",
                "upload.getWebFile",
                "upload.getCdnFile",
                "upload.reuploadCdnFile",
                "upload.getCdnFileHashes",
                "upload.getFileHashes",
            ],
            Self::DriveOnly => &[
                "req_pq_multi",
                "req_DH_params",
                "req_pq",
                "set_client_DH_params",
                "destroy_auth_key",
                "invokeAfterMsg",
                "invokeAfterMsgs",
                "initConnection",
                "invokeWithLayer",
                "invokeWithoutUpdates",
                "upload.saveFilePart",
                "upload.saveBigFilePart",
                "upload.getFile",
                "upload.getWebFile",
                "upload.getCdnFile",
                "upload.reuploadCdnFile",
                "upload.getCdnFileHashes",
                "upload.getFileHashes",
                "auth.sendCode",
                "auth.signIn",
                "auth.checkPassword",
                "auth.exportAuthorization",
                "auth.importAuthorization",
                "auth.signUp",
                "auth.logOut",
                "auth.resendCode",
                "auth.cancelCode",
                "auth.requestPasswordRecovery",
                "auth.recoverPassword",
                "auth.importBotAuthorization",
                "auth.bindTempAuthKey",
                "auth.dropTempAuthKeys",
                "users.getUsers",
                "users.getFullUser",
                "messages.getDialogs",
                "messages.getHistory",
                "messages.getMessages",
                "messages.getChats",
                "messages.getFullChat",
                "messages.sendMessage",
                "messages.sendMedia",
                "messages.uploadMedia",
                "messages.editMessage",
                "messages.deleteMessages",
                "messages.readHistory",
                "messages.readMessageContents",
                "channels.getChannels",
                "channels.getFullChannel",
                "channels.getParticipants",
                "channels.getParticipant",
                "channels.editAdmin",
                "channels.editBanned",
                "channels.getAdminLog",
                "channels.readHistory",
                "channels.deleteMessages",
                "channels.readMessageContents",
                "updates.getState",
                "updates.getDifference",
                "updates.getChannelDifference",
                "help.getConfig",
                "help.getNearestDc",
                "help.getCdnConfig",
                "help.getAppConfig",
            ],
            Self::ChatFull => &[
                "req_pq_multi",
                "req_DH_params",
                "req_pq",
                "set_client_DH_params",
                "destroy_auth_key",
                "invokeAfterMsg",
                "invokeAfterMsgs",
                "initConnection",
                "invokeWithLayer",
                "invokeWithoutUpdates",
                "upload.saveFilePart",
                "upload.saveBigFilePart",
                "upload.getFile",
                "upload.getWebFile",
                "upload.getCdnFile",
                "upload.reuploadCdnFile",
                "upload.getCdnFileHashes",
                "upload.getFileHashes",
                "auth.sendCode",
                "auth.signIn",
                "auth.checkPassword",
                "auth.exportAuthorization",
                "auth.importAuthorization",
                "auth.signUp",
                "auth.logOut",
                "auth.resendCode",
                "auth.cancelCode",
                "auth.requestPasswordRecovery",
                "auth.recoverPassword",
                "auth.importBotAuthorization",
                "auth.bindTempAuthKey",
                "auth.dropTempAuthKeys",
                "users.getUsers",
                "users.getFullUser",
                "messages.getDialogs",
                "messages.getHistory",
                "messages.getMessages",
                "messages.getChats",
                "messages.getFullChat",
                "messages.sendMessage",
                "messages.sendMedia",
                "messages.uploadMedia",
                "messages.editMessage",
                "messages.deleteMessages",
                "messages.readHistory",
                "messages.readMessageContents",
                "channels.getChannels",
                "channels.getFullChannel",
                "channels.getParticipants",
                "channels.getParticipant",
                "channels.editAdmin",
                "channels.editBanned",
                "channels.getAdminLog",
                "channels.readHistory",
                "channels.deleteMessages",
                "channels.readMessageContents",
                "updates.getState",
                "updates.getDifference",
                "updates.getChannelDifference",
                "help.getConfig",
                "help.getNearestDc",
                "help.getCdnConfig",
                "help.getAppConfig",
                "contacts.getContacts",
                "contacts.importContacts",
                "contacts.deleteContacts",
                "contacts.search",
                "contacts.resolveUsername",
                "contacts.addContact",
                "contacts.deleteByPhones",
                "contacts.block",
                "contacts.unblock",
                "contacts.getBlocked",
                "contacts.getTopPeers",
                "contacts.getSaved",
                "contacts.updateContactNote",
                "messages.getPeerDialogs",
                "messages.saveDraft",
                "messages.getAllDrafts",
                "messages.clearAllDrafts",
                "messages.getDialogFilters",
                "messages.getSuggestedDialogFilters",
                "messages.updateDialogFilter",
                "messages.updateDialogFiltersOrder",
                "messages.toggleDialogPin",
                "messages.reorderPinnedDialogs",
                "messages.getPinnedDialogs",
                "messages.markDialogUnread",
                "messages.getDialogUnreadMarks",
                "messages.updatePinnedMessage",
                "messages.sendReaction",
                "messages.getMessagesReactions",
                "messages.getMessageReactionsList",
                "messages.readReactions",
                "messages.getAvailableReactions",
                "messages.getUnreadReactions",
                "messages.search",
                "messages.searchGlobal",
                "messages.searchSentMedia",
                "messages.getSearchCounters",
                "messages.getSearchResultsCalendar",
                "messages.getSearchResultsPositions",
                "messages.getStickers",
                "messages.getAllStickers",
                "messages.getStickerSet",
                "messages.getFeaturedStickers",
                "messages.getRecentStickers",
                "messages.getArchivedStickers",
                "messages.getAttachedStickers",
                "messages.searchStickerSets",
                "messages.getFavedStickers",
                "messages.faveSticker",
                "messages.getMyStickers",
                "messages.getEmojiStickers",
                "messages.getForumTopics",
                "messages.getForumTopicsByID",
                "messages.editForumTopic",
                "messages.updatePinnedForumTopic",
                "messages.reorderPinnedForumTopics",
                "messages.createForumTopic",
                "messages.deleteTopicHistory",
                "messages.getMessageReadParticipants",
                "messages.getScheduledHistory",
                "messages.getScheduledMessages",
                "messages.sendScheduledMessages",
                "messages.deleteScheduledMessages",
                "messages.forwardMessages",
                "messages.sendMultiMedia",
                "messages.getExtendedMedia",
                "messages.getDiscussionMessage",
                "messages.getCommonChats",
                "messages.getSavedDialogs",
                "messages.getSavedHistory",
                "messages.getPinnedSavedDialogs",
                "messages.readSavedHistory",
                "messages.deleteSavedHistory",
                "channels.searchPosts",
                "channels.getLeftChannels",
                "channels.getGroupsForDiscussion",
                "channels.getAdminedPublicChannels",
                "channels.getInactiveChannels",
                "channels.getSendAs",
                "channels.getMessageAuthor",
                "help.getSupport",
                "help.getInviteText",
                "help.getTermsOfServiceUpdate",
                "help.getDeepLinkInfo",
                "help.getUserInfo",
                "help.getPeerColors",
                "help.getPeerProfileColors",
            ],
        }
    }

    /// Abstract result-type roots. Unlike a constructor name, these roots expand
    /// to every constructor with the requested result type, including empty and
    /// forbidden variants. They are kept separate so function-root diagnostics
    /// remain unambiguous.
    pub const fn required_type_roots(self) -> &'static [&'static str] {
        match self {
            Self::BotWorker => &[
                "upload.File",
                "upload.CdnFile",
                "upload.WebFile",
                "FileHash",
            ],
            Self::DriveOnly => &[
                "upload.File",
                "upload.CdnFile",
                "upload.WebFile",
                "FileHash",
                "User",
                "Chat",
                "Peer",
                "InputPeer",
                "InputChannel",
                "Message",
                "MessageMedia",
                "Document",
                "Photo",
                "updates.State",
                "updates.Difference",
                "updates.ChannelDifference",
                "Config",
                "CdnConfig",
            ],
            Self::ChatFull => &[
                "upload.File",
                "upload.CdnFile",
                "upload.WebFile",
                "FileHash",
                "User",
                "Chat",
                "Peer",
                "InputPeer",
                "InputChannel",
                "InputUser",
                "InputDocument",
                "InputPhoto",
                "InputMessage",
                "InputNotifyPeer",
                "NotifyPeer",
                "Message",
                "MessageMedia",
                "MessageAction",
                "MessageEntity",
                "Document",
                "DocumentAttribute",
                "Photo",
                "Reaction",
                "DraftMessage",
                "ForumTopic",
                "StickerSet",
                "InputStickerSet",
                "ChatParticipant",
                "ChatParticipants",
                "channels.ChannelParticipants",
                "Update",
                "Updates",
                "Dialog",
                "DialogFilter",
                "DialogPeer",
                "InputDialogPeer",
                "updates.State",
                "updates.Difference",
                "updates.ChannelDifference",
                "messages.Messages",
                "messages.Dialogs",
                "messages.ChatFull",
                "messages.DialogFilters",
                "messages.Stickers",
                "messages.AllStickers",
                "messages.RecentStickers",
                "messages.FeaturedStickers",
                "messages.AvailableReactions",
                "messages.Reactions",
                "users.UserFull",
                "contacts.Contacts",
                "contacts.Found",
                "Config",
                "CdnConfig",
                "help.ConfigSimple",
            ],
        }
    }

    /// `chat-full` is the conservative full-schema profile: every pinned
    /// function is a root, in addition to the explicit roots returned here.
    pub const fn includes_all_functions(self) -> bool {
        matches!(self, Self::ChatFull)
    }

    /// Returns function and abstract-type roots in a stable order. Profiles are
    /// independent root sets; Cargo features can later union these sets without
    /// changing their wire semantics.
    pub fn roots(self) -> Vec<&'static str> {
        self.required_symbols()
            .iter()
            .copied()
            .chain(self.required_type_roots().iter().copied())
            .collect()
    }
}

impl fmt::Display for SchemaProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Computes the transitive constructor closure for a profile's required symbols.
/// Supply the API and MTProto schemas together when their type graphs are joined.
pub fn profile_closure<'a>(
    schemas: &[&'a Schema],
    profile: SchemaProfile,
) -> Result<Vec<&'a Definition>, SchemaError> {
    let mut roots: Vec<&'a str> = profile.roots();
    if profile.includes_all_functions() {
        for schema in schemas {
            roots.extend(
                schema
                    .definitions
                    .iter()
                    .filter(|definition| definition.category == Category::Function)
                    .map(|definition| definition.name.as_str()),
            );
        }
    }
    transitive_closure(schemas, &roots)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProfileError;

impl fmt::Display for ProfileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("unknown schema profile")
    }
}

impl FromStr for SchemaProfile {
    type Err = ProfileError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "bot-worker" => Ok(Self::BotWorker),
            "drive-only" => Ok(Self::DriveOnly),
            "chat-full" => Ok(Self::ChatFull),
            _ => Err(ProfileError),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LayerError;

impl fmt::Display for LayerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("schema layer does not match the pinned input")
    }
}

pub const fn validate_layer(layer: u32) -> Result<(), LayerError> {
    if layer != PINNED_SCHEMA_LAYER {
        Err(LayerError)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_are_stable_and_have_symbols() {
        for profile in SchemaProfile::ALL {
            assert_eq!(profile.to_string(), profile.as_str());
            assert!(!profile.required_symbols().is_empty());
            assert!(!profile.required_type_roots().is_empty());
            assert_eq!(
                profile.roots().len(),
                profile.required_symbols().len() + profile.required_type_roots().len()
            );
            assert_eq!(profile.as_str().parse::<SchemaProfile>(), Ok(profile));
        }
        assert!("unknown".parse::<SchemaProfile>().is_err());
    }

    #[test]
    fn layer_validation_fails_closed() {
        assert!(validate_layer(237).is_ok());
        assert!(validate_layer(0).is_err());
        assert!(validate_layer(236).is_err());
        assert!(validate_layer(238).is_err());
    }
}
