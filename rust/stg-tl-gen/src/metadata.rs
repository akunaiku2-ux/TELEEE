//! Build-time TL wire descriptors.
//!
//! This module is host-side only. The generated Rust is consumed by the
//! `no_std + alloc` runtime and contains data, not schema parser code.

use std::collections::BTreeMap;

use crate::profile_closure;
use crate::schema::same_definition_wire;
use crate::{Category, Definition, Parameter, ParameterKind, Schema, SchemaError, SchemaProfile};

const NO_INDEX: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
enum PrimitiveKind {
    Int,
    Long,
    Double,
    Int128,
    Int256,
    Bool,
    String,
    Bytes,
    True,
}

impl PrimitiveKind {
    fn variant(self) -> &'static str {
        match self {
            Self::Int => "Int",
            Self::Long => "Long",
            Self::Double => "Double",
            Self::Int128 => "Int128",
            Self::Int256 => "Int256",
            Self::Bool => "Bool",
            Self::String => "String",
            Self::Bytes => "Bytes",
            Self::True => "True",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
enum TypeNode {
    Primitive(PrimitiveKind),
    Named(String),
    Generic(String),
    Vector(Box<TypeNode>, bool),
    Repeat(usize, Box<TypeNode>),
    VectorBody(Box<TypeNode>),
}

fn invalid(line: usize, message: impl Into<String>) -> SchemaError {
    SchemaError::InvalidLine {
        line,
        message: message.into(),
    }
}

fn valid_type_name(name: &str) -> bool {
    !name.is_empty()
        && name.split('.').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|character| character.is_alphanumeric() || character == '_')
        })
}

fn primitive_kind(name: &str) -> Option<PrimitiveKind> {
    match name {
        // Lowercase base types are bare on the wire. Uppercase type names
        // remain Named descriptors so the runtime can emit/read their boxed
        // constructor IDs instead of collapsing both forms into one type.
        "int" => Some(PrimitiveKind::Int),
        "long" => Some(PrimitiveKind::Long),
        "double" => Some(PrimitiveKind::Double),
        "int128" => Some(PrimitiveKind::Int128),
        "int256" => Some(PrimitiveKind::Int256),
        "Bool" => Some(PrimitiveKind::Bool),
        "string" => Some(PrimitiveKind::String),
        "bytes" => Some(PrimitiveKind::Bytes),
        "true" => Some(PrimitiveKind::True),
        _ => None,
    }
}

fn parse_type_node(text: &str, generics: &[String], line: usize) -> Result<TypeNode, SchemaError> {
    parse_type_node_depth(text, generics, line, 0)
}

fn strip_outer_parentheses(text: &str, line: usize) -> Result<Option<&str>, SchemaError> {
    if !text.starts_with('(') {
        return Ok(None);
    }
    let mut depth = 0_i32;
    let mut closing = None;
    for (index, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return Err(invalid(line, "unbalanced TL type expression"));
                }
                if depth == 0 {
                    if index + 1 != text.len() {
                        return Err(invalid(
                            line,
                            "unexpected tokens after parenthesized type expression",
                        ));
                    }
                    closing = Some(index);
                    break;
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err(invalid(line, "unbalanced TL type expression"));
    }
    let closing = closing.ok_or_else(|| invalid(line, "unbalanced TL type expression"))?;
    Ok(Some(&text[1..closing]))
}

fn parse_type_node_depth(
    text: &str,
    generics: &[String],
    line: usize,
    depth: usize,
) -> Result<TypeNode, SchemaError> {
    if depth > 64 {
        return Err(invalid(line, "TL type expression exceeds depth 64"));
    }
    let text = text.trim();
    if text.is_empty() {
        return Err(invalid(line, "empty TL type expression"));
    }

    if let Some(inner) = strip_outer_parentheses(text, line)? {
        return parse_type_node_depth(inner, generics, line, depth + 1);
    }

    if let Some(name) = text.strip_prefix('%') {
        let name = name.trim();
        // The runtime represents an explicitly bare reference as `%Name`.
        // Complex bare applications are rejected rather than silently
        // dropping the percent marker or guessing their boxedness.
        if !valid_type_name(name) {
            return Err(invalid(line, "invalid explicitly bare type reference"));
        }
        return Ok(TypeNode::Named(format!("%{name}")));
    }

    if let Some(reference) = text.strip_prefix('!') {
        let reference = reference.trim();
        let reference = if reference.starts_with('(') {
            strip_outer_parentheses(reference, line)?
                .ok_or_else(|| invalid(line, "invalid generic type reference"))?
                .trim()
        } else {
            reference
        };
        if !valid_type_name(reference) {
            return Err(invalid(line, "invalid generic type reference"));
        }
        if !generics.iter().any(|generic| generic == reference) {
            return Err(SchemaError::UnknownGeneric {
                definition: "type expression".to_string(),
                name: reference.to_string(),
            });
        }
        return Ok(TypeNode::Generic(reference.to_string()));
    }

    if let Some(star) = text.find('*') {
        let count = text[..star]
            .trim()
            .parse::<usize>()
            .map_err(|_| invalid(line, "invalid repeated-type count"))?;
        if count == 0 || count > 1024 {
            return Err(invalid(line, "repeated-type count is outside 1..=1024"));
        }
        let rest = text[star + 1..].trim();
        if !rest.starts_with('[') || !rest.ends_with(']') {
            return Err(invalid(line, "invalid repeated-type brackets"));
        }
        let inner = &rest[1..rest.len() - 1];
        return Ok(TypeNode::Repeat(
            count,
            Box::new(parse_type_node_depth(inner, generics, line, depth + 1)?),
        ));
    }

    if let Some(angle) = text.find('<') {
        let prefix = text[..angle].trim();
        if !text.ends_with('>') || !matches!(prefix, "Vector" | "vector") {
            return Err(invalid(line, "invalid generic vector expression"));
        }
        let inner = &text[angle + 1..text.len() - 1];
        if inner.is_empty() {
            return Err(invalid(line, "empty vector element type"));
        }
        return Ok(TypeNode::Vector(
            Box::new(parse_type_node_depth(inner, generics, line, depth + 1)?),
            prefix == "Vector",
        ));
    }

    if text.starts_with('[') {
        if !text.ends_with(']') {
            return Err(invalid(line, "unclosed vector body"));
        }
        let inner = &text[1..text.len() - 1];
        return Ok(TypeNode::VectorBody(Box::new(parse_type_node_depth(
            inner,
            generics,
            line,
            depth + 1,
        )?)));
    }

    for (prefix, boxed) in [("Vector", true), ("vector", false)] {
        if let Some(inner) = text
            .strip_prefix(prefix)
            .filter(|inner| inner.chars().next().is_some_and(char::is_whitespace))
        {
            let inner = inner.trim();
            if inner.is_empty() {
                return Err(invalid(line, "empty vector element type"));
            }
            return Ok(TypeNode::Vector(
                Box::new(parse_type_node_depth(inner, generics, line, depth + 1)?),
                boxed,
            ));
        }
    }

    if !valid_type_name(text) {
        return Err(invalid(line, "unsupported TL type expression"));
    }
    if generics.iter().any(|generic| generic == text) {
        return Ok(TypeNode::Generic(text.to_string()));
    }
    if let Some(primitive) = primitive_kind(text) {
        return Ok(TypeNode::Primitive(primitive));
    }
    Ok(TypeNode::Named(text.to_string()))
}

#[derive(Default)]
struct TypeTable {
    nodes: Vec<TypeNode>,
    indices: BTreeMap<TypeNode, u32>,
}

impl TypeTable {
    fn add(&mut self, node: &TypeNode, line: usize) -> Result<u32, SchemaError> {
        if let Some(index) = self.indices.get(node).copied() {
            return Ok(index);
        }
        match node {
            TypeNode::Vector(element, _)
            | TypeNode::Repeat(_, element)
            | TypeNode::VectorBody(element) => {
                self.add(element, line)?;
            }
            _ => {}
        }
        let index = u32::try_from(self.nodes.len())
            .map_err(|_| invalid(line, "too many generated TL types"))?;
        // Recursive insertion guarantees that every nested expression has a
        // descriptor before its parent is emitted.
        self.nodes.push(node.clone());
        self.indices.insert(node.clone(), index);
        Ok(index)
    }

    fn collect(definitions: &[&Definition]) -> Result<Self, SchemaError> {
        let mut table = Self::default();
        for definition in definitions {
            table.add(
                &parse_type_node(
                    definition.result.as_str(),
                    &definition.generic_params,
                    definition.line,
                )?,
                definition.line,
            )?;
            for parameter in &definition.params {
                match &parameter.kind {
                    ParameterKind::Value(type_ref) => {
                        table.add(
                            &parse_type_node(
                                type_ref.as_str(),
                                &definition.generic_params,
                                definition.line,
                            )?,
                            definition.line,
                        )?;
                    }
                    ParameterKind::Flags => {
                        table.add(&TypeNode::Named("int".to_string()), definition.line)?;
                    }
                    ParameterKind::Generic => {}
                }
            }
        }
        Ok(table)
    }

    fn index(&self, node: &TypeNode) -> Result<u32, SchemaError> {
        self.indices
            .get(node)
            .copied()
            .ok_or_else(|| invalid(0, "missing generated TL type descriptor"))
    }

    fn element(&self, node: &TypeNode) -> Result<u32, SchemaError> {
        match node {
            TypeNode::Vector(element, _)
            | TypeNode::Repeat(_, element)
            | TypeNode::VectorBody(element) => self.index(element.as_ref()),
            _ => Ok(NO_INDEX),
        }
    }
}

fn insert_definition<'a>(
    definitions: &mut BTreeMap<(Category, String), &'a Definition>,
    definition: &'a Definition,
) -> Result<(), SchemaError> {
    let key = (definition.category, definition.name.clone());
    if let Some(previous) = definitions.get(&key) {
        if !same_definition_wire(previous, definition) {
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

fn type_kind(node: &TypeNode) -> (&'static str, &str) {
    match node {
        TypeNode::Primitive(primitive) => (primitive.variant(), ""),
        TypeNode::Named(name) => ("Named", name),
        TypeNode::Generic(name) => ("Generic", name),
        TypeNode::Vector(_, true) => ("Vector", ""),
        TypeNode::Vector(_, false) => ("BareVector", ""),
        TypeNode::Repeat(_, _) => ("Repeat", ""),
        TypeNode::VectorBody(_) => ("VectorBody", ""),
    }
}

fn wire_kind(definition: &Definition) -> &'static str {
    match definition.name.as_str() {
        "int" | "long" | "double" | "string" | "bytes" => "Primitive",
        "int128" | "int256" => "FixedPrimitive",
        _ => "Constructor",
    }
}

fn push_parameter(
    output: &mut String,
    definition: &Definition,
    parameter: &Parameter,
    table: &TypeTable,
) -> Result<(), SchemaError> {
    let (kind, type_index, flag_name, flag_index) = match &parameter.kind {
        ParameterKind::Generic => ("Generic", NO_INDEX, "", u8::MAX),
        ParameterKind::Flags if parameter.name.is_none() && definition.name == "vector" => {
            // The vector constructor uses a bare `#` as its constructor-ID
            // marker. It is not a flags word.
            (
                "ConstructorId",
                table.index(&TypeNode::Named("int".to_string()))?,
                "",
                u8::MAX,
            )
        }
        ParameterKind::Flags if parameter.name.is_none() => {
            return Err(invalid(
                definition.line,
                "unnamed flags field outside the vector constructor",
            ));
        }
        ParameterKind::Flags => (
            "Flags",
            table.index(&TypeNode::Named("int".to_string()))?,
            parameter.name.as_deref().unwrap_or(""),
            u8::MAX,
        ),
        ParameterKind::Value(type_ref) => {
            let node = parse_type_node(
                type_ref.as_str(),
                &definition.generic_params,
                definition.line,
            )?;
            let flag_name = parameter
                .flag
                .as_ref()
                .map(|flag| flag.name.as_str())
                .unwrap_or("");
            let flag_index = parameter.flag.as_ref().map_or(u8::MAX, |flag| flag.index);
            ("Value", table.index(&node)?, flag_name, flag_index)
        }
    };
    let name = parameter.name.as_deref().unwrap_or("");
    output.push_str("            GeneratedParameter {\n");
    output.push_str(&format!(
        "                name: \"{}\",\n",
        rust_string(name)
    ));
    output.push_str(&format!(
        "                kind: GeneratedParameterKind::{kind},\n"
    ));
    output.push_str(&format!("                type_index: {type_index},\n"));
    output.push_str(&format!(
        "                flag_name: \"{}\",\n",
        rust_string(flag_name)
    ));
    output.push_str(&format!("                flag_index: {flag_index},\n"));
    output.push_str("            },\n");
    Ok(())
}

/// Generates deterministic constructor, field, flag, and type descriptors.
/// The returned source is intended for `OUT_DIR`, never for commitment.
pub fn generate_typed_metadata(
    schemas: &[&Schema],
    profiles: &[SchemaProfile],
    always: &[&str],
) -> Result<String, SchemaError> {
    for schema in schemas {
        if schema
            .layer
            .is_some_and(|layer| layer != crate::PINNED_SCHEMA_LAYER)
        {
            return Err(SchemaError::InvalidLayer { line: 0 });
        }
        schema.validate(crate::CrcPolicy::Pinned)?;
    }
    let mut selected: BTreeMap<(Category, String), &Definition> = BTreeMap::new();
    for name in always {
        let mut found = false;
        for schema in schemas {
            for definition in &schema.definitions {
                if definition.name.as_str() == *name {
                    found = true;
                    insert_definition(&mut selected, definition)?;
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
        for definition in profile_closure(schemas, *profile)? {
            insert_definition(&mut selected, definition)?;
        }
    }

    let mut ids: BTreeMap<u32, &Definition> = BTreeMap::new();
    for &definition in selected.values() {
        if let Some(previous) = ids.get(&definition.id).copied() {
            // Companion schemas may repeat the same declaration. A repeated
            // ID is harmless only when it is the very same named, wire-
            // equivalent definition; every other collision is ambiguous.
            if previous.category != definition.category
                || previous.name != definition.name
                || !same_definition_wire(previous, definition)
            {
                return Err(SchemaError::DuplicateConstructorId {
                    id: definition.id,
                    name: definition.name.clone(),
                });
            }
        } else {
            ids.insert(definition.id, definition);
        }
    }

    let definitions: Vec<&Definition> = selected.values().copied().collect();
    let table = TypeTable::collect(&definitions)?;
    let mut profile_names: Vec<&str> = profiles.iter().map(|profile| profile.as_str()).collect();
    profile_names.sort_unstable();
    profile_names.dedup();

    let mut output = String::from(
        "// @generated by stg-tl-gen; do not edit.\n\
         #[derive(Clone, Copy, Debug, Eq, PartialEq)]\n\
         pub enum GeneratedCategory { Type, Function }\n\n\
         #[derive(Clone, Copy, Debug, Eq, PartialEq)]\n\
         pub enum GeneratedWireKind { Constructor, Primitive, FixedPrimitive }\n\n\
         #[derive(Clone, Copy, Debug, Eq, PartialEq)]\n\
         pub enum GeneratedTypeKind { Int, Long, Double, Int128, Int256, Bool, String, Bytes, True, Named, Generic, Vector, BareVector, Repeat, VectorBody }\n\n\
         #[derive(Clone, Copy, Debug, Eq, PartialEq)]\n\
         pub struct GeneratedType {\n\
             pub kind: GeneratedTypeKind,\n\
             pub name: &'static str,\n\
             pub element: u32,\n\
             pub repeat: usize,\n\
         }\n\n\
         #[derive(Clone, Copy, Debug, Eq, PartialEq)]\n\
         pub enum GeneratedParameterKind { Value, Flags, Generic, ConstructorId }\n\n\
         #[derive(Clone, Copy, Debug, Eq, PartialEq)]\n\
         pub struct GeneratedParameter {\n\
             pub name: &'static str,\n\
             pub kind: GeneratedParameterKind,\n\
             pub type_index: u32,\n\
             pub flag_name: &'static str,\n\
             pub flag_index: u8,\n\
         }\n\n\
         #[derive(Clone, Copy, Debug, Eq, PartialEq)]\n\
         pub struct GeneratedConstructor {\n\
             pub category: GeneratedCategory,\n\
             pub wire: GeneratedWireKind,\n\
             pub name: &'static str,\n\
             pub id: u32,\n\
             pub computed_id: u32,\n\
             pub explicit_id: bool,\n\
             pub base: bool,\n\
             pub result_name: &'static str,\n\
             pub result_type: u32,\n\
             pub generic_params: &'static [&'static str],\n\
             pub parameters: &'static [GeneratedParameter],\n\
         }\n\n",
    );
    output.push_str(&format!(
        "pub const GENERATED_SCHEMA_LAYER: u32 = {};\n",
        crate::PINNED_SCHEMA_LAYER
    ));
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

    output.push_str("pub static GENERATED_TYPES: &[GeneratedType] = &[\n");
    for node in &table.nodes {
        let (kind, name) = type_kind(node);
        output.push_str("    GeneratedType {\n");
        output.push_str(&format!("        kind: GeneratedTypeKind::{kind},\n"));
        output.push_str(&format!("        name: \"{}\",\n", rust_string(name)));
        output.push_str(&format!("        element: {},\n", table.element(node)?));
        output.push_str(&format!(
            "        repeat: {},\n",
            match node {
                TypeNode::Repeat(count, _) => *count,
                _ => 0,
            }
        ));
        output.push_str("    },\n");
    }
    output.push_str("];\n\n");

    output.push_str("pub static GENERATED_CONSTRUCTORS: &[GeneratedConstructor] = &[\n");
    for definition in &definitions {
        let result = parse_type_node(
            definition.result.as_str(),
            &definition.generic_params,
            definition.line,
        )?;
        output.push_str("    GeneratedConstructor {\n");
        output.push_str(&format!(
            "        category: GeneratedCategory::{},\n",
            definition.category.rust_variant()
        ));
        output.push_str(&format!(
            "        wire: GeneratedWireKind::{},\n",
            wire_kind(definition)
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
        output.push_str(&format!("        base: {},\n", definition.base));
        output.push_str(&format!(
            "        result_name: \"{}\",\n",
            rust_string(definition.result.as_str())
        ));
        output.push_str(&format!(
            "        result_type: {},\n",
            table.index(&result)?
        ));
        output.push_str("        generic_params: &[");
        for generic in &definition.generic_params {
            output.push_str(&format!(" \"{}\",", rust_string(generic)));
        }
        output.push_str("],\n");
        output.push_str("        parameters: &[\n");
        for parameter in &definition.params {
            push_parameter(&mut output, definition, parameter, &table)?;
        }
        output.push_str("        ],\n");
        output.push_str("    },\n");
    }
    output.push_str("];\n\n");
    output.push_str(
        r#"pub fn generated_type(index: u32) -> Option<&'static GeneratedType> {
    GENERATED_TYPES.get(index as usize)
}

pub fn generated_constructor_by_id(id: u32) -> Option<&'static GeneratedConstructor> {
    let mut found = None;
    for constructor in GENERATED_CONSTRUCTORS.iter() {
        if constructor.id == id {
            if found.is_some() {
                return None;
            }
            found = Some(constructor);
        }
    }
    found
}

pub fn generated_constructor_by_name(name: &str) -> Option<&'static GeneratedConstructor> {
    let mut found = None;
    for constructor in GENERATED_CONSTRUCTORS.iter() {
        if constructor.name == name {
            if found.is_some() {
                return None;
            }
            found = Some(constructor);
        }
    }
    found
}
"#,
    );
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_schema;

    #[test]
    fn nested_types_and_flags_are_described() -> Result<(), SchemaError> {
        let schema = parse_schema(
            "// LAYER 237\n\
             vector {t:Type} # [ t ] = Vector t;\n\
             sample flags:# flags2:# values:Vector<Vector<int>> maybe:flags.1?string second:flags2.0?true = Sample;\n",
        )?;
        let output = generate_typed_metadata(&[&schema], &[], &["vector", "sample"])?;
        assert!(output.contains("GeneratedTypeKind::Vector"));
        assert!(!output.contains("kind: GeneratedTypeKind::BareVector"));
        assert!(output.contains("flag_name: \"flags2\""));
        assert!(output.contains("GeneratedParameterKind::ConstructorId"));
        assert!(output.contains("generic_params: &[ \"t\","));
        Ok(())
    }

    #[test]
    fn repeated_and_bare_vectors_have_distinct_descriptors() -> Result<(), SchemaError> {
        let schema = parse_schema("fixed 4*[ int ] = Fixed;\nbare values:vector<int> = Bare;\n")?;
        let output = generate_typed_metadata(&[&schema], &[], &["fixed", "bare"])?;
        assert!(output.contains("kind: GeneratedTypeKind::Repeat"));
        assert!(output.contains("repeat: 4"));
        assert!(output.contains("kind: GeneratedTypeKind::BareVector"));
        Ok(())
    }

    #[test]
    fn parenthesized_and_explicit_bare_types_are_retained() -> Result<(), SchemaError> {
        let schema = parse_schema(
            "// LAYER 237\n\
             vector {t:Type} # [ t ] = Vector t;\n\
             sample value:(Vector<(int)>) bare:%int = Sample;\n",
        )?;
        let output = generate_typed_metadata(&[&schema], &[], &["vector", "sample"])?;
        assert!(output.contains("kind: GeneratedTypeKind::Vector"));
        assert!(output.contains("name: \"%int\""));
        Ok(())
    }

    #[test]
    fn pinned_schema_generates_typed_fields_for_every_profile() -> Result<(), SchemaError> {
        let api = parse_schema(include_str!("../../../schemas/api.tl"))?;
        let mtproto = parse_schema(include_str!("../../../schemas/mtproto.tl"))?;
        for profile in SchemaProfile::ALL {
            let output = generate_typed_metadata(
                &[&api, &mtproto],
                &[profile],
                &["message", "future_salt", "future_salts", "int", "vector"],
            )?;
            assert!(output.contains("name: \"message\""));
            assert!(output.contains("flag_name: \"flags2\""));
            assert!(output.contains("GeneratedParameterKind::ConstructorId"));
            assert!(output.contains("GeneratedWireKind::Primitive"));
            assert!(output.contains("name: \"future_salts\""));
        }
        Ok(())
    }
}
