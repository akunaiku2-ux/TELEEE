#![forbid(unsafe_code)]

//! Constructor-aware decoding for nested application `Object` values.
//!
//! The manual MTProto service codecs delimit nested bodies but deliberately do
//! not interpret their application payloads. This module provides the caller
//! gate for that payload: a complete, bounded decode through the generated TL
//! registry. It does not dispatch to an application handler or mutate session
//! state.

use stg_tl::{Reader, TlType, TlValue};

use crate::mtproto::MAX_MESSAGE_BODY_BYTES;
use crate::service::ServiceError;

/// Maximum recursive TL value depth accepted by the caller gate.
///
/// `Reader::with_limits` also caps this at 64; keeping the protocol limit here
/// makes the boundary explicit to callers and tests.
pub const MAX_NESTED_OBJECT_DEPTH: usize = 64;

/// Decodes exactly one complete incoming application `Object`.
///
/// Constructor IDs and schema fields are checked recursively by `stg-tl`,
/// including nested objects and vectors. The returned value borrows `input`.
/// Trailing bytes, truncated fields, unknown constructors, excessive depth, and
/// input beyond the MTProto message-body limit are rejected.
///
/// Dynamic `Object` decoding accepts incoming type constructors, not RPC
/// function constructors. A caller with an explicit function/generic contract
/// must use `Reader::read_value_with_generics` instead of weakening this gate.
/// This function is decoding/validation only: it does not authenticate a
/// record, dispatch an application operation, or change `SessionOwner` state.
pub fn decode_application_object(input: &[u8]) -> Result<TlValue<'_>, ServiceError> {
    if input.len() > MAX_MESSAGE_BODY_BYTES {
        return Err(ServiceError::BodyTooLarge);
    }
    let mut reader = Reader::with_limits(input, MAX_MESSAGE_BODY_BYTES, MAX_NESTED_OBJECT_DEPTH);
    let value = reader.read_value(&TlType::Object)?;
    reader.finish()?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use alloc::vec::Vec;
    use stg_tl::{TL_VECTOR_CONSTRUCTOR_ID, TlError, Writer, generated_constructor_by_name};

    fn constructor_id(name: &str) -> u32 {
        generated_constructor_by_name(name)
            .expect("pinned constructor must be generated")
            .id
    }

    /// Encodes `tlsBlockScope` with a boxed vector of already encoded children.
    /// Building each level with a fresh writer keeps this test fixture
    /// independent of the decoder's recursive depth budget.
    fn scope(child: &[u8], count: usize) -> Result<Vec<u8>, TlError> {
        let mut writer = Writer::new();
        writer.write_u32(constructor_id("tlsBlockScope"))?;
        writer.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        writer.write_vector_length(count)?;
        writer.write_raw(child)?;
        Ok(writer.into_inner())
    }

    #[test]
    fn nested_objects_are_decoded_and_fully_consumed() -> Result<(), ServiceError> {
        let inner = scope(&[], 0)?;
        let outer = scope(&inner, 1)?;
        let decoded = decode_application_object(&outer)?;
        let TlValue::Object(object) = decoded else {
            panic!("tlsBlockScope must decode as an object");
        };
        assert_eq!(object.constructor.id, constructor_id("tlsBlockScope"));
        assert!(matches!(
            object.field("entries"),
            Some(TlValue::Vector(entries)) if matches!(entries.as_slice(), [TlValue::Object(_)])
        ));

        let mut trailing = outer;
        trailing.extend_from_slice(&[0; 4]);
        assert!(matches!(
            decode_application_object(&trailing),
            Err(ServiceError::Tl(TlError::TrailingBytes))
        ));
        Ok(())
    }

    #[test]
    fn unknown_nested_constructors_and_truncation_fail_closed() -> Result<(), ServiceError> {
        let unknown_nested = scope(&[0x11; 4], 1)?;
        assert!(matches!(
            decode_application_object(&unknown_nested),
            Err(ServiceError::Tl(TlError::InvalidConstructor))
        ));

        let inner = scope(&[], 0)?;
        let mut truncated = scope(&inner, 1)?;
        truncated.pop();
        assert!(decode_application_object(&truncated).is_err());
        assert!(decode_application_object(&[]).is_err());
        Ok(())
    }

    #[test]
    fn recursive_objects_obey_the_depth_budget() -> Result<(), ServiceError> {
        let mut bytes = scope(&[], 0)?;
        for _ in 0..(MAX_NESTED_OBJECT_DEPTH + 8) {
            bytes = scope(&bytes, 1)?;
        }
        assert!(matches!(
            decode_application_object(&bytes),
            Err(ServiceError::Tl(TlError::DepthExceeded))
        ));
        Ok(())
    }

    #[test]
    fn oversized_input_is_rejected_before_decoding() {
        let input = vec![0; MAX_MESSAGE_BODY_BYTES + 1];
        assert_eq!(
            decode_application_object(&input).err(),
            Some(ServiceError::BodyTooLarge)
        );
    }
}
