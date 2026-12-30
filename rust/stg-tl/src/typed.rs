//! Descriptor-driven TL object codec.
//!
//! The wire format is driven by generated metadata. No schema text is parsed at
//! runtime, and all allocations are bounded by the reader/writer limits.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::generated::{
    GeneratedCategory, GeneratedConstructor, GeneratedParameterKind, GeneratedType,
    GeneratedTypeKind, GeneratedWireKind, generated_constructor_by_id, generated_type,
};
use super::{
    Reader, TlError, TlType, TlValue, Writer, MAX_VECTOR_ELEMENTS, TL_BOOL_FALSE_CONSTRUCTOR_ID,
    TL_BOOL_TRUE_CONSTRUCTOR_ID, TL_VECTOR_CONSTRUCTOR_ID,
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

fn primitive_result_matches(kind: GeneratedTypeKind, name: &str) -> bool {
    match kind {
        GeneratedTypeKind::Int => matches!(name, "Int" | "int"),
        GeneratedTypeKind::Long => matches!(name, "Long" | "long"),
        GeneratedTypeKind::Double => matches!(name, "Double" | "double"),
        GeneratedTypeKind::Int128 => matches!(name, "Int128" | "int128"),
        GeneratedTypeKind::Int256 => matches!(name, "Int256" | "int256"),
        GeneratedTypeKind::Bool => matches!(name, "Bool" | "bool"),
        GeneratedTypeKind::String => matches!(name, "String" | "string"),
        GeneratedTypeKind::Bytes => matches!(name, "Bytes" | "bytes"),
        GeneratedTypeKind::True => name == "true",
        _ => false,
    }
}

fn bound_result_matches(
    ty: &TlType,
    name: &str,
    generics: &TlGenerics,
    depth: usize,
) -> bool {
    if depth > 64 {
        return false;
    }
    match ty {
        TlType::Named(candidate) => {
            candidate.as_str() == "Object" || candidate.as_str() == name
        }
        TlType::Int => primitive_result_matches(GeneratedTypeKind::Int, name),
        TlType::Long => primitive_result_matches(GeneratedTypeKind::Long, name),
        TlType::Double => primitive_result_matches(GeneratedTypeKind::Double, name),
        TlType::Int128 => primitive_result_matches(GeneratedTypeKind::Int128, name),
        TlType::Int256 => primitive_result_matches(GeneratedTypeKind::Int256, name),
        TlType::Bool => primitive_result_matches(GeneratedTypeKind::Bool, name),
        TlType::True => name == "true",
        TlType::String => primitive_result_matches(GeneratedTypeKind::String, name),
        TlType::Bytes => primitive_result_matches(GeneratedTypeKind::Bytes, name),
        TlType::Vector(_) => name == "Vector",
        TlType::BareVector(_) => name == "vector",
        TlType::Generic(generic) => generics.get(generic).is_some_and(|bound| {
            bound_result_matches(bound, name, generics, depth + 1)
        }),
        // Object is the dynamic TL Type binding, not a concrete result name.
        TlType::Object => true,
        TlType::Repeat(_, _) => false,
    }
}

fn result_matches(
    constructor: &GeneratedConstructor,
    name: &str,
    generics: &TlGenerics,
) -> bool {
    if name == "Object" {
        return true;
    }
    let Ok(result) = type_at(constructor.result_type) else {
        return false;
    };
    match result.kind {
        GeneratedTypeKind::Named => result.name == name,
        GeneratedTypeKind::Generic => generics.get(result.name).is_some_and(|bound| {
            bound_result_matches(bound, name, generics, 0)
        }),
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

fn generated_true(
    index: u32,
    generics: &TlGenerics,
    depth: usize,
) -> Result<bool, TlError> {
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
        if parameter.kind == GeneratedParameterKind::Flags && !parameter.name.is_empty() {
            if allowed.insert(parameter.name, 0).is_some() {
                return Err(TlError::FlagMismatch);
            }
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
    let mut masks: BTreeMap<&'static str, u32> = allowed
        .keys()
        .map(|name| (*name, 0_u32))
        .collect();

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
                Some(TlValue::Bool(true) | TlValue::True) => true,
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
        let value = field_value(object, parameter.name);
        if generated_true(parameter.type_index, generics, 0)? {
            if bit_is_set && matches!(value, Some(TlValue::Bool(false))) {
                return Err(TlError::IncompleteFlagGroup);
            }
        } else if bit_is_set && value.is_none() {
            return Err(TlError::IncompleteFlagGroup);
        }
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
        if constructor.wire != GeneratedWireKind::Constructor || constructor.name == "vector" {
            return Err(TlError::UnsupportedType);
        }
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
            "vector" => self
                .read_vector_constructor_body(generics)
                .map(TlValue::Vector),
            _ if constructor.wire == GeneratedWireKind::Constructor => self
                .read_constructor_body_inner(constructor, generics)
                .map(TlValue::Object),
            _ => Err(TlError::UnsupportedType),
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
                if let TlType::Named(named) = bound {
                    self.read_named_inner_mode(named, generics, true)
                } else {
                    self.read_value_inner(bound, generics)
                }
            }
            TlType::Repeat(count, element) => {
                self.read_dynamic_repeat(*count, element, generics)
            }
            TlType::Object => self.read_any_inner(generics),
        }
    }

    fn read_bool(&mut self) -> Result<TlValue<'a>, TlError> {
        match self.read_u32()? {
            TL_BOOL_TRUE_CONSTRUCTOR_ID => Ok(TlValue::Bool(true)),
            TL_BOOL_FALSE_CONSTRUCTOR_ID => Ok(TlValue::Bool(false)),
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
        let constructor =
            generated_constructor_by_id(id).ok_or(TlError::InvalidConstructor)?;
        if (!allow_functions && constructor.category != GeneratedCategory::Type)
            || !result_matches(constructor, name, generics)
        {
            return Err(TlError::InvalidResultType);
        }
        self.read_constructor_body_value(constructor, generics)
    }

    fn read_named_inner_mode(
        &mut self,
        name: &str,
        generics: &TlGenerics,
        allow_functions: bool,
    ) -> Result<TlValue<'a>, TlError> {
        match name {
            "Int" => self.read_i32().map(TlValue::Int),
            "Long" => self.read_i64().map(TlValue::Long),
            "Double" => self.read_f64().map(TlValue::Double),
            "Int128" => self.read_int128().map(TlValue::Int128),
            "Int256" => self.read_int256().map(TlValue::Int256),
            "Bool" => {
                let id = self.read_u32()?;
                match id {
                    TL_BOOL_TRUE_CONSTRUCTOR_ID => Ok(TlValue::Bool(true)),
                    TL_BOOL_FALSE_CONSTRUCTOR_ID => Ok(TlValue::Bool(false)),
                    _ => self.read_named_constructor(name, generics, allow_functions, id),
                }
            }
            "String" => self.read_string().map(TlValue::String),
            "Bytes" => self.read_bytes().map(TlValue::Bytes),
            "true" => self.read_true(),
            "True" => {
                let id = self.read_u32()?;
                if id == TL_TRUE_CONSTRUCTOR_ID {
                    Ok(TlValue::True)
                } else {
                    self.read_named_constructor(name, generics, allow_functions, id)
                }
            }
            "Object" => self.read_any_inner(generics),
            _ => {
                let id = self.read_u32()?;
                self.read_named_constructor(name, generics, allow_functions, id)
            }
        }
    }

    fn read_any_inner(&mut self, generics: &TlGenerics) -> Result<TlValue<'a>, TlError> {
        let id = self.read_u32()?;
        let constructor =
            generated_constructor_by_id(id).ok_or(TlError::InvalidConstructor)?;
        self.read_constructor_body_value(constructor, generics)
    }

    fn read_vector_constructor_body(
        &mut self,
        generics: &TlGenerics,
    ) -> Result<Vec<TlValue<'a>>, TlError> {
        let element = generics.get("t").ok_or(TlError::MissingGeneric)?;
        let count = self.read_vector_length()?;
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
                if let TlType::Named(named) = bound {
                    self.read_named_inner_mode(named, generics, true)
                } else {
                    self.read_value_inner(bound, generics)
                }
            }
            GeneratedTypeKind::Vector => {
                self.read_generated_vector(ty.element, generics, true)
                    .map(TlValue::Vector)
            }
            GeneratedTypeKind::BareVector | GeneratedTypeKind::VectorBody => self
                .read_generated_vector(ty.element, generics, false)
                .map(TlValue::Vector),
            GeneratedTypeKind::Repeat => {
                self.read_generated_repeat(index, generics)
            }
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
        if object.constructor.wire != GeneratedWireKind::Constructor
            || object.constructor.name == "vector"
        {
            return Err(TlError::UnsupportedType);
        }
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
        match constructor.wire {
            GeneratedWireKind::Primitive | GeneratedWireKind::FixedPrimitive => {
                self.write_primitive_constructor(constructor, value)
            }
            GeneratedWireKind::Constructor => {
                if constructor.name == "boolTrue" && matches!(value, TlValue::Bool(true)) {
                    return self.write_u32(constructor.id);
                }
                if constructor.name == "boolFalse" && matches!(value, TlValue::Bool(false)) {
                    return self.write_u32(constructor.id);
                }
                if constructor.name == "true" && matches!(value, TlValue::True) {
                    return self.write_u32(constructor.id);
                }
                if constructor.name == "vector" {
                    let TlValue::Vector(values) = value else {
                        return Err(TlError::TypeMismatch);
                    };
                    if generics.get("t").is_none() {
                        return Err(TlError::MissingGeneric);
                    }
                    self.write_u32(constructor.id)?;
                    self.write_vector_constructor_body(values, generics)
                } else {
                    let TlValue::Object(object) = value else {
                        return Err(TlError::TypeMismatch);
                    };
                    if object.constructor.id != constructor.id {
                        return Err(TlError::TypeMismatch);
                    }
                    computed_flag_masks(object, generics)?;
                    self.write_u32(constructor.id)?;
                    self.write_constructor_body_inner(object, generics)
                }
            }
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
                if let TlType::Named(named) = bound {
                    self.write_named_inner_mode(named, value, generics, true)
                } else {
                    self.write_value_inner(bound, value, generics)
                }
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

    fn write_boxed_true(&mut self) -> Result<(), TlError> {
        self.write_u32(TL_TRUE_CONSTRUCTOR_ID)
    }

    fn write_dynamic_vector(
        &mut self,
        element: &TlType,
        values: &[TlValue<'_>],
        generics: &TlGenerics,
        boxed: bool,
    ) -> Result<(), TlError> {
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
        for value in values {
            self.write_value_with_generics(element, value, generics)?;
        }
        Ok(())
    }

    fn write_any_value(
        &mut self,
        value: &TlValue<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        self.enter()?;
        let result = self.write_any_value_inner(value, generics);
        self.leave();
        result
    }

    fn write_any_value_inner(
        &mut self,
        value: &TlValue<'_>,
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        match value {
            TlValue::Int(value) => self.write_i32(*value),
            TlValue::Long(value) => self.write_i64(*value),
            TlValue::Double(value) => self.write_f64(*value),
            TlValue::Int128(value) => self.write_int128(value),
            TlValue::Int256(value) => self.write_int256(value),
            TlValue::Bool(value) => self.write_bool(*value),
            TlValue::True => self.write_boxed_true(),
            TlValue::String(value) => self.write_bytes(value.as_bytes()),
            TlValue::Bytes(value) => self.write_bytes(value),
            TlValue::Object(object) => self.write_object_full_inner(object, generics),
            TlValue::Vector(values) => {
                self.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
                self.write_vector_length(values.len())?;
                for value in values {
                    self.write_any_value(value, generics)?;
                }
                Ok(())
            }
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
        match (name, value) {
            ("Int", TlValue::Int(value)) => self.write_i32(*value),
            ("Long", TlValue::Long(value)) => self.write_i64(*value),
            ("Double", TlValue::Double(value)) => self.write_f64(*value),
            ("Int128", TlValue::Int128(value)) => self.write_int128(value),
            ("Int256", TlValue::Int256(value)) => self.write_int256(value),
            ("Bool", TlValue::Bool(value)) => self.write_bool(*value),
            ("String", TlValue::String(value)) => self.write_bytes(value.as_bytes()),
            ("Bytes", TlValue::Bytes(value)) => self.write_bytes(value),
            ("true", TlValue::True) => self.write_true(),
            ("True", TlValue::True) => self.write_boxed_true(),
            ("Object", _) => self.write_any_value_inner(value, generics),
            _ => {
                let TlValue::Object(object) = value else {
                    return Err(TlError::TypeMismatch);
                };
                if (!allow_functions
                    && object.constructor.category != GeneratedCategory::Type)
                    || !result_matches(object.constructor, name, generics)
                {
                    return Err(TlError::InvalidResultType);
                }
                self.write_object_full_inner(object, generics)
            }
        }
    }

    fn write_vector_constructor_body(
        &mut self,
        values: &[TlValue<'_>],
        generics: &TlGenerics,
    ) -> Result<(), TlError> {
        let element = generics.get("t").ok_or(TlError::MissingGeneric)?;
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
        self.enter()?;
        let result = self.write_generated_type_inner(index, value, generics);
        self.leave();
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
                if let TlType::Named(named) = bound {
                    self.write_named_inner_mode(named, value, generics, true)
                } else {
                    self.write_value_inner(bound, value, generics)
                }
            }
            (GeneratedTypeKind::Vector, TlValue::Vector(values)) => {
                self.write_generated_vector(ty.element, values, generics, true)
            }
            (GeneratedTypeKind::BareVector | GeneratedTypeKind::VectorBody, TlValue::Vector(values)) => {
                self.write_generated_vector(ty.element, values, generics, false)
            }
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
        if ty.repeat == 0
            || ty.repeat > MAX_VECTOR_ELEMENTS
            || values.len() != ty.repeat
        {
            return Err(TlError::InvalidRepeatLength);
        }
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
                            None | Some(TlValue::Bool(true) | TlValue::True) => {
                                // No payload is written for a conditional `true`.
                            }
                            Some(TlValue::Bool(false)) => {
                                return Err(TlError::IncompleteFlagGroup);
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
    use alloc::{format, vec};
    use crate::{TlString, generated_constructor_by_name};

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
            .with_field(
                "title",
                TlValue::String(TlString::from_text("community")),
            )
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
        assert_eq!(
            reader.read_object_with_generics(invoke, &generics)?,
            object
        );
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
        assert_eq!(
            reader.read_object_with_generics(invoke, &generics)?,
            object
        );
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
        let object = TlObject::new(wrapper)
            .with_field("query", TlValue::Object(TlObject::new(query)));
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
