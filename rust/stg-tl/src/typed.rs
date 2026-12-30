//! Descriptor-driven TL object codec.
//!
//! The wire format is driven by generated metadata. No schema text is parsed at
//! runtime, and all allocations are bounded by the reader/writer limits.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::generated::{
    GENERATED_CONSTRUCTORS, GeneratedCategory, GeneratedConstructor, GeneratedParameterKind,
    GeneratedType, GeneratedTypeKind, GeneratedWireKind, generated_constructor_by_id,
    generated_constructor_by_name, generated_type,
};
use super::{
    MAX_VECTOR_ELEMENTS, Reader, TL_BOOL_FALSE_CONSTRUCTOR_ID, TL_BOOL_TRUE_CONSTRUCTOR_ID,
    TL_VECTOR_CONSTRUCTOR_ID, TlError, TlType, TlValue, Writer,
};

const NO_INDEX: u32 = u32::MAX;
const TL_TRUE_CONSTRUCTOR_ID: u32 = 0x3fed_d339;

#[derive(Clone, Debug, PartialEq)]
pub struct TlField<'a> {
    pub name: &'static str,
    pub value: TlValue<'a>,
}

impl<'a> TlField<'a> {
    pub fn new(name: &'static str, value: TlValue<'a>) -> Self {
        Self { name, value }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TlObject<'a> {
    pub constructor: &'static GeneratedConstructor,
    pub fields: Vec<TlField<'a>>,
}

impl<'a> TlObject<'a> {
    pub fn new(constructor: &'static GeneratedConstructor) -> Self {
        Self {
            constructor,
            fields: Vec::new(),
        }
    }

    pub fn with_field(mut self, name: &'static str, value: TlValue<'a>) -> Self {
        self.fields.push(TlField::new(name, value));
        self
    }

    pub fn field(&self, name: &str) -> Option<&TlValue<'a>> {
        self.fields
            .iter()
            .find(|field| field.name == name)
            .map(|field| &field.value)
    }
}

/// Generic arguments are needed when decoding `!X` fields: the wire contains
/// only the constructor ID and field bytes, not the name of X.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TlGenerics {
    bindings: BTreeMap<String, TlType>,
}

impl TlGenerics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_binding(mut self, name: impl Into<String>, ty: TlType) -> Self {
        self.bindings.insert(name.into(), ty);
        self
    }

    pub fn bind(&mut self, name: impl Into<String>, ty: TlType) {
        self.bindings.insert(name.into(), ty);
    }

    pub fn get(&self, name: &str) -> Option<&TlType> {
        self.bindings.get(name)
    }
}

fn field_value<'a, 'b>(object: &'b TlObject<'a>, name: &str) -> Option<&'b TlValue<'a>> {
    object
        .fields
        .iter()
        .find(|field| field.name == name)
        .map(|field| &field.value)
}

fn validate_object_fields(object: &TlObject<'_>) -> Result<(), TlError> {
    for (index, field) in object.fields.iter().enumerate() {
        if object.fields[..index]
            .iter()
            .any(|previous| previous.name == field.name)
        {
            return Err(TlError::DuplicateField);
        }
        let known = object.constructor.parameters.iter().any(|parameter| {
            parameter.kind == GeneratedParameterKind::Value && parameter.name == field.name
        });
        if !known {
            return Err(TlError::UnknownField);
        }
    }
    Ok(())
}

fn type_at(index: u32) -> Result<&'static GeneratedType, TlError> {
    if index == NO_INDEX {
        return Err(TlError::UnsupportedType);
    }
    generated_type(index).ok_or(TlError::UnsupportedType)
}

fn is_conditional(parameter: &super::GeneratedParameter) -> bool {
    parameter.flag_index != u8::MAX
}

fn is_bare_named_type(name: &str) -> bool {
    if name.starts_with('%') {
        return true;
    }
    name.rsplit('.')
        .next()
        .and_then(|part| part.chars().next())
        .is_some_and(|character| character.is_ascii_lowercase())
}

/// Returns the unique exact constructor name, rejecting ambiguous registry
/// entries instead of letting a later fallback hide the ambiguity.
fn exact_constructor_by_name(
    name: &str,
) -> Result<Option<&'static GeneratedConstructor>, TlError> {
    let mut found = None;
    for constructor in GENERATED_CONSTRUCTORS {
        if constructor.name == name {
            if found.is_some() {
                return Err(TlError::UnsupportedType);
            }
            found = Some(constructor);
        }
    }
    Ok(found)
}

/// Resolves the constructor implied by a bare type name. Lowercase names
/// normally denote their exact constructor; `%Type` is the explicit form for
/// the bare body of a single-constructor boxed type. Ambiguous abstract types
/// are rejected rather than guessed from the first schema entry.
fn resolve_bare_constructor(
    name: &str,
    generics: &TlGenerics,
) -> Result<&'static GeneratedConstructor, TlError> {
    if let Some(constructor) = exact_constructor_by_name(name)? {
        if constructor.category != GeneratedCategory::Type {
            return Err(TlError::InvalidResultType);
        }
        return Ok(constructor);
    }
    let mut found = None;
    for constructor in GENERATED_CONSTRUCTORS {
        if constructor.category != GeneratedCategory::Type
            || !result_matches(constructor, name, generics)
        {
            continue;
        }
        if found.is_some() {
            return Err(TlError::UnsupportedType);
        }
        found = Some(constructor);
    }
    found.ok_or(TlError::InvalidConstructor)
}

fn bare_constructor_by_name(
    name: &str,
    generics: &TlGenerics,
) -> Result<&'static GeneratedConstructor, TlError> {
    match exact_constructor_by_name(name)? {
        Some(constructor) => Ok(constructor),
        None => resolve_bare_constructor(name, generics),
    }
}

fn minimum_bare_constructor_size(
    constructor: &GeneratedConstructor,
    generics: &TlGenerics,
    depth: usize,
) -> Result<usize, TlError> {
    match constructor.name {
        "true" | "null" | "boolTrue" | "boolFalse" => Ok(0),
        "int" => Ok(4),
        "long" | "double" => Ok(8),
        "int128" => Ok(16),
        "int256" => Ok(32),
        "string" | "bytes" | "vector" => Ok(4),
        _ if constructor.wire == GeneratedWireKind::Primitive
            || constructor.wire == GeneratedWireKind::FixedPrimitive =>
        {
            Err(TlError::UnsupportedType)
        }
        _ => minimum_constructor_body_size(constructor, generics, depth + 1),
    }
}

fn minimum_constructor_body_size(
    constructor: &GeneratedConstructor,
    generics: &TlGenerics,
    depth: usize,
) -> Result<usize, TlError> {
    if depth > 64 {
        return Err(TlError::DepthExceeded);
    }
    let mut size = 0_usize;
    for parameter in constructor.parameters {
        match parameter.kind {
            GeneratedParameterKind::Flags => {
                size = size.checked_add(4).ok_or(TlError::LengthOverflow)?;
            }
            GeneratedParameterKind::ConstructorId => {
                return Err(TlError::UnsupportedType);
            }
            GeneratedParameterKind::Generic => {}
            // Conditional payloads may all be absent. Flags words above are
            // still mandatory, so this remains a safe lower bound.
            GeneratedParameterKind::Value if is_conditional(parameter) => {}
            GeneratedParameterKind::Value => {
                let field_size = minimum_generated_size(parameter.type_index, generics, depth + 1)?;
                size = size
                    .checked_add(field_size)
                    .ok_or(TlError::LengthOverflow)?;
            }
        }
    }
    Ok(size)
}

/// Returns a conservative minimum encoded size for a named type. In
/// particular, an empty bare constructor has size zero; treating every bare
/// constructor as at least one byte rejects valid vectors of void-like TL
/// values. Unknown bare abstract types also use zero rather than inventing a
/// wire minimum. Boxed abstract types always need a constructor ID.
fn minimum_named_size(name: &str, generics: &TlGenerics, depth: usize) -> Result<usize, TlError> {
    if depth > 64 {
        return Err(TlError::DepthExceeded);
    }
    if let Some(bare_name) = name.strip_prefix('%') {
        let constructor = resolve_bare_constructor(bare_name, generics)?;
        return minimum_bare_constructor_size(constructor, generics, depth + 1);
    }
    match name {
        // Bare, zero-field constructors consume no bytes.
        "true" | "null" | "boolTrue" | "boolFalse" => return Ok(0),
        // Bare base and fixed primitive constructors.
        "int" => return Ok(4),
        "long" | "double" => return Ok(8),
        "int128" => return Ok(16),
        "int256" => return Ok(32),
        "string" | "bytes" | "vector" => return Ok(4),
        // Boxed primitive and built-in constructor forms include their ID.
        "Int" => return Ok(8),
        "Long" | "Double" => return Ok(12),
        "Int128" => return Ok(20),
        "Int256" => return Ok(36),
        "String" | "Bytes" => return Ok(8),
        "True" | "Null" | "Bool" => return Ok(4),
        "Vector" => return Ok(8),
        _ => {}
    }
    if let Some(constructor) = generated_constructor_by_name(name)
        && constructor.category == GeneratedCategory::Type
    {
        if constructor.wire == GeneratedWireKind::Primitive
            || constructor.wire == GeneratedWireKind::FixedPrimitive
        {
            return minimum_bare_constructor_size(constructor, generics, depth + 1);
        }
        return minimum_constructor_body_size(constructor, generics, depth + 1);
    }
    if is_bare_named_type(name) {
        // A lowercase name can denote either an exact constructor or the
        // unique constructor of a bare abstract type. Never treat an unknown
        // name as a zero-byte value: that would hide schema errors and make
        // vector feasibility checks meaningless.
        let constructor = resolve_bare_constructor(name, generics)?;
        minimum_bare_constructor_size(constructor, generics, depth + 1)
    } else {
        // Every boxed value starts with a constructor ID. The actual type
        // check happens when the ID is read or the object is written.
        Ok(4)
    }
}

fn minimum_dynamic_size(
    ty: &TlType,
    generics: &TlGenerics,
    depth: usize,
) -> Result<usize, TlError> {
    if depth > 64 {
        return Err(TlError::DepthExceeded);
    }
    match ty {
        TlType::Int => Ok(4),
        TlType::Long | TlType::Double => Ok(8),
        TlType::Int128 => Ok(16),
        TlType::Int256 => Ok(32),
        TlType::Bool => Ok(4),
        TlType::True => Ok(0),
        TlType::String | TlType::Bytes => Ok(4),
        TlType::Vector(_) => Ok(8),
        TlType::BareVector(_) => Ok(4),
        TlType::Named(name) => minimum_named_size(name, generics, depth + 1),
        TlType::Generic(name) => {
            let bound = generics.get(name).ok_or(TlError::MissingGeneric)?;
            minimum_dynamic_size(bound, generics, depth + 1)
        }
        TlType::Repeat(count, element) => minimum_dynamic_size(element, generics, depth + 1)?
            .checked_mul(*count)
            .ok_or(TlError::LengthOverflow),
        TlType::Object => Ok(4),
    }
}

fn minimum_generated_size(
    index: u32,
    generics: &TlGenerics,
    depth: usize,
) -> Result<usize, TlError> {
    if depth > 64 {
        return Err(TlError::DepthExceeded);
    }
    let ty = type_at(index)?;
    match ty.kind {
        GeneratedTypeKind::Int => Ok(4),
        GeneratedTypeKind::Long | GeneratedTypeKind::Double => Ok(8),
        GeneratedTypeKind::Int128 => Ok(16),
        GeneratedTypeKind::Int256 => Ok(32),
        GeneratedTypeKind::Bool => Ok(4),
        GeneratedTypeKind::String | GeneratedTypeKind::Bytes => Ok(4),
        GeneratedTypeKind::True => Ok(0),
        GeneratedTypeKind::Named => minimum_named_size(ty.name, generics, depth + 1),
        GeneratedTypeKind::Vector => Ok(8),
        GeneratedTypeKind::BareVector | GeneratedTypeKind::VectorBody => Ok(4),
        GeneratedTypeKind::Generic => {
            let bound = generics.get(ty.name).ok_or(TlError::MissingGeneric)?;
            minimum_dynamic_size(bound, generics, depth + 1)
        }
        GeneratedTypeKind::Repeat => minimum_generated_size(ty.element, generics, depth + 1)?
            .checked_mul(ty.repeat)
            .ok_or(TlError::LengthOverflow),
    }
}

fn ensure_vector_write_feasible(count: usize, element_size: usize) -> Result<(), TlError> {
    if count > MAX_VECTOR_ELEMENTS {
        return Err(TlError::TooManyVectorElements);
    }
    // A zero-sized element is valid TL (for example a vector of bare true or
    // an empty bare constructor). The count bound and per-value depth/allocation
    // checks below still make the loop finite; only overflow is rejected here.
    count
        .checked_mul(element_size)
        .map(|_| ())
        .ok_or(TlError::TooManyVectorElements)
}

fn ensure_vector_feasible(
    count: usize,
    element_size: usize,
    remaining: usize,
) -> Result<(), TlError> {
    ensure_vector_write_feasible(count, element_size)?;
    if element_size == 0 {
        return Ok(());
    }
    let required = count
        .checked_mul(element_size)
        .ok_or(TlError::TooManyVectorElements)?;
    if required > remaining {
        Err(TlError::TooManyVectorElements)
    } else {
        Ok(())
    }
}

/// Returns the constructor used to box a scalar `TlValue` for a named TL
/// type. The requested name is checked separately against the constructor's
/// result type; this helper only chooses the concrete built-in constructor.
fn boxed_scalar_constructor_name(name: &str, value: &TlValue<'_>) -> Option<&'static str> {
    match (name, value) {
        ("Int", TlValue::Int(_)) => Some("int"),
        ("Long", TlValue::Long(_)) => Some("long"),
        ("Double", TlValue::Double(_)) => Some("double"),
        ("Int128", TlValue::Int128(_)) => Some("int128"),
        ("Int256", TlValue::Int256(_)) => Some("int256"),
        ("String", TlValue::String(_)) => Some("string"),
        ("Bytes", TlValue::Bytes(_)) => Some("bytes"),
        ("Bool", TlValue::Bool(true)) => Some("boolTrue"),
        ("Bool", TlValue::Bool(false)) => Some("boolFalse"),
        ("True", TlValue::True) => Some("true"),
        ("Null", TlValue::Null) => Some("null"),
        _ => None,
    }
}

/// The dynamic Object representation has no requested type name, so infer
/// the built-in constructor from the value variant instead.
fn boxed_value_constructor_name(value: &TlValue<'_>) -> Option<&'static str> {
    match value {
        TlValue::Int(_) => Some("int"),
        TlValue::Long(_) => Some("long"),
        TlValue::Double(_) => Some("double"),
        TlValue::Int128(_) => Some("int128"),
        TlValue::Int256(_) => Some("int256"),
        TlValue::Bool(true) => Some("boolTrue"),
        TlValue::Bool(false) => Some("boolFalse"),
        TlValue::True => Some("true"),
        TlValue::Null => Some("null"),
        TlValue::String(_) => Some("string"),
        TlValue::Bytes(_) => Some("bytes"),
        TlValue::Vector(_) | TlValue::Object(_) => None,
    }
}

fn ensure_object_constructor(constructor: &GeneratedConstructor) -> Result<(), TlError> {
    if constructor.wire != GeneratedWireKind::Constructor
        || matches!(
            constructor.name,
            "boolTrue" | "boolFalse" | "true" | "null" | "vector"
        )
    {
        Err(TlError::UnsupportedType)
    } else {
        Ok(())
    }
}

fn primitive_result_matches(kind: GeneratedTypeKind, name: &str) -> bool {
    match kind {
        GeneratedTypeKind::Int => name == "int",
        GeneratedTypeKind::Long => name == "long",
        GeneratedTypeKind::Double => name == "double",
        GeneratedTypeKind::Int128 => name == "int128",
        GeneratedTypeKind::Int256 => name == "int256",
        GeneratedTypeKind::Bool => name == "Bool",
        GeneratedTypeKind::String => name == "string",
        GeneratedTypeKind::Bytes => name == "bytes",
        GeneratedTypeKind::True => name == "true",
        _ => false,
    }
}

fn bound_result_matches(ty: &TlType, name: &str, generics: &TlGenerics, depth: usize) -> bool {
    if depth > 64 {
        return false;
    }
    match ty {
        TlType::Named(candidate) => candidate.as_str() == "Object" || candidate.as_str() == name,
        TlType::Int => name == "int",
        TlType::Long => name == "long",
        TlType::Double => name == "double",
        TlType::Int128 => name == "int128",
        TlType::Int256 => name == "int256",
        TlType::Bool => name == "Bool",
        TlType::True => name == "true",
        TlType::String => name == "string",
        TlType::Bytes => name == "bytes",
        TlType::Vector(_) => name == "Vector",
        TlType::BareVector(_) => name == "vector",
        TlType::Generic(generic) => generics
            .get(generic)
            .is_some_and(|bound| bound_result_matches(bound, name, generics, depth + 1)),
        // Object is the dynamic TL Type binding, not a concrete result name.
        TlType::Object => true,
        TlType::Repeat(_, _) => false,
    }
}

fn result_matches(constructor: &GeneratedConstructor, name: &str, generics: &TlGenerics) -> bool {
    if name == "Object" {
        return true;
    }
    let Ok(result) = type_at(constructor.result_type) else {
        return false;
    };
    // A constructor's own name is not a substitute for its result type.
    // Exact constructor-name checks belong to the bare/function lookup paths;
    // accepting them here would let an abstract type decode the wrong value.
    match result.kind {
        GeneratedTypeKind::Named => result.name == name,
        GeneratedTypeKind::Generic => generics
            .get(result.name)
            .is_some_and(|bound| bound_result_matches(bound, name, generics, 0)),
        GeneratedTypeKind::Vector => name == "Vector",
        GeneratedTypeKind::BareVector => name == "vector",
        GeneratedTypeKind::VectorBody => name == "VectorBody",
        kind => primitive_result_matches(kind, name),
    }
}

fn runtime_true(ty: &TlType, generics: &TlGenerics, depth: usize) -> Result<bool, TlError> {
    if depth > 64 {
        return Err(TlError::InvalidGeneric);
    }
    match ty {
        TlType::True => Ok(true),
        TlType::Named(name) => Ok(name.as_str() == "true"),
        TlType::Generic(name) => {
            let bound = generics.get(name).ok_or(TlError::MissingGeneric)?;
            runtime_true(bound, generics, depth + 1)
        }
        _ => Ok(false),
    }
}

fn generated_true(index: u32, generics: &TlGenerics, depth: usize) -> Result<bool, TlError> {
    if depth > 64 {
        return Err(TlError::InvalidGeneric);
    }
    let ty = type_at(index)?;
    match ty.kind {
        GeneratedTypeKind::True => Ok(true),
        GeneratedTypeKind::Named => Ok(ty.name == "true"),
        GeneratedTypeKind::Generic => {
            let bound = generics.get(ty.name).ok_or(TlError::MissingGeneric)?;
            runtime_true(bound, generics, depth + 1)
        }
        _ => Ok(false),
    }
}

fn allowed_flags(
    constructor: &GeneratedConstructor,
) -> Result<BTreeMap<&'static str, u32>, TlError> {
    let mut allowed = BTreeMap::new();
    for parameter in constructor.parameters {
        if parameter.kind == GeneratedParameterKind::Flags
            && !parameter.name.is_empty()
            && allowed.insert(parameter.name, 0).is_some()
        {
            return Err(TlError::FlagMismatch);
        }
    }
    for parameter in constructor.parameters {
        if parameter.kind == GeneratedParameterKind::Value && is_conditional(parameter) {
            if parameter.flag_index >= 32 {
                return Err(TlError::FlagMismatch);
            }
            let mask = allowed
                .get_mut(parameter.flag_name)
                .ok_or(TlError::FlagMismatch)?;
            *mask |= 1_u32 << u32::from(parameter.flag_index);
        }
    }
    Ok(allowed)
}

fn computed_flag_masks(
    object: &TlObject<'_>,
    generics: &TlGenerics,
) -> Result<BTreeMap<&'static str, u32>, TlError> {
    validate_object_fields(object)?;
    let allowed = allowed_flags(object.constructor)?;
    let mut masks: BTreeMap<&'static str, u32> =
        allowed.keys().map(|name| (*name, 0_u32)).collect();

    // A bit is the union of the fields which use it. Several fields can share
    // a bit in the pinned TL schema; they are not alternative constructors.
    for parameter in object.constructor.parameters {
        if parameter.kind != GeneratedParameterKind::Value || !is_conditional(parameter) {
            continue;
        }
        let value = field_value(object, parameter.name);
        let is_true = generated_true(parameter.type_index, generics, 0)?;
        let present = if is_true {
            match value {
                Some(TlValue::Bool(true)) | Some(TlValue::True) => true,
                Some(TlValue::Bool(false)) | None => false,
                Some(_) => return Err(TlError::TypeMismatch),
            }
        } else {
            value.is_some()
        };
        if present {
            let mask = masks
                .get_mut(parameter.flag_name)
                .ok_or(TlError::FlagMismatch)?;
            *mask |= 1_u32 << u32::from(parameter.flag_index);
        }
    }

    // Once a shared bit is set, every non-void field using that bit has a
    // payload on the wire. Void `?true` fields are implied by the bit instead.
    for parameter in object.constructor.parameters {
        if parameter.kind != GeneratedParameterKind::Value || !is_conditional(parameter) {
            continue;
        }
        let bit_is_set = masks
            .get(parameter.flag_name)
            .is_some_and(|mask| *mask & (1_u32 << u32::from(parameter.flag_index)) != 0);
        let is_true = generated_true(parameter.type_index, generics, 0)?;
        let value = field_value(object, parameter.name);
        if is_true {
            if bit_is_set && matches!(value, Some(TlValue::Bool(false))) {
                // The bit is already implied by another field sharing it;
                // explicitly supplying false would contradict the decoded
                // value instead of representing an absent field.
                return Err(TlError::IncompleteFlagGroup);
            }
        } else if bit_is_set && value.is_none() {
            return Err(TlError::IncompleteFlagGroup);
        }
        // An absent void-like field is implied by a bit set by another field.
        // A non-void field sharing that bit must still have its payload.
    }

    for parameter in object.constructor.parameters {
        if parameter.kind == GeneratedParameterKind::Value
            && !is_conditional(parameter)
            && field_value(object, parameter.name).is_none()
        {
            return Err(TlError::MissingField);
        }
    }
    Ok(masks)
}

impl<'a> Reader<'a> {
    /// Decodes a complete constructor, including its constructor ID.
    pub fn read_object(
        &mut self,
        constructor: &'static GeneratedConstructor,
    ) -> Result<TlObject<'a>, TlError> {
        self.read_object_with_generics(constructor, &TlGenerics::new())
    }

    pub fn read_object_with_generics(
        &mut self,
        constructor: &'static GeneratedConstructor,
        generics: &TlGenerics,
    ) -> Result<TlObject<'a>, TlError> {
        self.enter()?;
        let result = self.read_object_full_inner(constructor, generics);
        self.leave();
        result
    }

    /// Decodes a constructor body after `read_constructor` consumed its ID.
    pub fn read_object_body(
        &mut self,
        constructor: &'static GeneratedConstructor,
    ) -> Result<TlObject<'a>, TlError> {
        self.read_object_body_with_generics(constructor, &TlGenerics::new())
    }

    pub fn read_object_body_with_generics(
        &mut self,
        constructor: &'static GeneratedConstructor,
        generics: &TlGenerics,
    ) -> Result<TlObject<'a>, TlError> {
        self.enter()?;
        let result = self.read_constructor_body_inner(constructor, generics);
        self.leave();
        result
    }

    /// Decodes either a primitive constructor value or a full constructor value.
    pub fn read_constructor_value(
        &mut self,
        constructor: &'static GeneratedConstructor,
    ) -> Result<TlValue<'a>, TlError> {
        self.read_constructor_value_with_generics(constructor, &TlGenerics::new())
    }

    pub fn read_constructor_value_with_generics(
        &mut self,
        constructor: &'static GeneratedConstructor,
        generics: &TlGenerics,
    ) -> Result<TlValue<'a>, TlError> {
        self.enter()?;
        let result = self.read_constructor_value_full_inner(constructor, generics);
        self.leave();
        result
    }

    /// Generic-aware counterpart of `read_value` for named, generic, repeated,
    /// and object types. Primitive and vector behavior is identical on the wire.
    pub fn read_value_with_generics(
        &mut self,
        ty: &TlType,
        generics: &TlGenerics,
    ) -> Result<TlValue<'a>, TlError> {
        self.enter()?;
        let result = self.read_value_inner(ty, generics);
        self.leave();
        result
    }

    fn read_object_full_inner(
        &mut self,
        constructor: &'static GeneratedConstructor,
        generics: &TlGenerics,
    ) -> Result<TlObject<'a>, TlError> {
        ensure_object_constructor(constructor)?;
        let id = self.read_u32()?;
        let actual = generated_constructor_by_id(id).ok_or(TlError::InvalidConstructor)?;
        if actual.id != constructor.id || actual.name != constructor.name {
            return Err(TlError::TypeMismatch);
        }
        self.read_constructor_body_inner(actual, generics)
    }

    fn read_constructor_value_full_inner(
        &mut self,
        constructor: &'static GeneratedConstructor,
        generics: &TlGenerics,
    ) -> Result<TlValue<'a>, TlError> {
        match constructor.wire {
            GeneratedWireKind::Primitive | GeneratedWireKind::FixedPrimitive => {
                self.read_primitive_constructor(constructor)
            }
            GeneratedWireKind::Constructor => {
                let id = self.read_u32()?;
                let actual = generated_constructor_by_id(id).ok_or(TlError::InvalidConstructor)?;
                if actual.id != constructor.id || actual.name != constructor.name {
                    return Err(TlError::TypeMismatch);
                }
                self.read_constructor_body_value(actual, generics)
            }
        }
    }

    fn read_primitive_constructor(
        &mut self,
        constructor: &GeneratedConstructor,
    ) -> Result<TlValue<'a>, TlError> {
        match constructor.name {
            "int" => self.read_i32().map(TlValue::Int),
            "long" => self.read_i64().map(TlValue::Long),
            "double" => self.read_f64().map(TlValue::Double),
            "int128" => self.read_int128().map(TlValue::Int128),
            "int256" => self.read_int256().map(TlValue::Int256),
            "string" => self.read_string().map(TlValue::String),
            "bytes" => self.read_bytes().map(TlValue::Bytes),
            _ => Err(TlError::UnsupportedType),
        }
    }

    fn read_constructor_body_value(
        &mut self,
        constructor: &'static GeneratedConstructor,
        generics: &TlGenerics,
    ) -> Result<TlValue<'a>, TlError> {
        match constructor.name {
            "boolTrue" => Ok(TlValue::Bool(true)),
            "boolFalse" => Ok(TlValue::Bool(false)),
            "true" => Ok(TlValue::True),
            "null" => Ok(TlValue::Null),
            "vector" => self
                .read_vector_constructor_body(generics)
                .map(TlValue::Vector),
            _ if constructor.wire == GeneratedWireKind::Constructor => self
                .read_constructor_body_inner(constructor, generics)
                .map(TlValue::Object),
            _ => self.read_primitive_constructor(constructor),
        }
    }

    fn read_generic_bound(
        &mut self,
        bound: &TlType,
        generics: &TlGenerics,
    ) -> Result<TlValue<'a>, TlError> {
        match bound {
            TlType::Named(name) => self.read_named_inner_mode(name, generics, true),
            // A generic query may be an RPC function whose result is the
            // bound type. A plain Object field still uses read_any_inner's
            // non-function mode.
            TlType::Object => self.read_any_inner_mode(generics, true),
            _ => {
                // Re-enter through the bounded public path so a cyclic
                // generic binding cannot recurse without a depth check.
                self.read_value_with_generics(bound, generics)
            }
        }
    }

    fn read_value_inner(
        &mut self,
        ty: &TlType,
        generics: &TlGenerics,
    ) -> Result<TlValue<'a>, TlError> {
        match ty {
            TlType::Int => self.read_i32().map(TlValue::Int),
            TlType::Long => self.read_i64().map(TlValue::Long),
            TlType::Double => self.read_f64().map(TlValue::Double),
            TlType::Int128 => self.read_int128().map(TlValue::Int128),
            TlType::Int256 => self.read_int256().map(TlValue::Int256),
            TlType::Bool => self.read_bool(),
            TlType::True => self.read_true(),
            TlType::String => self.read_string().map(TlValue::String),
            TlType::Bytes => self.read_bytes().map(TlValue::Bytes),
            TlType::Vector(element) => self
                .read_dynamic_vector(element, generics, true)
                .map(TlValue::Vector),
            TlType::BareVector(element) => self
                .read_dynamic_vector(element, generics, false)
                .map(TlValue::Vector),
            TlType::Named(name) => self.read_named_inner(name, generics),
            TlType::Generic(name) => {
                let bound = generics.get(name).ok_or(TlError::MissingGeneric)?;
                self.read_generic_bound(bound, generics)
            }
            TlType::Repeat(count, element) => self.read_dynamic_repeat(*count, element, generics),
            TlType::Object => self.read_any_inner(generics),
        }
    }

    fn read_bool(&mut self) -> Result<TlValue<'a>, TlError> {
        let id = self.read_u32()?;
        match id {
            TL_BOOL_TRUE_CONSTRUCTOR_ID => Ok(TlValue::Bool(true)),
            TL_BOOL_FALSE_CONSTRUCTOR_ID => Ok(TlValue::Bool(false)),
            _ if generated_constructor_by_id(id).is_some() => Err(TlError::InvalidResultType),
            _ => Err(TlError::InvalidConstructor),
        }
    }

    fn read_true(&mut self) -> Result<TlValue<'a>, TlError> {
        // Lowercase bare `true` is the TL void-like type and has no payload.
        Ok(TlValue::True)
    }

    fn read_dynamic_vector(
        &mut self,
        element: &TlType,
        generics: &TlGenerics,
        boxed: bool,
    ) -> Result<Vec<TlValue<'a>>, TlError> {
        if boxed && self.read_u32()? != TL_VECTOR_CONSTRUCTOR_ID {
            return Err(TlError::InvalidConstructor);
        }
        let count = self.read_vector_length()?;
        let element_size = minimum_dynamic_size(element, generics, 0)?;
        ensure_vector_feasible(count, element_size, self.remaining())?;
        let mut values = Vec::new();
        for _ in 0..count {
            let value = self.read_value_with_generics(element, generics)?;
            values
                .try_reserve(1)
                .map_err(|_| TlError::AllocationFailed)?;
            values.push(value);
        }
        Ok(values)
    }

    fn read_dynamic_repeat(
        &mut self,
        count: usize,
        element: &TlType,
        generics: &TlGenerics,
    ) -> Result<TlValue<'a>, TlError> {
        if count == 0 || count > MAX_VECTOR_ELEMENTS {
            return Err(TlError::InvalidRepeatLength);
        }
        let element_size = minimum_dynamic_size(element, generics, 0)?;
        ensure_vector_feasible(count, element_size, self.remaining())?;
        let mut values = Vec::new();
        for _ in 0..count {
            let value = self.read_value_with_generics(element, generics)?;
            values
                .try_reserve(1)
                .map_err(|_| TlError::AllocationFailed)?;
            values.push(value);
        }
        Ok(TlValue::Vector(values))
    }

    fn read_named_inner(
        &mut self,
        name: &str,
        generics: &TlGenerics,
    ) -> Result<TlValue<'a>, TlError> {
        self.read_named_inner_mode(name, generics, false)
    }

    fn read_named_constructor(
        &mut self,
        name: &str,
        generics: &TlGenerics,
        allow_functions: bool,
        id: u32,
    ) -> Result<TlValue<'a>, TlError> {
        let constructor = generated_constructor_by_id(id).ok_or(TlError::InvalidConstructor)?;
        let exact_function = allow_functions
            && constructor.category == GeneratedCategory::Function
            && is_bare_named_type(name)
            && constructor.name == name;
        if (!allow_functions && constructor.category != GeneratedCategory::Type)
            || (!exact_function && !result_matches(constructor, name, generics))
        {
            return Err(TlError::InvalidResultType);
        }
        self.read_constructor_body_value(constructor, generics)
    }

    fn read_bare_constructor_value(
        &mut self,
        constructor: &'static GeneratedConstructor,
        generics: &TlGenerics,
    ) -> Result<TlValue<'a>, TlError> {
        if constructor.category != GeneratedCategory::Type {
            return Err(TlError::InvalidResultType);
        }
        // A lowercase constructor used as a type denotes its bare form: the
        // constructor ID is implied and only the body is present on the wire.
        self.read_constructor_body_value(constructor, generics)
    }

    fn read_named_inner_mode(
        &mut self,
        name: &str,
        generics: &TlGenerics,
        allow_functions: bool,
    ) -> Result<TlValue<'a>, TlError> {
        if let Some(bare_name) = name.strip_prefix('%') {
            let constructor = resolve_bare_constructor(bare_name, generics)?;
            return self.read_bare_constructor_value(constructor, generics);
        }
        if name == "Object" {
            return self.read_any_inner_mode(generics, allow_functions);
        }
        if name == "Vector" {
            let id = self.read_u32()?;
            let constructor = generated_constructor_by_id(id).ok_or(TlError::InvalidConstructor)?;
            if constructor.name != "vector" {
                return Err(TlError::InvalidResultType);
            }
            return self
                .read_vector_constructor_body(generics)
                .map(TlValue::Vector);
        }
        if is_bare_named_type(name) {
            let constructor = bare_constructor_by_name(name, generics)?;
            if constructor.category == GeneratedCategory::Function {
                if !allow_functions {
                    return Err(TlError::InvalidResultType);
                }
                // RPC functions are always boxed requests, even though their
                // constructor names begin with a lowercase letter.
                let id = self.read_u32()?;
                return self.read_named_constructor(name, generics, true, id);
            }
            return self.read_bare_constructor_value(constructor, generics);
        }
        // Uppercase type names are boxed. The constructor ID selects the
        // concrete constructor and result_matches checks its abstract type.
        let id = self.read_u32()?;
        self.read_named_constructor(name, generics, allow_functions, id)
    }

    fn read_any_inner(&mut self, generics: &TlGenerics) -> Result<TlValue<'a>, TlError> {
        self.read_any_inner_mode(generics, false)
    }

    fn read_any_inner_mode(
        &mut self,
        _generics: &TlGenerics,
        allow_functions: bool,
    ) -> Result<TlValue<'a>, TlError> {
        let id = self.read_u32()?;
        let constructor = generated_constructor_by_id(id).ok_or(TlError::InvalidConstructor)?;
        if !allow_functions && constructor.category != GeneratedCategory::Type {
            return Err(TlError::InvalidResultType);
        }
        if constructor.name == "vector" {
            // Object does not carry the vector's type argument. Its dynamic
            // representation is Vector<Object>; callers needing another
            // element type must use an explicit vector/generic binding.
            return self.read_dynamic_object_vector_body().map(TlValue::Vector);
        }
        // Do not leak a caller's generic bindings into an untyped Object.
        // Nested polymorphic values must be supplied with their own bindings.
        // Primitive and fixed-width constructors still have a payload after
        // their boxed ID; only the bare field API omits that ID.
        self.read_constructor_body_value(constructor, &TlGenerics::new())
    }

    fn read_dynamic_object_vector_body(&mut self) -> Result<Vec<TlValue<'a>>, TlError> {
        let count = self.read_vector_length()?;
        ensure_vector_feasible(count, 4, self.remaining())?;
        let mut values = Vec::new();
        for _ in 0..count {
            let value = self.read_value_with_generics(&TlType::Object, &TlGenerics::new())?;
            values
                .try_reserve(1)
                .map_err(|_| TlError::AllocationFailed)?;
            values.push(value);
        }
        Ok(values)
    }

    fn read_vector_constructor_body(
        &mut self,
        generics: &TlGenerics,
    ) -> Result<Vec<TlValue<'a>>, TlError> {
        let Some(element) = generics.get("t") else {
            // With no type argument the only self-describing dynamic form is
            // Vector<Object>. In particular, an empty vector is decodable
            // without inventing an element binding.
            return self.read_dynamic_object_vector_body();
        };
        let count = self.read_vector_length()?;
        let element_size = minimum_dynamic_size(element, generics, 0)?;
        ensure_vector_feasible(count, element_size, self.remaining())?;
        let mut values = Vec::new();
        for _ in 0..count {
            let value = self.read_value_with_generics(element, generics)?;
            values
                .try_reserve(1)
                .map_err(|_| TlError::AllocationFailed)?;
            values.push(value);
        }
        Ok(values)
    }

    fn read_generated_type(
        &mut self,
        index: u32,
        generics: &TlGenerics,
    ) -> Result<TlValue<'a>, TlError> {
        self.enter()?;
        let result = self.read_generated_type_inner(index, generics);
        self.leave();
        result
    }

    fn read_generated_type_inner(
        &mut self,
        index: u32,
        generics: &TlGenerics,
    ) -> Result<TlValue<'a>, TlError> {
        let ty = type_at(index)?;
        match ty.kind {
            GeneratedTypeKind::Int => self.read_i32().map(TlValue::Int),
            GeneratedTypeKind::Long => self.read_i64().map(TlValue::Long),
            GeneratedTypeKind::Double => self.read_f64().map(TlValue::Double),
            GeneratedTypeKind::Int128 => self.read_int128().map(TlValue::Int128),
            GeneratedTypeKind::Int256 => self.read_int256().map(TlValue::Int256),
            GeneratedTypeKind::Bool => self.read_bool(),
            GeneratedTypeKind::String => self.read_string().map(TlValue::String),
            GeneratedTypeKind::Bytes => self.read_bytes().map(TlValue::Bytes),
            GeneratedTypeKind::True => self.read_true(),
            GeneratedTypeKind::Named => self.read_named_inner(ty.name, generics),
            GeneratedTypeKind::Generic => {
                let bound = generics.get(ty.name).ok_or(TlError::MissingGeneric)?;
                self.read_generic_bound(bound, generics)
            }
            GeneratedTypeKind::Vector => self
                .read_generated_vector(ty.element, generics, true)
                .map(TlValue::Vector),
            GeneratedTypeKind::BareVector | GeneratedTypeKind::VectorBody => self
                .read_generated_vector(ty.element, generics, false)
                .map(TlValue::Vector),
            GeneratedTypeKind::Repeat => self.read_generated_repeat(index, generics),
        }
    }

    fn read_generated_vector(
        &mut self,
        element: u32,
        generics: &TlGenerics,
        boxed: bool,
    ) -> Result<Vec<TlValue<'a>>, TlError> {
        if boxed && self.read_u32()? != TL_VECTOR_CONSTRUCTOR_ID {
            return Err(TlError::InvalidConstructor);
        }
        let count = self.read_vector_length()?;
        let element_size = minimum_generated_size(element, generics, 0)?;
        ensure_vector_feasible(count, element_size, self.remaining())?;
        let mut values = Vec::new();
        for _ in 0..count {
            let value = self.read_generated_type(element, generics)?;
            values
                .try_reserve(1)
                .map_err(|_| TlError::AllocationFailed)?;
            values.push(value);
        }
        Ok(values)
    }

    fn read_generated_repeat(
        &mut self,
        index: u32,
        generics: &TlGenerics,
    ) -> Result<TlValue<'a>, TlError> {
        let ty = type_at(index)?;
        let count = ty.repeat;
        if count == 0 || count > MAX_VECTOR_ELEMENTS {
            return Err(TlError::InvalidRepeatLength);
        }
        let element_size = minimum_generated_size(ty.element, generics, 0)?;
        ensure_vector_feasible(count, element_size, self.remaining())?;
        let mut values = Vec::new();
        for _ in 0..count {
            let value = self.read_generated_type(ty.element, generics)?;
            values
                .try_reserve(1)
                .map_err(|_| TlError::AllocationFailed)?;
            values.push(value);
        }
        Ok(TlValue::Vector(values))
    }

    fn read_constructor_body_inner(
        &mut self,
        constructor: &'static GeneratedConstructor,
        generics: &TlGenerics,
    ) -> Result<TlObject<'a>, TlError> {
        ensure_object_constructor(constructor)?;
        let allowed = allowed_flags(constructor)?;
        let mut masks: BTreeMap<&'static str, u32> = BTreeMap::new();
        let mut fields = Vec::new();
        for parameter in constructor.parameters {
            match parameter.kind {
                GeneratedParameterKind::Generic => {}
                GeneratedParameterKind::ConstructorId => {
                    return Err(TlError::UnsupportedType);
                }
                GeneratedParameterKind::Flags => {
                    let mask = self.read_u32()?;
                    let allowed_mask = allowed
                        .get(parameter.name)
                        .copied()
                        .ok_or(TlError::FlagMismatch)?;
                    if mask & !allowed_mask != 0 {
                        return Err(TlError::UnknownFlagBits);
                    }
                    if masks.insert(parameter.name, mask).is_some() {
                        return Err(TlError::FlagMismatch);
                    }
                }
                GeneratedParameterKind::Value => {
                    let present = if is_conditional(parameter) {
                        let mask = masks
                            .get(parameter.flag_name)
                            .copied()
                            .ok_or(TlError::FlagMismatch)?;
                        mask & (1_u32 << u32::from(parameter.flag_index)) != 0
                    } else {
                        true
                    };
                    if !present {
                        continue;
                    }
                    let value = if is_conditional(parameter)
                        && generated_true(parameter.type_index, generics, 0)?
                    {
                        // A conditional `true` is represented solely by its bit.
                        TlValue::Bool(true)
                    } else {
                        self.read_generated_type(parameter.type_index, generics)?
                    };
                    fields.push(super::TlField::new(parameter.name, value));
                }
            }
        }
        Ok(TlObject {
            constructor,
            fields,
        })
    }
}

impl Writer {
    /// Encodes a complete constructor, including its constructor ID.
    pub fn write_object(&mut self, object: &TlObject<'_>) -> Result<(), TlError> {
        self.write_object_with_generics(object, &TlGenerics::new())
    }

    pub fn write_object_with_generics(
        &mut self,
        object: &TlObject<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        let checkpoint = self.as_slice().len();
        self.enter()?;
        let result = self.write_object_full_inner(object, generics);
        self.leave();
        if result.is_err() {
            self.truncate(checkpoint);
        }
        result
    }

    /// Encodes only a constructor body, useful after writing an ID separately.
    pub fn write_object_body(&mut self, object: &TlObject<'_>) -> Result<(), TlError> {
        self.write_object_body_with_generics(object, &TlGenerics::new())
    }

    pub fn write_object_body_with_generics(
        &mut self,
        object: &TlObject<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        let checkpoint = self.as_slice().len();
        self.enter()?;
        let result = self.write_constructor_body_inner(object, generics);
        self.leave();
        if result.is_err() {
            self.truncate(checkpoint);
        }
        result
    }

    pub fn write_constructor_value(
        &mut self,
        constructor: &'static GeneratedConstructor,
        value: &TlValue<'_>,
    ) -> Result<(), TlError> {
        self.write_constructor_value_with_generics(constructor, value, &TlGenerics::new())
    }

    pub fn write_constructor_value_with_generics(
        &mut self,
        constructor: &'static GeneratedConstructor,
        value: &TlValue<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        let checkpoint = self.as_slice().len();
        self.enter()?;
        let result = self.write_constructor_value_full_inner(constructor, value, generics);
        self.leave();
        if result.is_err() {
            self.truncate(checkpoint);
        }
        result
    }

    /// Generic-aware counterpart of `write_value`.
    pub fn write_value_with_generics(
        &mut self,
        ty: &TlType,
        value: &TlValue<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        let checkpoint = self.as_slice().len();
        self.enter()?;
        let result = self.write_value_inner(ty, value, generics);
        self.leave();
        if result.is_err() {
            self.truncate(checkpoint);
        }
        result
    }

    fn write_object_full_inner(
        &mut self,
        object: &TlObject<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        ensure_object_constructor(object.constructor)?;
        // Validate the complete field set before emitting any bytes.
        computed_flag_masks(object, generics)?;
        self.write_u32(object.constructor.id)?;
        self.write_constructor_body_inner(object, generics)
    }

    fn write_constructor_value_full_inner(
        &mut self,
        constructor: &'static GeneratedConstructor,
        value: &TlValue<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        // Primitive and fixed primitive constructors expose their bare payload
        // through this API. Ordinary and special constructors are boxed here;
        // named bare types use write_constructor_value_mode directly.
        let boxed = constructor.wire == GeneratedWireKind::Constructor;
        self.write_constructor_value_mode(constructor, value, generics, boxed)
    }

    fn write_constructor_value_mode(
        &mut self,
        constructor: &'static GeneratedConstructor,
        value: &TlValue<'_>,
        generics: &TlGenerics,
        boxed: bool,
    ) -> Result<(), TlError> {
        match constructor.wire {
            GeneratedWireKind::Primitive | GeneratedWireKind::FixedPrimitive => {
                if boxed {
                    self.write_u32(constructor.id)?;
                }
                self.write_primitive_constructor(constructor, value)
            }
            GeneratedWireKind::Constructor => match constructor.name {
                "boolTrue" => {
                    if !matches!(value, TlValue::Bool(true)) {
                        return Err(TlError::TypeMismatch);
                    }
                    if boxed {
                        self.write_u32(constructor.id)
                    } else {
                        Ok(())
                    }
                }
                "boolFalse" => {
                    if !matches!(value, TlValue::Bool(false)) {
                        return Err(TlError::TypeMismatch);
                    }
                    if boxed {
                        self.write_u32(constructor.id)
                    } else {
                        Ok(())
                    }
                }
                "true" => {
                    if !matches!(value, TlValue::True) {
                        return Err(TlError::TypeMismatch);
                    }
                    if boxed {
                        self.write_u32(TL_TRUE_CONSTRUCTOR_ID)
                    } else {
                        Ok(())
                    }
                }
                "null" => {
                    if !matches!(value, TlValue::Null) {
                        return Err(TlError::TypeMismatch);
                    }
                    if boxed {
                        self.write_u32(constructor.id)
                    } else {
                        Ok(())
                    }
                }
                "vector" => {
                    let TlValue::Vector(values) = value else {
                        return Err(TlError::TypeMismatch);
                    };
                    if boxed {
                        self.write_u32(constructor.id)?;
                    }
                    self.write_vector_constructor_body(values, generics)
                }
                _ => {
                    ensure_object_constructor(constructor)?;
                    let TlValue::Object(object) = value else {
                        return Err(TlError::TypeMismatch);
                    };
                    if object.constructor.id != constructor.id {
                        return Err(TlError::TypeMismatch);
                    }
                    computed_flag_masks(object, generics)?;
                    if boxed {
                        self.write_u32(constructor.id)?;
                    }
                    self.write_constructor_body_inner(object, generics)
                }
            },
        }
    }

    fn write_primitive_constructor(
        &mut self,
        constructor: &GeneratedConstructor,
        value: &TlValue<'_>,
    ) -> Result<(), TlError> {
        match (constructor.name, value) {
            ("int", TlValue::Int(value)) => self.write_i32(*value),
            ("long", TlValue::Long(value)) => self.write_i64(*value),
            ("double", TlValue::Double(value)) => self.write_f64(*value),
            ("int128", TlValue::Int128(value)) => self.write_int128(value),
            ("int256", TlValue::Int256(value)) => self.write_int256(value),
            ("string", TlValue::String(value)) => self.write_bytes(value.as_bytes()),
            ("bytes", TlValue::Bytes(value)) => self.write_bytes(value),
            _ => Err(TlError::TypeMismatch),
        }
    }

    fn write_value_inner(
        &mut self,
        ty: &TlType,
        value: &TlValue<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        match (ty, value) {
            (TlType::Int, TlValue::Int(value)) => self.write_i32(*value),
            (TlType::Long, TlValue::Long(value)) => self.write_i64(*value),
            (TlType::Double, TlValue::Double(value)) => self.write_f64(*value),
            (TlType::Int128, TlValue::Int128(value)) => self.write_int128(value),
            (TlType::Int256, TlValue::Int256(value)) => self.write_int256(value),
            (TlType::Bool, TlValue::Bool(value)) => self.write_bool(*value),
            (TlType::True, TlValue::True) => self.write_true(),
            (TlType::String, TlValue::String(value)) => self.write_bytes(value.as_bytes()),
            (TlType::Bytes, TlValue::Bytes(value)) => self.write_bytes(value),
            (TlType::Vector(element), TlValue::Vector(values)) => {
                self.write_dynamic_vector(element, values, generics, true)
            }
            (TlType::BareVector(element), TlValue::Vector(values)) => {
                self.write_dynamic_vector(element, values, generics, false)
            }
            (TlType::Named(name), _) => self.write_named_inner(name, value, generics),
            (TlType::Generic(name), _) => {
                let bound = generics.get(name).ok_or(TlError::MissingGeneric)?;
                self.write_generic_bound(bound, value, generics)
            }
            (TlType::Repeat(count, element), TlValue::Vector(values)) => {
                self.write_dynamic_repeat(*count, element, values, generics)
            }
            (TlType::Object, _) => self.write_any_value_inner(value, generics),
            _ => Err(TlError::TypeMismatch),
        }
    }

    fn write_bool(&mut self, value: bool) -> Result<(), TlError> {
        let id = if value {
            TL_BOOL_TRUE_CONSTRUCTOR_ID
        } else {
            TL_BOOL_FALSE_CONSTRUCTOR_ID
        };
        self.write_u32(id)
    }

    fn write_true(&mut self) -> Result<(), TlError> {
        Ok(())
    }

    fn write_dynamic_vector(
        &mut self,
        element: &TlType,
        values: &[TlValue<'_>],
        generics: &TlGenerics,
        boxed: bool,
    ) -> Result<(), TlError> {
        let element_size = minimum_dynamic_size(element, generics, 0)?;
        ensure_vector_write_feasible(values.len(), element_size)?;
        if boxed {
            self.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        }
        self.write_vector_length(values.len())?;
        for value in values {
            self.write_value_with_generics(element, value, generics)?;
        }
        Ok(())
    }

    fn write_dynamic_repeat(
        &mut self,
        count: usize,
        element: &TlType,
        values: &[TlValue<'_>],
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        if count == 0 || count > MAX_VECTOR_ELEMENTS || values.len() != count {
            return Err(TlError::InvalidRepeatLength);
        }
        let element_size = minimum_dynamic_size(element, generics, 0)?;
        ensure_vector_write_feasible(values.len(), element_size)?;
        for value in values {
            self.write_value_with_generics(element, value, generics)?;
        }
        Ok(())
    }

    fn write_dynamic_object_vector_body(&mut self, values: &[TlValue<'_>]) -> Result<(), TlError> {
        ensure_vector_write_feasible(values.len(), 4)?;
        self.write_vector_length(values.len())?;
        for value in values {
            // Dynamic Object vectors contain boxed Object elements. Use a
            // fresh binding set so an unrelated outer `t` cannot change the
            // element wire format.
            self.write_value_with_generics(&TlType::Object, value, &TlGenerics::new())?;
        }
        Ok(())
    }

    fn write_any_value_inner(
        &mut self,
        value: &TlValue<'_>,
        _generics: &TlGenerics,
    ) -> Result<(), TlError> {
        self.write_any_value_mode(value, false)
    }

    fn write_any_value_mode(
        &mut self,
        value: &TlValue<'_>,
        allow_functions: bool,
    ) -> Result<(), TlError> {
        match value {
            TlValue::Vector(values) => {
                self.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
                self.write_dynamic_object_vector_body(values)
            }
            TlValue::Object(object) => {
                if !allow_functions && object.constructor.category != GeneratedCategory::Type {
                    return Err(TlError::InvalidResultType);
                }
                self.write_object_full_inner(object, &TlGenerics::new())
            }
            _ => {
                let constructor_name =
                    boxed_value_constructor_name(value).ok_or(TlError::TypeMismatch)?;
                let constructor = generated_constructor_by_name(constructor_name)
                    .ok_or(TlError::InvalidConstructor)?;
                // Boxing a primitive retains both its constructor ID and its
                // bare payload. Fixed-width values therefore remain 16/32
                // bytes after the ID, rather than becoming schema markers.
                self.write_constructor_value_mode(constructor, value, &TlGenerics::new(), true)
            }
        }
    }

    fn write_generic_bound(
        &mut self,
        bound: &TlType,
        value: &TlValue<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        match bound {
            TlType::Named(name) => self.write_named_inner_mode(name, value, generics, true),
            TlType::Object => self.write_any_value_mode(value, true),
            _ => self.write_value_with_generics(bound, value, generics),
        }
    }

    fn write_named_inner(
        &mut self,
        name: &str,
        value: &TlValue<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        self.write_named_inner_mode(name, value, generics, false)
    }

    fn write_named_inner_mode(
        &mut self,
        name: &str,
        value: &TlValue<'_>,
        generics: &TlGenerics,
        allow_functions: bool,
    ) -> Result<(), TlError> {
        if let Some(bare_name) = name.strip_prefix('%') {
            let constructor = resolve_bare_constructor(bare_name, generics)?;
            return self.write_constructor_value_mode(constructor, value, generics, false);
        }
        if name == "Object" {
            return self.write_any_value_mode(value, allow_functions);
        }
        if name == "Vector" {
            let TlValue::Vector(values) = value else {
                return Err(TlError::TypeMismatch);
            };
            self.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
            return self.write_vector_constructor_body(values, generics);
        }
        if is_bare_named_type(name) {
            let constructor = bare_constructor_by_name(name, generics)?;
            if constructor.category == GeneratedCategory::Function {
                if !allow_functions {
                    return Err(TlError::InvalidResultType);
                }
                // Functions are RPC requests and always retain their ID. A
                // lowercase function reference names one exact constructor,
                // not every function with the same result type.
                let TlValue::Object(object) = value else {
                    return Err(TlError::TypeMismatch);
                };
                if object.constructor.category != GeneratedCategory::Function
                    || object.constructor.name != name
                {
                    return Err(TlError::InvalidResultType);
                }
                return self.write_constructor_value_mode(constructor, value, generics, true);
            }
            // Lowercase type constructors use their bare body without an ID.
            return self.write_constructor_value_mode(constructor, value, generics, false);
        }
        if let Some(constructor_name) = boxed_scalar_constructor_name(name, value) {
            let constructor = generated_constructor_by_name(constructor_name)
                .ok_or(TlError::InvalidConstructor)?;
            if constructor.category != GeneratedCategory::Type
                || !result_matches(constructor, name, generics)
            {
                return Err(TlError::InvalidResultType);
            }
            return self.write_constructor_value_mode(constructor, value, generics, true);
        }
        let TlValue::Object(object) = value else {
            return Err(TlError::TypeMismatch);
        };
        if (!allow_functions && object.constructor.category != GeneratedCategory::Type)
            || !result_matches(object.constructor, name, generics)
        {
            return Err(TlError::InvalidResultType);
        }
        self.write_object_full_inner(object, generics)
    }

    fn write_vector_constructor_body(
        &mut self,
        values: &[TlValue<'_>],
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        let Some(element) = generics.get("t") else {
            return self.write_dynamic_object_vector_body(values);
        };
        let element_size = minimum_dynamic_size(element, generics, 0)?;
        ensure_vector_write_feasible(values.len(), element_size)?;
        self.write_vector_length(values.len())?;
        for value in values {
            self.write_value_with_generics(element, value, generics)?;
        }
        Ok(())
    }

    fn write_generated_type(
        &mut self,
        index: u32,
        value: &TlValue<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        let checkpoint = self.as_slice().len();
        self.enter()?;
        let result = self.write_generated_type_inner(index, value, generics);
        self.leave();
        if result.is_err() {
            self.truncate(checkpoint);
        }
        result
    }

    fn write_generated_type_inner(
        &mut self,
        index: u32,
        value: &TlValue<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        let ty = type_at(index)?;
        match (ty.kind, value) {
            (GeneratedTypeKind::Int, TlValue::Int(value)) => self.write_i32(*value),
            (GeneratedTypeKind::Long, TlValue::Long(value)) => self.write_i64(*value),
            (GeneratedTypeKind::Double, TlValue::Double(value)) => self.write_f64(*value),
            (GeneratedTypeKind::Int128, TlValue::Int128(value)) => self.write_int128(value),
            (GeneratedTypeKind::Int256, TlValue::Int256(value)) => self.write_int256(value),
            (GeneratedTypeKind::Bool, TlValue::Bool(value)) => self.write_bool(*value),
            (GeneratedTypeKind::String, TlValue::String(value)) => {
                self.write_bytes(value.as_bytes())
            }
            (GeneratedTypeKind::Bytes, TlValue::Bytes(value)) => self.write_bytes(value),
            (GeneratedTypeKind::True, TlValue::True) => self.write_true(),
            (GeneratedTypeKind::Named, _) => self.write_named_inner(ty.name, value, generics),
            (GeneratedTypeKind::Generic, _) => {
                let bound = generics.get(ty.name).ok_or(TlError::MissingGeneric)?;
                self.write_generic_bound(bound, value, generics)
            }
            (GeneratedTypeKind::Vector, TlValue::Vector(values)) => {
                self.write_generated_vector(ty.element, values, generics, true)
            }
            (
                GeneratedTypeKind::BareVector | GeneratedTypeKind::VectorBody,
                TlValue::Vector(values),
            ) => self.write_generated_vector(ty.element, values, generics, false),
            (GeneratedTypeKind::Repeat, TlValue::Vector(values)) => {
                self.write_generated_repeat(index, values, generics)
            }
            _ => Err(TlError::TypeMismatch),
        }
    }

    fn write_generated_vector(
        &mut self,
        element: u32,
        values: &[TlValue<'_>],
        generics: &TlGenerics,
        boxed: bool,
    ) -> Result<(), TlError> {
        let element_size = minimum_generated_size(element, generics, 0)?;
        ensure_vector_write_feasible(values.len(), element_size)?;
        if boxed {
            self.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        }
        self.write_vector_length(values.len())?;
        for value in values {
            self.write_generated_type(element, value, generics)?;
        }
        Ok(())
    }

    fn write_generated_repeat(
        &mut self,
        index: u32,
        values: &[TlValue<'_>],
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        let ty = type_at(index)?;
        if ty.repeat == 0 || ty.repeat > MAX_VECTOR_ELEMENTS || values.len() != ty.repeat {
            return Err(TlError::InvalidRepeatLength);
        }
        let element_size = minimum_generated_size(ty.element, generics, 0)?;
        ensure_vector_write_feasible(values.len(), element_size)?;
        for value in values {
            self.write_generated_type(ty.element, value, generics)?;
        }
        Ok(())
    }

    fn write_constructor_body_inner(
        &mut self,
        object: &TlObject<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        ensure_object_constructor(object.constructor)?;
        let masks = computed_flag_masks(object, generics)?;
        for parameter in object.constructor.parameters {
            match parameter.kind {
                GeneratedParameterKind::Generic => {}
                GeneratedParameterKind::ConstructorId => {
                    return Err(TlError::UnsupportedType);
                }
                GeneratedParameterKind::Flags => {
                    let mask = masks
                        .get(parameter.name)
                        .copied()
                        .ok_or(TlError::FlagMismatch)?;
                    self.write_u32(mask)?;
                }
                GeneratedParameterKind::Value => {
                    let present = if is_conditional(parameter) {
                        let mask = masks
                            .get(parameter.flag_name)
                            .copied()
                            .ok_or(TlError::FlagMismatch)?;
                        mask & (1_u32 << u32::from(parameter.flag_index)) != 0
                    } else {
                        true
                    };
                    if !present {
                        continue;
                    }
                    let value = field_value(object, parameter.name);
                    if is_conditional(parameter)
                        && generated_true(parameter.type_index, generics, 0)?
                    {
                        match value {
                            None
                            | Some(TlValue::Bool(true))
                            | Some(TlValue::Bool(false))
                            | Some(TlValue::True) => {
                                // No payload or constructor ID is written for a
                                // conditional `true`; false is treated as absent.
                            }
                            Some(_) => return Err(TlError::TypeMismatch),
                        }
                    } else {
                        let value = value.ok_or(TlError::MissingField)?;
                        self.write_generated_type(parameter.type_index, value, generics)?;
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{TlString, generated_constructor_by_name};
    use alloc::{format, vec};

    fn constructor(name: &str) -> &'static GeneratedConstructor {
        generated_constructor_by_name(name).expect("pinned constructor must be generated")
    }

    #[test]
    fn fixed_primitives_have_no_constructor_prefix() -> Result<(), TlError> {
        let int128 = constructor("int128");
        let value = TlValue::Int128([7_u8; 16]);
        let mut writer = Writer::new();
        writer.write_constructor_value(int128, &value)?;
        assert_eq!(writer.as_slice(), &[7_u8; 16]);
        let mut reader = Reader::new(writer.as_slice());
        assert_eq!(reader.read_constructor_value(int128)?, value);
        reader.finish()
    }

    #[test]
    fn boxed_core_vector_round_trip() -> Result<(), TlError> {
        let ack = constructor("msgs_ack");
        let object = TlObject::new(ack).with_field(
            "msg_ids",
            TlValue::Vector(vec![TlValue::Long(11), TlValue::Long(-12)]),
        );
        let mut writer = Writer::new();
        writer.write_object(&object)?;
        assert_eq!(&writer.as_slice()[..4], &ack.id.to_le_bytes());
        assert_eq!(
            &writer.as_slice()[4..8],
            &TL_VECTOR_CONSTRUCTOR_ID.to_le_bytes()
        );
        let mut reader = Reader::new(writer.as_slice());
        assert_eq!(reader.read_object(ack)?, object);
        reader.finish()
    }

    #[test]
    fn bare_core_vector_round_trip() -> Result<(), TlError> {
        let salt = constructor("future_salt");
        let salts = constructor("future_salts");
        let item = TlObject::new(salt)
            .with_field("valid_since", TlValue::Int(10))
            .with_field("valid_until", TlValue::Int(20))
            .with_field("salt", TlValue::Long(30));
        let object = TlObject::new(salts)
            .with_field("req_msg_id", TlValue::Long(1))
            .with_field("now", TlValue::Int(2))
            .with_field("salts", TlValue::Vector(vec![TlValue::Object(item)]));
        let mut writer = Writer::new();
        writer.write_object(&object)?;
        let bytes = writer.as_slice();
        // ID(4) + req_msg_id(8) + now(4), then a bare count, not vector#....
        assert_eq!(&bytes[16..20], &1_i32.to_le_bytes());
        assert_ne!(&bytes[16..20], &TL_VECTOR_CONSTRUCTOR_ID.to_le_bytes());
        let mut reader = Reader::new(bytes);
        assert_eq!(reader.read_object(salts)?, object);
        reader.finish()
    }

    #[cfg(any(feature = "drive-only", feature = "chat-full"))]
    #[test]
    fn flags_and_flags2_round_trip() -> Result<(), TlError> {
        let community = constructor("community");
        let photo = constructor("chatPhotoEmpty");
        let object = TlObject::new(community)
            .with_field("collapsed_in_dialogs", TlValue::Bool(true))
            .with_field("id", TlValue::Long(42))
            .with_field("title", TlValue::String(TlString::from_text("community")))
            .with_field("photo", TlValue::Object(TlObject::new(photo)))
            .with_field("date", TlValue::Int(100));
        let mut writer = Writer::new();
        writer.write_object(&object)?;
        let mut reader = Reader::new(writer.as_slice());
        assert_eq!(reader.read_object(community)?, object);
        reader.finish()
    }

    #[cfg(any(feature = "drive-only", feature = "chat-full"))]
    #[test]
    fn unknown_flag_bits_are_rejected() -> Result<(), TlError> {
        let message = constructor("messageEmpty");
        let object = TlObject::new(message).with_field("id", TlValue::Int(7));
        let mut writer = Writer::new();
        writer.write_object(&object)?;
        let mut bytes = writer.into_inner();
        bytes[4..8].copy_from_slice(&(1_u32 << 31).to_le_bytes());
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.read_object(message), Err(TlError::UnknownFlagBits));
        Ok(())
    }

    #[cfg(feature = "chat-full")]
    #[test]
    fn generic_wrapper_round_trip() -> Result<(), TlError> {
        let invoke = constructor("invokeWithLayer");
        let query = constructor("help.getConfig");
        let object = TlObject::new(invoke)
            .with_field("layer", TlValue::Int(237))
            .with_field("query", TlValue::Object(TlObject::new(query)));
        let generics = TlGenerics::new().with_binding("X", TlType::named("Config"));
        let mut writer = Writer::new();
        writer.write_object_with_generics(&object, &generics)?;
        let mut reader = Reader::new(writer.as_slice());
        assert_eq!(reader.read_object_with_generics(invoke, &generics)?, object);
        reader.finish()
    }

    #[cfg(feature = "chat-full")]
    #[test]
    fn generated_vector_and_generic_wrapper_round_trip() -> Result<(), TlError> {
        let invoke = constructor("invokeAfterMsgs");
        let query = constructor("help.getConfig");
        let object = TlObject::new(invoke)
            .with_field(
                "msg_ids",
                TlValue::Vector(vec![TlValue::Long(1), TlValue::Long(2)]),
            )
            .with_field("query", TlValue::Object(TlObject::new(query)));
        let generics = TlGenerics::new().with_binding("X", TlType::Object);
        let mut writer = Writer::new();
        writer.write_object_with_generics(&object, &generics)?;
        let mut reader = Reader::new(writer.as_slice());
        assert_eq!(reader.read_object_with_generics(invoke, &generics)?, object);
        reader.finish()
    }

    #[test]
    fn recursive_generated_objects_have_a_depth_limit() -> Result<(), TlError> {
        let scope = constructor("tlsBlockScope");
        let inner = TlObject::new(scope).with_field("entries", TlValue::Vector(Vec::new()));
        let outer = TlObject::new(scope)
            .with_field("entries", TlValue::Vector(vec![TlValue::Object(inner)]));
        let mut writer = Writer::new();
        writer.write_object(&outer)?;
        let bytes = writer.into_inner();
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.read_object(scope)?, outer);
        reader.finish()?;

        let mut limited = Writer::with_limits(1024, 3);
        assert_eq!(limited.write_object(&outer), Err(TlError::DepthExceeded));
        let mut limited_reader = Reader::with_limits(&bytes, 1024, 3);
        assert_eq!(
            limited_reader.read_object(scope),
            Err(TlError::DepthExceeded)
        );
        Ok(())
    }

    #[test]
    fn built_in_constructor_values_have_distinct_wire_forms() -> Result<(), TlError> {
        let bool_true = constructor("boolTrue");
        let true_constructor = constructor("true");
        let mut writer = Writer::new();
        writer.write_constructor_value(bool_true, &TlValue::Bool(true))?;
        writer.write_constructor_value(true_constructor, &TlValue::True)?;
        writer.write_value(&TlType::True, &TlValue::True)?;
        let bytes = writer.into_inner();
        assert_eq!(&bytes[..4], &TL_BOOL_TRUE_CONSTRUCTOR_ID.to_le_bytes());
        assert_eq!(&bytes[4..8], &TL_TRUE_CONSTRUCTOR_ID.to_le_bytes());
        assert_eq!(bytes.len(), 8);

        let mut reader = Reader::new(&bytes);
        assert_eq!(
            reader.read_constructor_value(bool_true)?,
            TlValue::Bool(true)
        );
        assert_eq!(
            reader.read_constructor_value(true_constructor)?,
            TlValue::True
        );
        assert_eq!(reader.read_value(&TlType::True)?, TlValue::True);
        reader.finish()
    }

    #[cfg(any(feature = "drive-only", feature = "chat-full"))]
    #[test]
    fn shared_flag_bit_decodes_implicit_true_and_payload() -> Result<(), TlError> {
        let media = constructor("messageMediaPhoto");
        let document = constructor("documentEmpty");
        let video = TlObject::new(document).with_field("id", TlValue::Long(9));
        let object = TlObject::new(media).with_field("video", TlValue::Object(video));
        let mut writer = Writer::new();
        writer.write_object(&object)?;
        let bytes = writer.into_inner();
        let flags = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        assert_ne!(flags & (1_u32 << 4), 0);

        let mut reader = Reader::new(&bytes);
        let decoded = reader.read_object(media)?;
        assert_eq!(decoded.field("live_photo"), Some(&TlValue::Bool(true)));
        assert_eq!(decoded.field("video"), object.field("video"));
        assert_eq!(decoded.fields.len(), 2);
        reader.finish()
    }

    #[cfg(feature = "chat-full")]
    #[test]
    fn generic_bool_wrapper_accepts_function_request() -> Result<(), TlError> {
        let wrapper = constructor("invokeWithoutUpdates");
        let query = constructor("auth.resetAuthorizations");
        let object =
            TlObject::new(wrapper).with_field("query", TlValue::Object(TlObject::new(query)));
        let generics = TlGenerics::new().with_binding("X", TlType::named("Bool"));
        let mut writer = Writer::new();
        writer.write_object_with_generics(&object, &generics)?;
        let mut reader = Reader::new(writer.as_slice());
        assert_eq!(
            reader.read_object_with_generics(wrapper, &generics)?,
            object
        );
        reader.finish()
    }

    #[test]
    fn bare_vector_elements_keep_boxed_constructor_ids() -> Result<(), TlError> {
        let ip = TlObject::new(constructor("ipPort"))
            .with_field("ipv4", TlValue::Int(0x0100_007f))
            .with_field("port", TlValue::Int(443));
        let rule = TlObject::new(constructor("accessPointRule"))
            .with_field(
                "phone_prefix_rules",
                TlValue::String(TlString::from_text("")),
            )
            .with_field("dc_id", TlValue::Int(2))
            .with_field("ips", TlValue::Vector(vec![TlValue::Object(ip)]));
        let mut writer = Writer::new();
        writer.write_object(&rule)?;
        let expected = [
            0x5f, 0xb6, 0x79, 0x46, // accessPointRule
            0x00, 0x00, 0x00, 0x00, // empty phone_prefix_rules string
            0x02, 0x00, 0x00, 0x00, // dc_id
            0x01, 0x00, 0x00, 0x00, // bare vector count
            0x73, 0xad, 0x33, 0xd4, // boxed ipPort constructor
            0x7f, 0x00, 0x00, 0x01, // ipv4
            0xbb, 0x01, 0x00, 0x00, // port
        ];
        assert_eq!(writer.as_slice(), expected.as_slice());
        let mut reader = Reader::new(writer.as_slice());
        assert_eq!(reader.read_object(constructor("accessPointRule"))?, rule);
        reader.finish()
    }

    #[test]
    fn dynamic_object_values_and_vectors_use_boxed_constructors() -> Result<(), TlError> {
        let mut writer = Writer::new();
        writer.write_value(&TlType::Object, &TlValue::True)?;
        assert_eq!(writer.as_slice(), &TL_TRUE_CONSTRUCTOR_ID.to_le_bytes());

        let vector = TlValue::Vector(vec![TlValue::Bool(false), TlValue::True]);
        writer.write_value(&TlType::Object, &vector)?;
        let bytes = writer.into_inner();
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.read_value(&TlType::Object)?, TlValue::True);
        assert_eq!(reader.read_value(&TlType::Object)?, vector);
        reader.finish()
    }

    #[test]
    fn zero_sized_bare_elements_and_boxed_true_have_distinct_forms() -> Result<(), TlError> {
        let bare_type = TlType::bare_vector(TlType::True);
        let bare_value = TlValue::Vector(vec![TlValue::True, TlValue::True, TlValue::True]);
        let mut bare_writer = Writer::new();
        bare_writer.write_value(&bare_type, &bare_value)?;
        assert_eq!(bare_writer.as_slice(), &3_i32.to_le_bytes());
        let mut bare_reader = Reader::new(bare_writer.as_slice());
        assert_eq!(bare_reader.read_value(&bare_type)?, bare_value);
        bare_reader.finish()?;

        let boxed_type = TlType::vector(TlType::named("True"));
        let boxed_value = TlValue::Vector(vec![TlValue::True, TlValue::True]);
        let mut boxed_writer = Writer::new();
        boxed_writer.write_value(&boxed_type, &boxed_value)?;
        let mut expected = TL_VECTOR_CONSTRUCTOR_ID.to_le_bytes().to_vec();
        expected.extend_from_slice(&2_i32.to_le_bytes());
        expected.extend_from_slice(&TL_TRUE_CONSTRUCTOR_ID.to_le_bytes());
        expected.extend_from_slice(&TL_TRUE_CONSTRUCTOR_ID.to_le_bytes());
        assert_eq!(boxed_writer.as_slice(), expected.as_slice());
        let mut boxed_reader = Reader::new(boxed_writer.as_slice());
        assert_eq!(boxed_reader.read_value(&boxed_type)?, boxed_value);
        boxed_reader.finish()
    }

    #[test]
    fn named_values_reject_a_wrong_constructor_result() -> Result<(), TlError> {
        let ip = TlObject::new(constructor("ipPort"))
            .with_field("ipv4", TlValue::Int(0x0100_007f))
            .with_field("port", TlValue::Int(443));
        let mut writer = Writer::new();
        writer.write_object(&ip)?;
        let mut reader = Reader::new(writer.as_slice());
        assert_eq!(
            reader.read_value(&TlType::named("FutureSalt")),
            Err(TlError::InvalidResultType)
        );

        let mut writer = Writer::new();
        assert_eq!(
            writer.write_value(
                &TlType::named("FutureSalt"),
                &TlValue::Object(TlObject::new(constructor("ipPort"))),
            ),
            Err(TlError::InvalidResultType)
        );
        assert!(writer.as_slice().is_empty());
        Ok(())
    }

    #[cfg(any(feature = "drive-only", feature = "chat-full"))]
    #[test]
    fn lowercase_function_names_require_the_exact_constructor() -> Result<(), TlError> {
        let sign_in = constructor("auth.signIn");
        let object = TlObject::new(sign_in)
            .with_field(
                "phone_number",
                TlValue::String(TlString::from_text("+1000")),
            )
            .with_field(
                "phone_code_hash",
                TlValue::String(TlString::from_text("hash")),
            );
        let generics = TlGenerics::new().with_binding("X", TlType::named("auth.signIn"));
        let ty = TlType::generic("X");
        let mut writer = Writer::new();
        writer.write_value_with_generics(&ty, &TlValue::Object(object.clone()), &generics)?;
        let mut reader = Reader::new(writer.as_slice());
        assert_eq!(
            reader.read_value_with_generics(&ty, &generics)?,
            TlValue::Object(object)
        );
        reader.finish()?;

        let wrong = TlValue::Object(TlObject::new(constructor("auth.signUp")));
        let mut writer = Writer::new();
        assert_eq!(
            writer.write_value_with_generics(&ty, &wrong, &generics),
            Err(TlError::InvalidResultType)
        );
        assert!(writer.as_slice().is_empty());
        Ok(())
    }

    #[test]
    fn explicit_bare_types_are_unique_and_fail_closed() -> Result<(), TlError> {
        let salt = TlObject::new(constructor("future_salt"))
            .with_field("valid_since", TlValue::Int(10))
            .with_field("valid_until", TlValue::Int(20))
            .with_field("salt", TlValue::Long(30));
        let bare = TlType::named("%FutureSalt");
        let mut writer = Writer::new();
        writer.write_value(&bare, &TlValue::Object(salt.clone()))?;
        let mut body = Writer::new();
        body.write_object_body(&salt)?;
        assert_eq!(writer.as_slice(), body.as_slice());
        let mut reader = Reader::new(writer.as_slice());
        assert_eq!(reader.read_value(&bare)?, TlValue::Object(salt));
        reader.finish()?;

        let ambiguous = TlType::named("%IpPort");
        let mut writer = Writer::new();
        assert_eq!(
            writer.write_value(
                &ambiguous,
                &TlValue::Object(TlObject::new(constructor("ipPort"))),
            ),
            Err(TlError::UnsupportedType)
        );
        assert!(writer.as_slice().is_empty());

        let id = constructor("ipPort").id.to_le_bytes();
        let mut reader = Reader::new(&id);
        assert_eq!(reader.read_value(&ambiguous), Err(TlError::UnsupportedType));
        assert_eq!(reader.remaining(), id.len());
        Ok(())
    }

    #[test]
    fn secret_values_are_redacted_from_debug() {
        let bytes = format!("{:?}", TlValue::Bytes(b"secret"));
        let string = format!("{:?}", TlValue::String(TlString::from_text("secret")));
        let fixed = format!("{:?}", TlValue::Int256([9_u8; 32]));
        assert!(!bytes.contains("secret"));
        assert!(!string.contains("secret"));
        assert!(!fixed.contains("9, 9"));
    }

    #[test]
    fn malformed_nested_objects_roll_back_the_outer_write() -> Result<(), TlError> {
        let salts = constructor("future_salts");
        let salt = constructor("future_salt");
        let object = TlObject::new(salts)
            .with_field("req_msg_id", TlValue::Long(1))
            .with_field("now", TlValue::Int(2))
            .with_field(
                "salts",
                TlValue::Vector(vec![TlValue::Object(TlObject::new(salt))]),
            );
        let mut writer = Writer::new();
        assert_eq!(writer.write_object(&object), Err(TlError::MissingField));
        assert!(writer.as_slice().is_empty());
        Ok(())
    }

    #[test]
    fn malformed_objects_fail_before_writing_an_id() -> Result<(), TlError> {
        let ack = constructor("msgs_ack");
        let object = TlObject::new(ack);
        let mut writer = Writer::new();
        assert_eq!(writer.write_object(&object), Err(TlError::MissingField));
        assert!(writer.as_slice().is_empty());
        Ok(())
    }
}
