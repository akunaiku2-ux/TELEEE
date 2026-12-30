//! TL schema parsing, constructor-ID validation, deterministic registry generation,
//! and layer diffs.
//!
//! The parser deliberately retains each TL type expression as text. This avoids
//! losing bare/boxed, generic, repeated, and namespaced type information while the
//! typed Rust serializer is being built. Every active definition line is parsed;
//! comments and section directives are the only skipped lines.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use crate::SchemaProfile;

/// Maximum accepted schema size. The pinned API schema is well below this bound.
pub const MAX_SCHEMA_BYTES: usize = 4 * 1024 * 1024;
const MAX_TYPE_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Category {
    Type,
    Function,
}

impl Category {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Type => "type",
            Self::Function => "function",
        }
    }

    pub const fn rust_variant(self) -> &'static str {
        match self {
            Self::Type => "Type",
            Self::Function => "Function",
        }
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TypeRef {
    text: String,
}

impl TypeRef {
    fn parse(text: &str, line: usize) -> Result<Self, SchemaError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(invalid_line(line, "empty TL type expression"));
        }
        if text.contains('?') {
            return Err(invalid_line(line, "unexpected conditional marker in type"));
        }
        if text.len() > MAX_TYPE_BYTES {
            return Err(invalid_line(line, "TL type expression exceeds its bound"));
        }
        validate_type_syntax(text).map_err(|message| invalid_line(line, message))?;
        Ok(Self {
            text: text.to_string(),
        })
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Returns generic references written with the TL `!Name` marker.
    pub fn generic_references(&self) -> Vec<String> {
        let mut references = Vec::new();
        for (index, character) in self.text.char_indices() {
            if character != '!' {
                continue;
            }
            let rest = &self.text[index + 1..];
            let name: String = rest
                .chars()
                .take_while(|character| character.is_alphanumeric() || *character == '_')
                .collect();
            if !name.is_empty() {
                references.push(name);
            }
        }
        references
    }

    /// Returns the concrete and abstract type names mentioned by this expression.
    /// Generic variables are filtered by the owning definition during closure.
    fn type_references(&self) -> Vec<String> {
        let mut references = BTreeSet::new();
        let mut start = None;
        for (index, character) in self.text.char_indices() {
            if character.is_ascii_alphanumeric() || character == '_' || character == '.' {
                if start.is_none() {
                    start = Some(index);
                }
                continue;
            }
            if let Some(token_start) = start.take() {
                insert_type_reference(&mut references, &self.text[token_start..index]);
            }
        }
        if let Some(token_start) = start {
            insert_type_reference(&mut references, &self.text[token_start..]);
        }
        references.into_iter().collect()
    }
}

fn insert_type_reference(references: &mut BTreeSet<String>, token: &str) {
    if token.is_empty() || token.chars().all(|character| character.is_ascii_digit()) {
        return;
    }
    if token
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_alphabetic() || character == '_')
    {
        references.insert(token.to_string());
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Flag {
    pub name: String,
    pub index: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParameterKind {
    Value(TypeRef),
    Flags,
    Generic,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Parameter {
    pub name: Option<String>,
    pub kind: ParameterKind,
    pub flag: Option<Flag>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CrcStatus {
    Match,
    Computed,
    Mismatch,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Definition {
    pub name: String,
    pub category: Category,
    pub id: u32,
    pub computed_id: u32,
    pub explicit_id: bool,
    pub params: Vec<Parameter>,
    pub generic_params: Vec<String>,
    pub result: TypeRef,
    pub base: bool,
    pub canonical: String,
    pub line: usize,
}

impl Definition {
    pub fn crc_status(&self) -> CrcStatus {
        if !self.explicit_id {
            CrcStatus::Computed
        } else if self.id == self.computed_id {
            CrcStatus::Match
        } else {
            CrcStatus::Mismatch
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Schema {
    pub layer: Option<u32>,
    pub definitions: Vec<Definition>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CrcPolicy {
    /// Every explicit constructor ID must equal its computed CRC32.
    Strict,
    /// Accept only the five explicitly pinned legacy IDs, including their
    /// expected computed CRC values. Any other mismatch is an error.
    Pinned,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrcException {
    pub category: Category,
    pub name: String,
    pub id: u32,
    pub computed_id: u32,
    pub line: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidationReport {
    pub definitions: usize,
    pub crc_matches: usize,
    pub crc_computed: usize,
    pub legacy_exceptions: Vec<CrcException>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SchemaError {
    InputTooLarge {
        actual: usize,
        maximum: usize,
    },
    InvalidLine {
        line: usize,
        message: String,
    },
    InvalidLayer {
        line: usize,
    },
    DuplicateDefinition {
        name: String,
    },
    DuplicateConstructorId {
        id: u32,
        name: String,
    },
    UnknownGeneric {
        definition: String,
        name: String,
    },
    UnknownFlag {
        definition: String,
        flag: String,
    },
    UnknownDefinition {
        name: String,
    },
    UnknownType {
        name: String,
        definition: String,
        line: usize,
    },
    CrcMismatch {
        name: String,
        id: u32,
        computed_id: u32,
    },
}

impl fmt::Display for SchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputTooLarge { actual, maximum } => write!(
                f,
                "schema input is {actual} bytes; maximum is {maximum} bytes"
            ),
            Self::InvalidLine { line, message } => {
                write!(f, "invalid TL schema at line {line}: {message}")
            }
            Self::InvalidLayer { line } => write!(f, "invalid TL layer at line {line}"),
            Self::DuplicateDefinition { name } => {
                write!(f, "duplicate TL definition: {name}")
            }
            Self::DuplicateConstructorId { id, name } => {
                write!(f, "duplicate TL constructor ID #{id:08x} at {name}")
            }
            Self::UnknownGeneric { definition, name } => {
                write!(f, "undefined generic parameter {name} in {definition}")
            }
            Self::UnknownFlag { definition, flag } => {
                write!(f, "undefined flags field {flag} in {definition}")
            }
            Self::UnknownDefinition { name } => {
                write!(f, "unknown TL definition or profile symbol: {name}")
            }
            Self::UnknownType {
                name,
                definition,
                line,
            } => write!(
                f,
                "undefined TL type {name} referenced by {definition} at line {line}"
            ),
            Self::CrcMismatch {
                name,
                id,
                computed_id,
            } => write!(
                f,
                "constructor ID mismatch for {name}: explicit #{id:08x}, computed #{computed_id:08x}"
            ),
        }
    }
}

impl std::error::Error for SchemaError {}

fn invalid_line(line: usize, message: impl Into<String>) -> SchemaError {
    SchemaError::InvalidLine {
        line,
        message: message.into(),
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.split('.').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|character| character.is_alphanumeric() || character == '_')
        })
}

fn validate_type_syntax(text: &str) -> Result<(), &'static str> {
    let mut square = 0_i32;
    let mut angle = 0_i32;
    let mut brace = 0_i32;
    let mut paren = 0_i32;
    for character in text.chars() {
        match character {
            '[' => square += 1,
            ']' => square -= 1,
            '<' => angle += 1,
            '>' => angle -= 1,
            '{' => brace += 1,
            '}' => brace -= 1,
            '(' => paren += 1,
            ')' => paren -= 1,
            _ => {}
        }
        if square < 0 || angle < 0 || brace < 0 || paren < 0 {
            return Err("unbalanced TL type expression");
        }
        if !(character.is_alphanumeric()
            || character.is_whitespace()
            || matches!(
                character,
                '_' | '.'
                    | ':'
                    | '!'
                    | '%'
                    | '*'
                    | '?'
                    | '['
                    | ']'
                    | '<'
                    | '>'
                    | '{'
                    | '}'
                    | '('
                    | ')'
            ))
        {
            return Err("unsupported character in TL type expression");
        }
    }
    if square != 0 || angle != 0 || brace != 0 || paren != 0 {
        return Err("unbalanced TL type expression");
    }
    Ok(())
}

/// Tokenizes a definition's left side without splitting repeated types such as
/// `4*[ int ]` or generic arguments such as `Vector<Vector<T>>`.
fn tokenize(input: &str) -> Result<Vec<String>, &'static str> {
    let mut tokens = Vec::new();
    let mut start = None;
    let mut square = 0_i32;
    let mut angle = 0_i32;
    let mut brace = 0_i32;
    let mut paren = 0_i32;
    for (index, byte) in input.bytes().enumerate() {
        let whitespace = byte.is_ascii_whitespace();
        if start.is_none() {
            if whitespace {
                continue;
            }
            start = Some(index);
        } else if whitespace && square == 0 && angle == 0 && brace == 0 && paren == 0 {
            if let Some(token_start) = start {
                tokens.push(input[token_start..index].to_string());
            }
            start = None;
            continue;
        }
        match byte {
            b'[' => square += 1,
            b']' => square -= 1,
            b'<' => angle += 1,
            b'>' => angle -= 1,
            b'{' => brace += 1,
            b'}' => brace -= 1,
            b'(' => paren += 1,
            b')' => paren -= 1,
            _ => {}
        }
        if square < 0 || angle < 0 || brace < 0 || paren < 0 {
            return Err("unbalanced definition tokens");
        }
    }
    if let Some(token_start) = start {
        tokens.push(input[token_start..].to_string());
    }
    if square != 0 || angle != 0 || brace != 0 || paren != 0 {
        return Err("unbalanced definition tokens");
    }
    Ok(tokens)
}

fn parse_flag(text: &str, line: usize) -> Result<Flag, SchemaError> {
    let Some((name, index)) = text.split_once('.') else {
        return Err(invalid_line(line, "conditional field has no flag index"));
    };
    if !valid_name(name) || index.contains('.') {
        return Err(invalid_line(line, "invalid conditional flag"));
    }
    let index = index
        .parse::<u8>()
        .map_err(|_| invalid_line(line, "invalid conditional flag index"))?;
    if index > 31 {
        return Err(invalid_line(line, "conditional flag index exceeds 31"));
    }
    Ok(Flag {
        name: name.to_string(),
        index,
    })
}

fn split_conditional(text: &str, line: usize) -> Result<Option<(&str, &str)>, SchemaError> {
    let mut square = 0_i32;
    let mut angle = 0_i32;
    let mut brace = 0_i32;
    let mut paren = 0_i32;
    for (index, character) in text.char_indices() {
        match character {
            '[' => square += 1,
            ']' => square -= 1,
            '<' => angle += 1,
            '>' => angle -= 1,
            '{' => brace += 1,
            '}' => brace -= 1,
            '(' => paren += 1,
            ')' => paren -= 1,
            '?' if square == 0 && angle == 0 && brace == 0 && paren == 0 => {
                return Ok(Some((&text[..index], &text[index + 1..])));
            }
            _ => {}
        }
        if square < 0 || angle < 0 || brace < 0 || paren < 0 {
            return Err(invalid_line(line, "unbalanced conditional type"));
        }
    }
    Ok(None)
}

fn parse_parameters(tokens: &[String], line: usize) -> Result<(Vec<Parameter>, bool), SchemaError> {
    let mut parameters = Vec::new();
    let mut base = false;
    for token in tokens {
        if token == "?" {
            if base {
                return Err(invalid_line(line, "duplicate base-type marker"));
            }
            base = true;
            continue;
        }
        if let Some(name) = token
            .strip_prefix('{')
            .and_then(|value| value.strip_suffix(":Type}"))
        {
            if !valid_name(name) {
                return Err(invalid_line(line, "invalid generic parameter"));
            }
            parameters.push(Parameter {
                name: Some(name.to_string()),
                kind: ParameterKind::Generic,
                flag: None,
            });
            continue;
        }
        if token == "#" {
            parameters.push(Parameter {
                name: None,
                kind: ParameterKind::Flags,
                flag: None,
            });
            continue;
        }
        let (name, type_text) = match token.split_once(':') {
            Some((name, type_text)) => {
                if !valid_name(name) {
                    return Err(invalid_line(line, "invalid parameter name"));
                }
                (Some(name.to_string()), type_text)
            }
            None => (None, token.as_str()),
        };
        if type_text == "#" {
            parameters.push(Parameter {
                name,
                kind: ParameterKind::Flags,
                flag: None,
            });
            continue;
        }
        let (flag, type_text) = match split_conditional(type_text, line)? {
            Some((flag, type_text)) => {
                if type_text.contains('?') {
                    return Err(invalid_line(line, "multiple conditional markers"));
                }
                (Some(parse_flag(flag, line)?), type_text)
            }
            None => (None, type_text),
        };
        let type_ref = TypeRef::parse(type_text, line)?;
        parameters.push(Parameter {
            name,
            kind: ParameterKind::Value(type_ref),
            flag,
        });
    }
    Ok((parameters, base))
}

/// Canonicalizes a TL definition using Telegram's constructor-ID rules:
/// constructor IDs and punctuation are removed, `bytes` is normalized to
/// `string`, optional `?true` fields are omitted, and whitespace is normalized.
pub fn canonicalize_definition(line: &str) -> String {
    let characters: Vec<char> = line.chars().collect();
    let mut protected = String::with_capacity(line.len());
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        if matches!(character, '%' | '!' | '$')
            && index + 1 < characters.len()
            && matches!(characters[index + 1], '{' | '}' | '(' | ')' | '<' | '>')
        {
            protected.push(character);
            index += 2;
            continue;
        }
        protected.push(character);
        index += 1;
    }
    let characters: Vec<char> = protected.chars().collect();
    let mut without_id = String::with_capacity(line.len());
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        if character == '#'
            && index + 1 < characters.len()
            && characters[index + 1].is_ascii_alphanumeric()
        {
            without_id.push(' ');
            index += 1;
            while index < characters.len() && characters[index].is_ascii_alphanumeric() {
                index += 1;
            }
            continue;
        }
        if matches!(character, '{' | '}' | '(' | ')' | '<' | '>' | ';') {
            without_id.push(' ');
        } else {
            without_id.push(character);
        }
        index += 1;
    }

    let bracketed: Vec<char> = without_id.chars().collect();
    let mut spaced = String::with_capacity(without_id.len() + 8);
    let mut index = 0;
    while index < bracketed.len() {
        let relative_end = if bracketed[index] == '[' {
            bracketed[index + 1..]
                .iter()
                .position(|character| *character == ']')
        } else {
            None
        };
        if let Some(relative_end) = relative_end.filter(|end| *end > 0) {
            spaced.push('[');
            spaced.push(' ');
            for character in &bracketed[index + 1..index + 1 + relative_end] {
                spaced.push(*character);
            }
            spaced.push(' ');
            spaced.push(']');
            index += relative_end + 2;
            continue;
        }
        spaced.push(bracketed[index]);
        index += 1;
    }

    let normalized = spaced
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(":bytes", ":string")
        .replace("?bytes", "?string");
    normalized
        .split(' ')
        .filter(|token| !token.ends_with("?true"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// CRC-32/ISO-HDLC (the IEEE polynomial used by Telegram constructor IDs).
pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = if crc & 1 == 1 { 0xffff_ffff_u32 } else { 0 };
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

fn parse_definition(
    line: &str,
    category: Category,
    line_number: usize,
) -> Result<Definition, SchemaError> {
    let Some(body) = line.strip_suffix(';') else {
        return Err(invalid_line(line_number, "definition must end with ';'"));
    };
    if body.contains(';') {
        return Err(invalid_line(
            line_number,
            "unexpected semicolon in definition",
        ));
    }
    let Some((left, right)) = body.split_once('=') else {
        return Err(invalid_line(line_number, "definition has no '='"));
    };
    if right.contains('=') {
        return Err(invalid_line(line_number, "multiple '=' in definition"));
    }
    let tokens = tokenize(left.trim()).map_err(|message| invalid_line(line_number, message))?;
    let Some(first) = tokens.first() else {
        return Err(invalid_line(line_number, "missing constructor name"));
    };
    let (name, explicit_id) = match first.split_once('#') {
        Some((name, id)) => {
            if id.is_empty() || id.len() > 8 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(invalid_line(line_number, "invalid constructor ID"));
            }
            let id = u32::from_str_radix(id, 16)
                .map_err(|_| invalid_line(line_number, "invalid constructor ID"))?;
            (name, Some(id))
        }
        None => (first.as_str(), None),
    };
    if !valid_name(name) {
        return Err(invalid_line(line_number, "invalid constructor name"));
    }
    let (params, base) = parse_parameters(&tokens[1..], line_number)?;
    let mut generic_params = Vec::new();
    for parameter in &params {
        if let (ParameterKind::Generic, Some(name)) = (&parameter.kind, &parameter.name) {
            generic_params.push(name.clone());
        }
    }
    let result = TypeRef::parse(right.trim(), line_number)?;
    let canonical = canonicalize_definition(line);
    let computed_id = crc32_ieee(canonical.as_bytes());
    let id = explicit_id.unwrap_or(computed_id);
    Ok(Definition {
        name: name.to_string(),
        category,
        id,
        computed_id,
        explicit_id: explicit_id.is_some(),
        params,
        generic_params,
        result,
        base,
        canonical,
        line: line_number,
    })
}

fn parse_layer_comment(line: &str) -> Option<Result<u32, ()>> {
    let body = line.trim_start_matches('/').trim_start();
    for prefix in ["LAYER ", "Layer:", "Layer ", "layer ", "layer:"] {
        if let Some(value) = body.strip_prefix(prefix) {
            return Some(value.trim().parse::<u32>().map_err(|_| ()));
        }
    }
    None
}

/// Parses all active definitions in one TL schema. Semantic and CRC validation
/// are intentionally separate so callers can choose strict or pinned policy.
pub fn parse_schema(input: &str) -> Result<Schema, SchemaError> {
    if input.len() > MAX_SCHEMA_BYTES {
        return Err(SchemaError::InputTooLarge {
            actual: input.len(),
            maximum: MAX_SCHEMA_BYTES,
        });
    }
    let mut schema = Schema {
        layer: None,
        definitions: Vec::new(),
    };
    let mut category = Category::Type;
    for (index, raw_line) in input.split('\n').enumerate() {
        let line_number = index + 1;
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(layer) = parse_layer_comment(line) {
            let layer = layer.map_err(|_| SchemaError::InvalidLayer { line: line_number })?;
            if schema.layer.is_some_and(|current| current != layer) {
                return Err(invalid_line(line_number, "conflicting TL layer markers"));
            }
            schema.layer = Some(layer);
            continue;
        }
        if line.starts_with("//") {
            continue;
        }
        match line {
            "---types---" => {
                category = Category::Type;
                continue;
            }
            "---functions---" => {
                category = Category::Function;
                continue;
            }
            _ => {}
        }
        schema
            .definitions
            .push(parse_definition(line, category, line_number)?);
    }
    Ok(schema)
}

const PINNED_LEGACY_CRC_EXCEPTIONS: &[(Category, &str, u32, u32)] = &[
    (Category::Type, "ipPortSecret", 0x3798_2646, 0x402d_9b47),
    (Category::Type, "accessPointRule", 0x4679_b65f, 0x0206_34ce),
    (
        Category::Type,
        "help.configSimple",
        0x5a59_2a6c,
        0x066d_2808,
    ),
    (
        Category::Type,
        "inputPeerPhotoFileLocationLegacy",
        0x27d6_9997,
        0xa8f0_f7a0,
    ),
    (
        Category::Type,
        "inputStickerSetThumbLegacy",
        0x0dba_eae9,
        0xb0ef_f77b,
    ),
];

fn is_pinned_legacy_exception(definition: &Definition) -> bool {
    PINNED_LEGACY_CRC_EXCEPTIONS
        .iter()
        .any(|(category, name, id, computed)| {
            *category == definition.category
                && definition.name.as_str() == *name
                && *id == definition.id
                && *computed == definition.computed_id
        })
}

impl Schema {
    /// Validates names, IDs, flags, generic references, and constructor CRCs.
    pub fn validate(&self, policy: CrcPolicy) -> Result<ValidationReport, SchemaError> {
        let mut names = BTreeSet::new();
        let mut ids = BTreeMap::new();
        let mut report = ValidationReport {
            definitions: self.definitions.len(),
            crc_matches: 0,
            crc_computed: 0,
            legacy_exceptions: Vec::new(),
        };
        for definition in &self.definitions {
            if !names.insert((definition.category, definition.name.clone())) {
                return Err(SchemaError::DuplicateDefinition {
                    name: definition.name.clone(),
                });
            }
            if let Some(previous) = ids.insert(definition.id, definition.name.clone()) {
                return Err(SchemaError::DuplicateConstructorId {
                    id: definition.id,
                    name: previous,
                });
            }
            let mut generic_names = BTreeSet::new();
            for name in &definition.generic_params {
                if !generic_names.insert(name.clone()) {
                    return Err(invalid_line(definition.line, "duplicate generic parameter"));
                }
            }
            let mut flags = BTreeSet::new();
            for parameter in &definition.params {
                if let (ParameterKind::Flags, Some(name)) = (&parameter.kind, &parameter.name) {
                    flags.insert(name.clone());
                }
            }
            for parameter in &definition.params {
                if let Some(flag) = parameter
                    .flag
                    .as_ref()
                    .filter(|flag| !flags.contains(&flag.name))
                {
                    return Err(SchemaError::UnknownFlag {
                        definition: definition.name.clone(),
                        flag: flag.name.clone(),
                    });
                }
                if let ParameterKind::Value(type_ref) = &parameter.kind {
                    for name in type_ref.generic_references() {
                        if !generic_names.contains(&name) {
                            return Err(SchemaError::UnknownGeneric {
                                definition: definition.name.clone(),
                                name,
                            });
                        }
                    }
                }
            }
            for name in definition.result.generic_references() {
                if !generic_names.contains(&name) {
                    return Err(SchemaError::UnknownGeneric {
                        definition: definition.name.clone(),
                        name,
                    });
                }
            }
            match definition.crc_status() {
                CrcStatus::Match => report.crc_matches += 1,
                CrcStatus::Computed => report.crc_computed += 1,
                CrcStatus::Mismatch => {
                    if policy == CrcPolicy::Strict || !is_pinned_legacy_exception(definition) {
                        return Err(SchemaError::CrcMismatch {
                            name: definition.name.clone(),
                            id: definition.id,
                            computed_id: definition.computed_id,
                        });
                    }
                    report.legacy_exceptions.push(CrcException {
                        category: definition.category,
                        name: definition.name.clone(),
                        id: definition.id,
                        computed_id: definition.computed_id,
                        line: definition.line,
                    });
                }
            }
        }
        Ok(report)
    }

    pub fn find(&self, name: &str) -> Option<&Definition> {
        self.definitions
            .iter()
            .find(|definition| definition.name.as_str() == name)
    }
}

type DefinitionKey = (Category, String);

fn referenced_types(definition: &Definition) -> Vec<String> {
    let mut references = BTreeSet::new();
    for parameter in &definition.params {
        if let ParameterKind::Value(type_ref) = &parameter.kind {
            references.extend(type_ref.type_references());
        }
    }
    references.extend(definition.result.type_references());
    references.retain(|name| !definition.generic_params.contains(name));
    references.into_iter().collect()
}

fn matching_type_keys(
    definitions: &BTreeMap<DefinitionKey, &'_ Definition>,
    by_result: &BTreeMap<String, BTreeSet<DefinitionKey>>,
    reference: &str,
) -> BTreeSet<DefinitionKey> {
    let mut matches = BTreeSet::new();
    let name_key = (Category::Type, reference.to_string());
    if let Some((key, _)) = definitions.get_key_value(&name_key) {
        matches.insert(key.clone());
    }
    if let Some(keys) = by_result.get(reference) {
        matches.extend(keys.iter().cloned());
    }
    matches
}

/// Computes the transitive constructor closure for roots across one or more
/// schemas. API and MTProto inputs should be supplied together when their type
/// graphs refer to one another. All constructors with a referenced result type
/// are included, not only a constructor whose name equals that result type. A
/// root that names an abstract result type is expanded to all of its variants;
/// exact function and constructor names retain their existing behavior.
/// Each definition is scheduled once so dense graphs cannot duplicate queue work.
pub fn transitive_closure<'a>(
    schemas: &[&'a Schema],
    roots: &[&str],
) -> Result<Vec<&'a Definition>, SchemaError> {
    for schema in schemas {
        schema.validate(CrcPolicy::Pinned)?;
    }
    let mut definitions: BTreeMap<DefinitionKey, &'a Definition> = BTreeMap::new();
    for schema in schemas {
        for definition in &schema.definitions {
            let key = (definition.category, definition.name.clone());
            if let Some(previous) = definitions.get(&key) {
                if !same_definition_semantics(previous, definition) {
                    return Err(SchemaError::DuplicateDefinition {
                        name: definition.name.clone(),
                    });
                }
                // Explicit IDs are preferred when an API schema and its MTProto
                // companion describe the same constructor with different syntax.
                if definition.explicit_id && !previous.explicit_id {
                    definitions.insert(key, definition);
                }
            } else {
                definitions.insert(key, definition);
            }
        }
    }

    let mut by_result: BTreeMap<String, BTreeSet<DefinitionKey>> = BTreeMap::new();
    for (key, definition) in &definitions {
        if definition.category == Category::Type {
            let mut references = definition.result.type_references();
            references.retain(|name| !definition.generic_params.contains(name));
            for reference in references {
                by_result.entry(reference).or_default().insert(key.clone());
            }
        }
    }

    let mut queue = VecDeque::new();
    let mut seen = BTreeSet::new();
    for root in roots {
        let function_key = (Category::Function, (*root).to_string());
        let type_key = (Category::Type, (*root).to_string());
        if definitions.contains_key(&function_key) {
            if seen.insert(function_key.clone()) {
                queue.push_back(function_key);
            }
            continue;
        }
        if definitions.contains_key(&type_key) {
            if seen.insert(type_key.clone()) {
                queue.push_back(type_key);
            }
            continue;
        }
        // A root may name an abstract result type rather than one constructor.
        // Expand it to every variant before traversing the graph. This is what
        // keeps empty/forbidden and service-message variants in a profile.
        let variants = by_result.get(*root).cloned().unwrap_or_default();
        if variants.is_empty() {
            return Err(SchemaError::UnknownDefinition {
                name: (*root).to_string(),
            });
        }
        for key in variants {
            if seen.insert(key.clone()) {
                queue.push_back(key);
            }
        }
    }

    while let Some(key) = queue.pop_front() {
        let Some(definition) = definitions.get(&key) else {
            continue;
        };
        for reference in referenced_types(definition) {
            let mut matches = matching_type_keys(&definitions, &by_result, &reference);
            if matches.is_empty() && reference == "bytes" {
                matches = matching_type_keys(&definitions, &by_result, "string");
            }
            if matches.is_empty() {
                return Err(SchemaError::UnknownType {
                    name: reference,
                    definition: definition.name.clone(),
                    line: definition.line,
                });
            }
            for key in matches {
                if seen.insert(key.clone()) {
                    queue.push_back(key);
                }
            }
        }
    }

    let mut output = Vec::with_capacity(seen.len());
    for key in seen {
        if let Some(definition) = definitions.get(&key) {
            output.push(*definition);
        }
    }
    Ok(output)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DefinitionEntry {
    pub category: Category,
    pub name: &'static str,
    pub id: u32,
    pub computed_id: u32,
    pub explicit_id: bool,
    pub canonical: &'static str,
}

fn rust_string(value: &str) -> String {
    let mut output = String::new();
    for character in value.chars() {
        match character {
            '\\' => output.push_str("\\\\"),
            '"' => output.push_str("\\\""),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character.is_control() => {
                output.push_str(&format!("\\u{{{:x}}}", character as u32));
            }
            character => output.push(character),
        }
    }
    output
}

/// Generates a deterministic Rust constructor registry. The input order does
/// not affect output; entries are sorted by category and fully qualified name.
pub fn generate_registry(schema: &Schema) -> Result<String, SchemaError> {
    schema.validate(CrcPolicy::Pinned)?;
    let mut definitions: Vec<&Definition> = schema.definitions.iter().collect();
    definitions.sort_by(|left, right| {
        left.category
            .cmp(&right.category)
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.id.cmp(&right.id))
    });
    let layer = match schema.layer {
        Some(layer) => format!("Some({layer})"),
        None => "None".to_string(),
    };
    let mut output = String::from(
        "// @generated by stg-tl-gen; do not edit.\n\
         use stg_tl_gen::{Category, DefinitionEntry};\n\n",
    );
    output.push_str(&format!("pub const SCHEMA_LAYER: Option<u32> = {layer};\n"));
    output.push_str(&format!(
        "pub const DEFINITION_COUNT: usize = {};\n\n",
        definitions.len()
    ));
    output.push_str("pub static DEFINITIONS: &[DefinitionEntry] = &[\n");
    for definition in definitions {
        output.push_str("    DefinitionEntry {\n");
        output.push_str(&format!(
            "        category: Category::{},\n",
            definition.category.rust_variant()
        ));
        output.push_str(&format!(
            "        name: \"{}\",\n",
            rust_string(&definition.name)
        ));
        output.push_str(&format!("        id: 0x{:08x},\n", definition.id));
        output.push_str(&format!(
            "        computed_id: 0x{:08x},\n",
            definition.computed_id
        ));
        output.push_str(&format!(
            "        explicit_id: {},\n",
            definition.explicit_id
        ));
        output.push_str(&format!(
            "        canonical: \"{}\",\n",
            rust_string(&definition.canonical)
        ));
        output.push_str("    },\n");
    }
    output.push_str("];\n");
    Ok(output)
}

fn insert_metadata_definition<'a>(
    definitions: &mut BTreeMap<DefinitionKey, &'a Definition>,
    definition: &'a Definition,
) -> Result<(), SchemaError> {
    let key = (definition.category, definition.name.clone());
    if let Some(previous) = definitions.get(&key) {
        if !same_definition_semantics(previous, definition) {
            return Err(SchemaError::DuplicateDefinition {
                name: definition.name.clone(),
            });
        }
        if definition.explicit_id && !previous.explicit_id {
            definitions.insert(key, definition);
        }
    } else {
        definitions.insert(key, definition);
    }
    Ok(())
}

/// Generates the small, no_std-compatible constructor metadata consumed by the
/// runtime build script. This is intentionally not a typed field serializer:
/// it records constructor identity and CRC while preserving the runtime's
/// explicit primitive/vector codec boundary.
pub fn generate_constructor_metadata<'a>(
    schemas: &[&'a Schema],
    profiles: &[SchemaProfile],
    always: &[&str],
) -> Result<String, SchemaError> {
    for schema in schemas {
        schema.validate(CrcPolicy::Pinned)?;
    }
    let mut definitions: BTreeMap<DefinitionKey, &'a Definition> = BTreeMap::new();
    for name in always {
        let mut found = false;
        for schema in schemas {
            for definition in &schema.definitions {
                if definition.name.as_str() == *name {
                    found = true;
                    insert_metadata_definition(&mut definitions, definition)?;
                }
            }
        }
        if !found {
            return Err(SchemaError::UnknownDefinition {
                name: (*name).to_string(),
            });
        }
    }
    for profile in profiles {
        for definition in crate::profile_closure(schemas, *profile)? {
            insert_metadata_definition(&mut definitions, definition)?;
        }
    }

    // A constructor ID is the wire lookup key. Silently choosing one of two
    // different constructors would make decoding ambiguous.
    let mut ids: BTreeMap<u32, &Definition> = BTreeMap::new();
    for &definition in definitions.values() {
        match ids.insert(definition.id, definition) {
            Some(previous)
                if previous.category != definition.category
                    || previous.name.as_str() != definition.name.as_str() =>
            {
                return Err(SchemaError::DuplicateConstructorId {
                    id: definition.id,
                    name: definition.name.clone(),
                });
            }
            _ => {}
        }
    }

    let mut profile_names: Vec<&str> = profiles.iter().map(|profile| profile.as_str()).collect();
    profile_names.sort_unstable();
    profile_names.dedup();
    let mut output = String::from(
        "// @generated by stg-tl-gen; do not edit.\n\
         #[derive(Clone, Copy, Debug, Eq, PartialEq)]\n\
         pub enum GeneratedCategory { Type, Function }\n\n\
         #[derive(Clone, Copy, Debug, Eq, PartialEq)]\n\
         pub struct GeneratedConstructor {\n\
             pub category: GeneratedCategory,\n\
             pub name: &'static str,\n\
             pub id: u32,\n\
             pub computed_id: u32,\n\
             pub explicit_id: bool,\n\
         }\n\n",
    );
    output.push_str(&format!(
        "pub const GENERATED_CONSTRUCTOR_COUNT: usize = {};\n",
        definitions.len()
    ));
    output.push_str(&format!(
        "pub const GENERATED_PROFILE_COUNT: usize = {};\n",
        profile_names.len()
    ));
    output.push_str("pub static GENERATED_PROFILES: &[&str] = &[");
    for name in profile_names {
        output.push_str(&format!(" \"{name}\","));
    }
    output.push_str(" ];\n\n");
    output.push_str("pub static GENERATED_CONSTRUCTORS: &[GeneratedConstructor] = &[\n");
    for &definition in definitions.values() {
        output.push_str("    GeneratedConstructor {\n");
        output.push_str(&format!(
            "        category: GeneratedCategory::{},\n",
            definition.category.rust_variant()
        ));
        output.push_str(&format!(
            "        name: \"{}\",\n",
            rust_string(&definition.name)
        ));
        output.push_str(&format!("        id: 0x{:08x},\n", definition.id));
        output.push_str(&format!(
            "        computed_id: 0x{:08x},\n",
            definition.computed_id
        ));
        output.push_str(&format!(
            "        explicit_id: {},\n",
            definition.explicit_id
        ));
        output.push_str("    },\n");
    }
    output.push_str("];\n\n");
    output.push_str(
        r#"pub fn generated_constructor_by_id(id: u32) -> Option<&'static GeneratedConstructor> {
    for constructor in GENERATED_CONSTRUCTORS {
        if constructor.id == id {
            return Some(constructor);
        }
    }
    None
}

pub fn generated_constructor_by_name(name: &str) -> Option<&'static GeneratedConstructor> {
    for constructor in GENERATED_CONSTRUCTORS {
        if constructor.name == name {
            return Some(constructor);
        }
    }
    None
}
"#,
    );
    Ok(output)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DefinitionChange {
    pub category: Category,
    pub name: String,
    pub old_id: Option<u32>,
    pub new_id: Option<u32>,
}

fn id_or_zero(id: Option<u32>) -> u32 {
    id.unwrap_or(0)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayerDiff {
    pub old_layer: Option<u32>,
    pub new_layer: Option<u32>,
    pub added: Vec<DefinitionChange>,
    pub removed: Vec<DefinitionChange>,
    pub changed: Vec<DefinitionChange>,
    pub missing_required_symbols: Vec<String>,
}

impl LayerDiff {
    pub fn render(&self) -> String {
        let layer = |layer: Option<u32>| match layer {
            Some(layer) => layer.to_string(),
            None => "none".to_string(),
        };
        let mut lines = vec![format!(
            "layer {} -> {}",
            layer(self.old_layer),
            layer(self.new_layer)
        )];
        for change in &self.added {
            lines.push(format!(
                "+ {} {}#{:08x}",
                change.category,
                change.name,
                id_or_zero(change.new_id)
            ));
        }
        for change in &self.removed {
            lines.push(format!(
                "- {} {}#{:08x}",
                change.category,
                change.name,
                id_or_zero(change.old_id)
            ));
        }
        for change in &self.changed {
            match (change.old_id, change.new_id) {
                (Some(old_id), Some(new_id)) if old_id != new_id => lines.push(format!(
                    "~ {} {}#{:08x} -> #{:08x}",
                    change.category, change.name, old_id, new_id
                )),
                _ => lines.push(format!(
                    "~ {} {}#{:08x} (definition changed)",
                    change.category,
                    change.name,
                    id_or_zero(change.new_id)
                )),
            }
        }
        for symbol in &self.missing_required_symbols {
            lines.push(format!("! missing required symbol {symbol}"));
        }
        lines.push(String::new());
        lines.join("\n")
    }
}

fn same_definition_semantics(left: &Definition, right: &Definition) -> bool {
    left.id == right.id
        && left.computed_id == right.computed_id
        && left.params == right.params
        && left.generic_params == right.generic_params
        && left.result == right.result
        && left.base == right.base
        && left.canonical == right.canonical
}

/// Computes a deterministic layer/definition diff after validating both inputs.
pub fn diff_schemas(old: &Schema, new: &Schema) -> Result<LayerDiff, SchemaError> {
    diff_schemas_with_required_symbols(old, new, &[], &[])
}

/// Computes a layer diff and reports required function symbols absent from the
/// new schema or its companion schemas. The companion inputs are used only for
/// symbol lookup; the definition diff itself remains between `old` and `new`.
pub fn diff_schemas_with_required_symbols(
    old: &Schema,
    new: &Schema,
    required_symbols: &[&str],
    companions: &[&Schema],
) -> Result<LayerDiff, SchemaError> {
    old.validate(CrcPolicy::Pinned)?;
    new.validate(CrcPolicy::Pinned)?;
    for schema in companions {
        schema.validate(CrcPolicy::Pinned)?;
    }
    let mut old_definitions = BTreeMap::new();
    for definition in &old.definitions {
        old_definitions.insert((definition.category, definition.name.clone()), definition);
    }
    let mut new_definitions = BTreeMap::new();
    for definition in &new.definitions {
        new_definitions.insert((definition.category, definition.name.clone()), definition);
    }
    let mut diff = LayerDiff {
        old_layer: old.layer,
        new_layer: new.layer,
        added: Vec::new(),
        removed: Vec::new(),
        changed: Vec::new(),
        missing_required_symbols: Vec::new(),
    };
    for (key, old_definition) in &old_definitions {
        match new_definitions.get(key) {
            None => diff.removed.push(DefinitionChange {
                category: old_definition.category,
                name: old_definition.name.clone(),
                old_id: Some(old_definition.id),
                new_id: None,
            }),
            Some(new_definition)
                if !same_definition_semantics(old_definition, new_definition)
                    || old_definition.explicit_id != new_definition.explicit_id =>
            {
                diff.changed.push(DefinitionChange {
                    category: old_definition.category,
                    name: old_definition.name.clone(),
                    old_id: Some(old_definition.id),
                    new_id: Some(new_definition.id),
                });
            }
            Some(_) => {}
        }
    }
    for (key, new_definition) in &new_definitions {
        if !old_definitions.contains_key(key) {
            diff.added.push(DefinitionChange {
                category: new_definition.category,
                name: new_definition.name.clone(),
                old_id: None,
                new_id: Some(new_definition.id),
            });
        }
    }
    let mut missing = BTreeSet::new();
    for symbol in required_symbols {
        let found = new
            .definitions
            .iter()
            .chain(
                companions
                    .iter()
                    .flat_map(|schema| schema.definitions.iter()),
            )
            .any(|definition| {
                definition.category == Category::Function && definition.name.as_str() == *symbol
            });
        if !found {
            missing.insert((*symbol).to_string());
        }
    }
    diff.missing_required_symbols = missing.into_iter().collect();
    Ok(diff)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SchemaProfile, profile_closure, transitive_closure};

    const API_SCHEMA: &str = include_str!("../../../schemas/api.tl");
    const MTPROTO_SCHEMA: &str = include_str!("../../../schemas/mtproto.tl");

    #[test]
    fn crc32_matches_standard_vector() {
        assert_eq!(crc32_ieee(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32_ieee(b""), 0);
    }

    #[test]
    fn canonical_crc_matches_res_pq() {
        let line = "resPQ#05162463 nonce:int128 server_nonce:int128 pq:string server_public_key_fingerprints:Vector<long> = ResPQ;";
        let canonical = canonicalize_definition(line);
        assert_eq!(
            canonical,
            "resPQ nonce:int128 server_nonce:int128 pq:string server_public_key_fingerprints:Vector long = ResPQ"
        );
        assert_eq!(crc32_ieee(canonical.as_bytes()), 0x0516_2463);
    }

    #[test]
    fn canonical_crc_matches_vector_and_parentheses_regressions() {
        let vector = "vector {t:Type} # [ t ] = Vector t;";
        assert_eq!(
            canonicalize_definition(vector),
            "vector t:Type # [ t ] = Vector t"
        );
        assert_eq!(
            crc32_ieee(canonicalize_definition(vector).as_bytes()),
            0x1cb5_c415
        );

        let get_users = "getUsers(Vector int) = Vector User;";
        assert_eq!(
            canonicalize_definition(get_users),
            "getUsers Vector int = Vector User"
        );
        assert_eq!(
            crc32_ieee(canonicalize_definition(get_users).as_bytes()),
            0x2d84_d5f5
        );
    }

    #[test]
    fn canonical_crc_normalizes_only_direct_bytes() {
        let direct = "resPQ#05162463 nonce:int128 server_nonce:int128 pq:bytes server_public_key_fingerprints:Vector<long> = ResPQ;";
        let canonical = canonicalize_definition(direct);
        assert!(canonical.contains("pq:string"));
        assert_eq!(crc32_ieee(canonical.as_bytes()), 0x0516_2463);

        let nested =
            "messages.sendVote#10ea6184 peer:InputPeer msg_id:int options:Vector<bytes> = Updates;";
        let canonical = canonicalize_definition(nested);
        assert!(canonical.contains("Vector bytes"));
        assert!(!canonical.contains("Vector string"));
        assert_eq!(crc32_ieee(canonical.as_bytes()), 0x10ea_6184);
    }

    #[test]
    fn pinned_api_schema_is_fully_parsed() -> Result<(), SchemaError> {
        let schema = parse_schema(API_SCHEMA)?;
        assert_eq!(schema.layer, Some(237));
        assert_eq!(schema.definitions.len(), 2718);
        let report = schema.validate(CrcPolicy::Pinned)?;
        assert_eq!(report.crc_matches, 2713);
        assert_eq!(report.crc_computed, 0);
        assert_eq!(report.legacy_exceptions.len(), 5);
        assert!(matches!(
            schema.validate(CrcPolicy::Strict),
            Err(SchemaError::CrcMismatch { .. })
        ));
        Ok(())
    }

    #[test]
    fn pinned_mtproto_schema_includes_vector_and_repeated_types() -> Result<(), SchemaError> {
        let schema = parse_schema(MTPROTO_SCHEMA)?;
        assert_eq!(schema.definitions.len(), 69);
        let vector = schema
            .find("vector")
            .ok_or_else(|| invalid_line(0, "test could not find vector definition"))?;
        assert_eq!(vector.computed_id, 0x1cb5_c415);
        assert!(
            vector
                .params
                .iter()
                .any(|parameter| { matches!(&parameter.kind, ParameterKind::Generic) })
        );
        let report = schema.validate(CrcPolicy::Pinned)?;
        assert_eq!(report.crc_matches, 47);
        assert_eq!(report.crc_computed, 19);
        assert_eq!(report.legacy_exceptions.len(), 3);
        Ok(())
    }

    #[test]
    fn all_profile_symbols_exist_in_pinned_schemas() -> Result<(), SchemaError> {
        let api = parse_schema(API_SCHEMA)?;
        let mtproto = parse_schema(MTPROTO_SCHEMA)?;
        for profile in SchemaProfile::ALL {
            for symbol in profile.required_symbols() {
                let found = api
                    .definitions
                    .iter()
                    .chain(mtproto.definitions.iter())
                    .any(|definition| {
                        definition.category == Category::Function
                            && definition.name.as_str() == *symbol
                    });
                assert!(found, "missing required symbol {symbol} for {profile}");
            }
        }
        Ok(())
    }

    #[test]
    fn registry_generation_is_deterministic() -> Result<(), SchemaError> {
        let schema = parse_schema("// LAYER 237\nzeta = Zeta;\nalpha value:int = Alpha;\n")?;
        let first = generate_registry(&schema)?;
        let second = generate_registry(&schema)?;
        assert_eq!(first, second);
        let alpha = first.find("alpha");
        let zeta = first.find("zeta");
        assert!(alpha.is_some() && zeta.is_some());
        assert!(alpha < zeta);
        Ok(())
    }

    #[test]
    fn registry_generation_matches_golden_output() -> Result<(), SchemaError> {
        let schema = parse_schema(
            "// LAYER 237\nzeta#dc184f89 = Zeta;\nalpha#4b0c8e4e value:int = Alpha;\n",
        )?;
        let expected = concat!(
            "// @generated by stg-tl-gen; do not edit.\n",
            "use stg_tl_gen::{Category, DefinitionEntry};\n",
            "\n",
            "pub const SCHEMA_LAYER: Option<u32> = Some(237);\n",
            "pub const DEFINITION_COUNT: usize = 2;\n",
            "\n",
            "pub static DEFINITIONS: &[DefinitionEntry] = &[\n",
            "    DefinitionEntry {\n",
            "        category: Category::Type,\n",
            "        name: \"alpha\",\n",
            "        id: 0x4b0c8e4e,\n",
            "        computed_id: 0x4b0c8e4e,\n",
            "        explicit_id: true,\n",
            "        canonical: \"alpha value:int = Alpha\",\n",
            "    },\n",
            "    DefinitionEntry {\n",
            "        category: Category::Type,\n",
            "        name: \"zeta\",\n",
            "        id: 0xdc184f89,\n",
            "        computed_id: 0xdc184f89,\n",
            "        explicit_id: true,\n",
            "        canonical: \"zeta = Zeta\",\n",
            "    },\n",
            "];\n",
        );
        assert_eq!(generate_registry(&schema)?, expected);
        Ok(())
    }

    #[test]
    fn constructor_metadata_is_deterministic_and_no_std_compatible() -> Result<(), SchemaError> {
        let schema = parse_schema("alpha = Alpha;\nbeta = Beta;\n")?;
        let first = generate_constructor_metadata(&[&schema], &[], &["alpha"])?;
        let second = generate_constructor_metadata(&[&schema], &[], &["alpha"])?;
        assert_eq!(first, second);
        assert!(first.contains("pub enum GeneratedCategory"));
        assert!(first.contains("name: \"alpha\""));
        assert!(!first.contains("name: \"beta\""));
        assert!(!first.contains("std::"));
        assert!(first.contains("generated_constructor_by_id"));
        assert!(first.contains("generated_constructor_by_name"));
        Ok(())
    }

    #[test]
    fn layer_diff_reports_added_removed_and_changed() -> Result<(), SchemaError> {
        let old = parse_schema("// LAYER 236\nold = Old;\nsame value:int = Same;\n")?;
        let new = parse_schema("// LAYER 237\nnew = New;\nsame value:long = Same;\n")?;
        let diff = diff_schemas(&old, &new)?;
        assert_eq!(diff.old_layer, Some(236));
        assert_eq!(diff.new_layer, Some(237));
        assert_eq!(diff.added.len(), 1);
        assert_eq!(diff.removed.len(), 1);
        assert_eq!(diff.changed.len(), 1);
        assert!(diff.render().contains("layer 236 -> 237"));
        Ok(())
    }

    #[test]
    fn layer_diff_reports_missing_required_symbols_with_companions() -> Result<(), SchemaError> {
        let old = parse_schema("// LAYER 236\n---functions---\noldRoot = Old;\n")?;
        let new = parse_schema("// LAYER 237\n---functions---\n")?;
        let companion = parse_schema("---functions---\nsharedRoot = Shared;\n")?;
        let diff = diff_schemas_with_required_symbols(
            &old,
            &new,
            &["oldRoot", "sharedRoot", "absent"],
            &[&companion],
        )?;
        assert_eq!(
            diff.missing_required_symbols,
            vec!["absent".to_string(), "oldRoot".to_string()]
        );
        assert!(diff.render().contains("! missing required symbol absent"));
        assert!(!diff.render().contains("sharedRoot"));
        Ok(())
    }

    #[test]
    fn layer_diff_detects_semantic_changes_with_identical_crc() -> Result<(), SchemaError> {
        let old = parse_schema("foo flags:# value:flags.0?true = Bar;")?;
        let new = parse_schema("foo flags:# = Bar;")?;
        let diff = diff_schemas(&old, &new)?;
        assert_eq!(diff.changed.len(), 1);
        assert_eq!(diff.changed[0].name, "foo");
        assert!(diff.render().contains("definition changed"));
        Ok(())
    }

    #[test]
    fn invalid_generic_and_flag_are_rejected() -> Result<(), SchemaError> {
        let generic = parse_schema("bad value:!Missing = Bad;")?;
        assert!(matches!(
            generic.validate(CrcPolicy::Strict),
            Err(SchemaError::UnknownGeneric { .. })
        ));
        let schema = parse_schema("bad flags:# value:flags.0?int = Bad;")?;
        assert!(schema.validate(CrcPolicy::Strict).is_ok());
        let unknown = parse_schema("bad value:other.0?int = Bad;")?;
        assert!(matches!(
            unknown.validate(CrcPolicy::Strict),
            Err(SchemaError::UnknownFlag { .. })
        ));
        Ok(())
    }

    #[test]
    fn transitive_closure_includes_every_constructor_variant() -> Result<(), SchemaError> {
        let schema = parse_schema(
            "int ? = Int;\ninputEmpty = Input;\ninputFull value:int = Input;\nroot value:Input = Root;\n",
        )?;
        let definitions = transitive_closure(&[&schema], &["root"])?;
        for name in ["inputEmpty", "inputFull", "int"] {
            assert!(
                definitions
                    .iter()
                    .any(|definition| definition.name.as_str() == name),
                "missing constructor {name}"
            );
        }
        Ok(())
    }

    #[test]
    fn abstract_type_roots_include_all_variants() -> Result<(), SchemaError> {
        let schema =
            parse_schema("int ? = Int;\ninputEmpty = Input;\ninputFull value:int = Input;\n")?;
        let definitions = transitive_closure(&[&schema], &["Input"])?;
        for name in ["inputEmpty", "inputFull", "int"] {
            assert!(
                definitions
                    .iter()
                    .any(|definition| definition.name.as_str() == name),
                "missing constructor {name}"
            );
        }
        assert!(matches!(
            transitive_closure(&[&schema], &["Missing"]),
            Err(SchemaError::UnknownDefinition { .. })
        ));
        Ok(())
    }

    #[test]
    fn transitive_closure_rejects_unknown_types() -> Result<(), SchemaError> {
        let schema = parse_schema("root value:Missing = Root;")?;
        let result = transitive_closure(&[&schema], &["root"]);
        assert!(matches!(result, Err(SchemaError::UnknownType { .. })));

        let generic = parse_schema("vector {t:Type} # [ t ] = Vector t;\nroot value:t = Root;\n")?;
        let result = transitive_closure(&[&generic], &["root"]);
        assert!(matches!(result, Err(SchemaError::UnknownType { .. })));
        Ok(())
    }

    #[test]
    fn all_profiles_have_deterministic_transitive_closures() -> Result<(), SchemaError> {
        let api = parse_schema(API_SCHEMA)?;
        let mtproto = parse_schema(MTPROTO_SCHEMA)?;
        for profile in SchemaProfile::ALL {
            let first = profile_closure(&[&api, &mtproto], profile)?;
            let second = profile_closure(&[&api, &mtproto], profile)?;
            assert_eq!(first, second);
            assert!(!first.is_empty());
            for symbol in profile.required_symbols() {
                assert!(
                    first
                        .iter()
                        .any(|definition| definition.name.as_str() == *symbol),
                    "missing root {symbol} for {profile}"
                );
            }
            for symbol in profile.required_type_roots() {
                assert!(
                    first.iter().any(|definition| {
                        definition.category == Category::Type
                            && definition.result.as_str() == *symbol
                    }),
                    "missing abstract root {symbol} for {profile}"
                );
            }
        }

        let chat_full = profile_closure(&[&api, &mtproto], SchemaProfile::ChatFull)?;
        for schema in [&api, &mtproto] {
            for definition in schema
                .definitions
                .iter()
                .filter(|definition| definition.category == Category::Function)
            {
                assert!(
                    chat_full.iter().any(|candidate| {
                        candidate.category == Category::Function
                            && candidate.name.as_str() == definition.name.as_str()
                    }),
                    "chat-full omitted function {}",
                    definition.name
                );
            }
        }

        for profile in [SchemaProfile::DriveOnly, SchemaProfile::ChatFull] {
            let definitions = profile_closure(&[&api, &mtproto], profile)?;
            for name in [
                "userEmpty",
                "chatEmpty",
                "chatForbidden",
                "channelForbidden",
                "messageEmpty",
                "messageService",
                "documentEmpty",
                "updatesTooLong",
                "updateShort",
            ] {
                assert!(
                    definitions
                        .iter()
                        .any(|definition| definition.name.as_str() == name),
                    "missing {name} from {profile} closure"
                );
            }
        }
        Ok(())
    }
}
