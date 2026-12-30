#![forbid(unsafe_code)]

//! Host-side schema profile, parser, validator, and generator types for G1.

mod schema;

pub use schema::{
    Category, CrcException, CrcPolicy, CrcStatus, Definition, DefinitionChange, DefinitionEntry,
    Flag, LayerDiff, MAX_SCHEMA_BYTES, Parameter, ParameterKind, Schema, SchemaError, TypeRef,
    ValidationReport, canonicalize_definition, crc32_ieee, diff_schemas,
    diff_schemas_with_required_symbols, generate_registry, parse_schema, transitive_closure,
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

    pub const fn required_symbols(self) -> &'static [&'static str] {
        match self {
            Self::BotWorker => &[
                "req_pq_multi",
                "req_DH_params",
                "upload.saveBigFilePart",
                "upload.getFile",
            ],
            Self::DriveOnly => &[
                "req_pq_multi",
                "messages.sendMessage",
                "upload.saveBigFilePart",
                "upload.getFile",
                "updates.getChannelDifference",
            ],
            Self::ChatFull => &[
                "req_pq_multi",
                "messages.getDialogs",
                "messages.sendMessage",
                "messages.getHistory",
                "updates.getDifference",
                "updates.getChannelDifference",
            ],
        }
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
    transitive_closure(schemas, profile.required_symbols())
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
