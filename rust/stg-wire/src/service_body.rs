#![forbid(unsafe_code)]

//! Fail-closed validation for decrypted service-message bodies.
//!
//! This module validates the service constructor and its wire fields before a
//! session owner observes time, replay, or ACK state. It deliberately does not
//! dispatch an application `Object`: nested objects in `rpc_result`, `msg_copy`,
//! containers, and gzip payloads remain a separate constructor-aware dispatch
//! gate. The existing bounded MTProto codecs own container/gzip limits. The
//! separate `crate::nested` caller gate decodes a complete application Object;
//! it does not change this wrapper-validation boundary.

use stg_tl::{Reader, TL_VECTOR_CONSTRUCTOR_ID, TlError};

use crate::mtproto::{
    GZIP_PACKED_CONSTRUCTOR_ID, MAX_MESSAGE_BODY_BYTES, MSG_CONTAINER_CONSTRUCTOR_ID,
    MSG_COPY_CONSTRUCTOR_ID, MSGS_ACK_CONSTRUCTOR_ID, RPC_RESULT_CONSTRUCTOR_ID,
    decode_gzip_packed, decode_message_container, decode_message_copy, decode_rpc_result,
    validate_container_message_ids, validate_container_seq_no, validate_gzip_message_container,
};
use crate::service::{
    BAD_MSG_NOTIFICATION_CONSTRUCTOR_ID, BAD_SERVER_SALT_CONSTRUCTOR_ID,
    DESTROY_SESSION_CONSTRUCTOR_ID, DESTROY_SESSION_NONE_CONSTRUCTOR_ID,
    DESTROY_SESSION_OK_CONSTRUCTOR_ID, FUTURE_SALTS_CONSTRUCTOR_ID,
    GET_FUTURE_SALTS_CONSTRUCTOR_ID, HTTP_WAIT_CONSTRUCTOR_ID, MAX_SERVICE_IDS,
    MSG_DETAILED_INFO_CONSTRUCTOR_ID, MSG_NEW_DETAILED_INFO_CONSTRUCTOR_ID,
    MSG_RESEND_REQ_CONSTRUCTOR_ID, MSGS_ALL_INFO_CONSTRUCTOR_ID, MSGS_STATE_INFO_CONSTRUCTOR_ID,
    MSGS_STATE_REQ_CONSTRUCTOR_ID, NEW_SESSION_CREATED_CONSTRUCTOR_ID, PING_CONSTRUCTOR_ID,
    PING_DELAY_DISCONNECT_CONSTRUCTOR_ID, PONG_CONSTRUCTOR_ID, RPC_ANSWER_DROPPED_CONSTRUCTOR_ID,
    RPC_ANSWER_DROPPED_RUNNING_CONSTRUCTOR_ID, RPC_ANSWER_UNKNOWN_CONSTRUCTOR_ID,
    RPC_DROP_ANSWER_CONSTRUCTOR_ID, ServiceError, decode_bad_msg_notification,
    decode_bad_server_salt, decode_msg_resend_req, decode_msgs_ack, decode_msgs_state_req,
    plan_bad_message, plan_bad_server_salt,
};

fn check_header(body: &[u8], expected: u32) -> Result<(), ServiceError> {
    if body.len() < 4 || body.len() % 4 != 0 {
        return Err(ServiceError::InvalidBody);
    }
    if body.len() > MAX_MESSAGE_BODY_BYTES {
        return Err(ServiceError::BodyTooLarge);
    }
    let actual = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
    if actual != expected {
        return Err(ServiceError::InvalidConstructor { expected, actual });
    }
    Ok(())
}

fn reader_for<'a>(body: &'a [u8], expected: u32) -> Result<Reader<'a>, ServiceError> {
    check_header(body, expected)?;
    let mut reader = Reader::with_limits(body, MAX_MESSAGE_BODY_BYTES, 64);
    reader.read_u32()?;
    Ok(reader)
}

fn finish(reader: Reader<'_>) -> Result<(), ServiceError> {
    reader.finish().map_err(ServiceError::from)
}

fn positive_i64(reader: &mut Reader<'_>) -> Result<i64, ServiceError> {
    let value = reader.read_i64()?;
    if value <= 0 {
        return Err(ServiceError::InvalidMessageId);
    }
    Ok(value)
}

fn positive_i32(reader: &mut Reader<'_>) -> Result<i32, ServiceError> {
    let value = reader.read_i32()?;
    if value <= 0 {
        return Err(ServiceError::InvalidBody);
    }
    Ok(value)
}

fn nonnegative_i32(reader: &mut Reader<'_>) -> Result<i32, ServiceError> {
    let value = reader.read_i32()?;
    if value < 0 {
        return Err(ServiceError::InvalidBody);
    }
    Ok(value)
}

/// Reads a boxed `Vector<long>` without allocating its attacker-controlled
/// contents. The caller remains responsible for any following fields.
fn read_id_vector(reader: &mut Reader<'_>) -> Result<(), ServiceError> {
    let actual = reader.read_u32()?;
    if actual != TL_VECTOR_CONSTRUCTOR_ID {
        return Err(ServiceError::InvalidConstructor {
            expected: TL_VECTOR_CONSTRUCTOR_ID,
            actual,
        });
    }
    let count = reader.read_vector_length()?;
    if count > MAX_SERVICE_IDS {
        return Err(ServiceError::TooManyIds);
    }
    if count > reader.remaining() / 8 {
        return Err(TlError::UnexpectedEof.into());
    }
    for _ in 0..count {
        positive_i64(reader)?;
    }
    Ok(())
}

/// `future_salts` uses a bare vector of fixed-size `future_salt` bodies:
/// `valid_since`, `valid_until`, and `salt` occupy 16 bytes per element.
fn read_future_salt_vector(reader: &mut Reader<'_>) -> Result<(), ServiceError> {
    let count = reader.read_vector_length()?;
    if count > MAX_SERVICE_IDS {
        return Err(ServiceError::TooManyIds);
    }
    if count > reader.remaining() / 16 {
        return Err(TlError::UnexpectedEof.into());
    }
    for _ in 0..count {
        reader.read_i32()?;
        reader.read_i32()?;
        reader.read_i64()?;
    }
    Ok(())
}

/// Validates one complete service body and its constructor identity.
///
/// `outer_msg_id`, `outer_seqno`, and `session_id` are the authenticated record
/// metadata supplied by the caller. This function does not authenticate the
/// record itself; `SessionOwner` must still run the verified record metadata
/// checks before calling it. No session state is changed here.
pub fn validate_service_body(
    body: &[u8],
    constructor_id: u32,
    outer_msg_id: i64,
    outer_seqno: i32,
    session_id: i64,
) -> Result<(), ServiceError> {
    check_header(body, constructor_id)?;
    match constructor_id {
        RPC_RESULT_CONSTRUCTOR_ID => {
            // The result Object is intentionally opaque at this layer. Its
            // constructor-aware validation belongs to RPC dispatch. The
            // wrapper's request ID is still a message ID and must be positive.
            let result = decode_rpc_result(body)?;
            if result.req_msg_id <= 0 {
                return Err(ServiceError::InvalidMessageId);
            }
        }
        MSG_CONTAINER_CONSTRUCTOR_ID => {
            let container = decode_message_container(body)?;
            validate_container_message_ids(outer_msg_id, &container)?;
            validate_container_seq_no(outer_seqno, &container)?;
        }
        MSG_COPY_CONSTRUCTOR_ID => {
            // The boxed original message is structurally checked by the manual
            // MTProto codec; its nested Object remains caller-dispatched.
            let _ = decode_message_copy(body)?;
        }
        GZIP_PACKED_CONSTRUCTOR_ID => {
            let packed = decode_gzip_packed(body)?;
            validate_gzip_message_container(&packed, outer_msg_id, outer_seqno)?;
        }
        MSGS_ACK_CONSTRUCTOR_ID => {
            let _ = decode_msgs_ack(body)?;
        }
        MSGS_STATE_REQ_CONSTRUCTOR_ID => {
            let _ = decode_msgs_state_req(body)?;
        }
        MSG_RESEND_REQ_CONSTRUCTOR_ID => {
            let _ = decode_msg_resend_req(body)?;
        }
        BAD_MSG_NOTIFICATION_CONSTRUCTOR_ID => {
            let notification = decode_bad_msg_notification(body)?;
            let _ = plan_bad_message(&notification)?;
        }
        BAD_SERVER_SALT_CONSTRUCTOR_ID => {
            let notification = decode_bad_server_salt(body)?;
            // A false recent-send lookup only validates the notification code;
            // it must not authorize a salt update or resend.
            let _ = plan_bad_server_salt(&notification, false)?;
        }
        RPC_ANSWER_UNKNOWN_CONSTRUCTOR_ID | RPC_ANSWER_DROPPED_RUNNING_CONSTRUCTOR_ID => {
            finish(reader_for(body, constructor_id)?)?;
        }
        RPC_ANSWER_DROPPED_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            positive_i64(&mut reader)?;
            nonnegative_i32(&mut reader)?;
            nonnegative_i32(&mut reader)?;
            finish(reader)?;
        }
        NEW_SESSION_CREATED_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            positive_i64(&mut reader)?;
            reader.read_i64()?;
            reader.read_i64()?;
            finish(reader)?;
        }
        PING_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            reader.read_i64()?;
            finish(reader)?;
        }
        PING_DELAY_DISCONNECT_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            reader.read_i64()?;
            nonnegative_i32(&mut reader)?;
            finish(reader)?;
        }
        PONG_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            positive_i64(&mut reader)?;
            reader.read_i64()?;
            finish(reader)?;
        }
        HTTP_WAIT_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            nonnegative_i32(&mut reader)?;
            nonnegative_i32(&mut reader)?;
            nonnegative_i32(&mut reader)?;
            finish(reader)?;
        }
        MSGS_STATE_INFO_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            positive_i64(&mut reader)?;
            reader.read_string()?;
            finish(reader)?;
        }
        MSGS_ALL_INFO_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            read_id_vector(&mut reader)?;
            reader.read_string()?;
            finish(reader)?;
        }
        MSG_DETAILED_INFO_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            positive_i64(&mut reader)?;
            positive_i64(&mut reader)?;
            nonnegative_i32(&mut reader)?;
            reader.read_i32()?;
            finish(reader)?;
        }
        MSG_NEW_DETAILED_INFO_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            positive_i64(&mut reader)?;
            nonnegative_i32(&mut reader)?;
            reader.read_i32()?;
            finish(reader)?;
        }
        FUTURE_SALTS_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            positive_i64(&mut reader)?;
            reader.read_i32()?;
            read_future_salt_vector(&mut reader)?;
            finish(reader)?;
        }
        RPC_DROP_ANSWER_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            positive_i64(&mut reader)?;
            finish(reader)?;
        }
        GET_FUTURE_SALTS_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            positive_i32(&mut reader)?;
            finish(reader)?;
        }
        DESTROY_SESSION_CONSTRUCTOR_ID
        | DESTROY_SESSION_OK_CONSTRUCTOR_ID
        | DESTROY_SESSION_NONE_CONSTRUCTOR_ID => {
            let mut reader = reader_for(body, constructor_id)?;
            let body_session = positive_i64(&mut reader)?;
            if body_session != session_id {
                return Err(ServiceError::InvalidSession);
            }
            finish(reader)?;
        }
        _ => return Err(ServiceError::UnsupportedConstructor(constructor_id)),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use alloc::vec::Vec;
    use stg_tl::Writer;

    use crate::mtproto::{
        GzipPacked, Message, MessageContainer, RpcResult, encode_gzip_packed,
        encode_message_container, encode_rpc_result,
    };
    use crate::service::{BadMsgNotification, encode_bad_msg_notification, encode_msgs_ack};

    #[test]
    fn fixed_bodies_require_exact_constructor_and_complete_fields() -> Result<(), ServiceError> {
        let notification = BadMsgNotification::new(10, 2, 16)?;
        let body = encode_bad_msg_notification(&notification)?;
        validate_service_body(&body, BAD_MSG_NOTIFICATION_CONSTRUCTOR_ID, 100, 2, 42)?;

        let mut trailing = body.clone();
        trailing.extend_from_slice(&[0; 4]);
        assert!(matches!(
            validate_service_body(&trailing, BAD_MSG_NOTIFICATION_CONSTRUCTOR_ID, 100, 2, 42,),
            Err(ServiceError::Tl(TlError::TrailingBytes))
        ));

        let mut truncated = body.clone();
        truncated.truncate(body.len() - 4);
        assert!(
            validate_service_body(&truncated, BAD_MSG_NOTIFICATION_CONSTRUCTOR_ID, 100, 2, 42,)
                .is_err()
        );
        assert!(matches!(
            validate_service_body(&body, PING_CONSTRUCTOR_ID, 100, 2, 42),
            Err(ServiceError::InvalidConstructor { .. })
        ));
        Ok(())
    }

    #[test]
    fn vectors_and_future_salts_are_bounded_and_fully_consumed() -> Result<(), ServiceError> {
        let ack = encode_msgs_ack(&[10, 20])?;
        validate_service_body(&ack, MSGS_ACK_CONSTRUCTOR_ID, 100, 2, 42)?;
        let mut trailing = ack.clone();
        trailing.extend_from_slice(&[0; 8]);
        assert!(validate_service_body(&trailing, MSGS_ACK_CONSTRUCTOR_ID, 100, 2, 42).is_err());

        let mut all_info = Writer::new();
        all_info.write_u32(MSGS_ALL_INFO_CONSTRUCTOR_ID)?;
        all_info.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        all_info.write_vector_length(1)?;
        all_info.write_i64(10)?;
        all_info.write_string("ok")?;
        let all_info = all_info.into_inner();
        validate_service_body(&all_info, MSGS_ALL_INFO_CONSTRUCTOR_ID, 100, 2, 42)?;

        let mut future_salts = Writer::new();
        future_salts.write_u32(FUTURE_SALTS_CONSTRUCTOR_ID)?;
        future_salts.write_i64(10)?;
        future_salts.write_i32(100)?;
        // This is a bare vector<future_salt>, not a boxed vector constructor.
        future_salts.write_vector_length(1)?;
        future_salts.write_i32(90)?;
        future_salts.write_i32(110)?;
        future_salts.write_i64(7)?;
        let future_salts = future_salts.into_inner();
        validate_service_body(&future_salts, FUTURE_SALTS_CONSTRUCTOR_ID, 100, 2, 42)?;
        Ok(())
    }

    #[test]
    fn rpc_result_checks_its_wrapper_id_but_not_the_nested_object() -> Result<(), ServiceError> {
        let result = RpcResult::new(10, &[0x11; 4]);
        let body = encode_rpc_result(&result)?;
        validate_service_body(&body, RPC_RESULT_CONSTRUCTOR_ID, 100, 2, 42)?;

        let invalid = RpcResult::new(0, &[0x11; 4]);
        let body = encode_rpc_result(&invalid)?;
        assert!(matches!(
            validate_service_body(&body, RPC_RESULT_CONSTRUCTOR_ID, 100, 2, 42),
            Err(ServiceError::InvalidMessageId)
        ));
        Ok(())
    }

    #[test]
    fn empty_rpc_drop_answers_require_an_exact_header() -> Result<(), ServiceError> {
        for constructor_id in [
            RPC_ANSWER_UNKNOWN_CONSTRUCTOR_ID,
            RPC_ANSWER_DROPPED_RUNNING_CONSTRUCTOR_ID,
        ] {
            let body = Vec::from(constructor_id.to_le_bytes());
            validate_service_body(&body, constructor_id, 100, 2, 42)?;

            let mut trailing = body.clone();
            trailing.extend_from_slice(&[0; 4]);
            assert!(validate_service_body(&trailing, constructor_id, 100, 2, 42).is_err());
            assert!(validate_service_body(&body[..3], constructor_id, 100, 2, 42).is_err());
        }
        Ok(())
    }

    #[test]
    fn msgs_all_info_rejects_invalid_vectors_and_incomplete_fields() -> Result<(), ServiceError> {
        let mut bare_vector = Writer::new();
        bare_vector.write_u32(MSGS_ALL_INFO_CONSTRUCTOR_ID)?;
        bare_vector.write_vector_length(1)?;
        bare_vector.write_i64(10)?;
        bare_vector.write_string("ok")?;
        let bare_vector = bare_vector.into_inner();
        assert!(
            validate_service_body(&bare_vector, MSGS_ALL_INFO_CONSTRUCTOR_ID, 100, 2, 42).is_err()
        );

        let mut nonpositive_id = Writer::new();
        nonpositive_id.write_u32(MSGS_ALL_INFO_CONSTRUCTOR_ID)?;
        nonpositive_id.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        nonpositive_id.write_vector_length(1)?;
        nonpositive_id.write_i64(0)?;
        nonpositive_id.write_string("ok")?;
        let nonpositive_id = nonpositive_id.into_inner();
        assert!(matches!(
            validate_service_body(&nonpositive_id, MSGS_ALL_INFO_CONSTRUCTOR_ID, 100, 2, 42),
            Err(ServiceError::InvalidMessageId)
        ));

        let mut excessive_count = Writer::new();
        excessive_count.write_u32(MSGS_ALL_INFO_CONSTRUCTOR_ID)?;
        excessive_count.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        excessive_count.write_vector_length(MAX_SERVICE_IDS + 1)?;
        excessive_count.write_string("ok")?;
        let excessive_count = excessive_count.into_inner();
        assert!(matches!(
            validate_service_body(&excessive_count, MSGS_ALL_INFO_CONSTRUCTOR_ID, 100, 2, 42),
            Err(ServiceError::TooManyIds)
        ));

        let mut valid = Writer::new();
        valid.write_u32(MSGS_ALL_INFO_CONSTRUCTOR_ID)?;
        valid.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        valid.write_vector_length(1)?;
        valid.write_i64(10)?;
        valid.write_string("ok")?;
        let mut truncated = valid.into_inner();
        truncated.truncate(truncated.len() - 4);
        assert!(
            validate_service_body(&truncated, MSGS_ALL_INFO_CONSTRUCTOR_ID, 100, 2, 42).is_err()
        );
        Ok(())
    }

    #[test]
    fn containers_and_gzip_use_the_existing_bounded_mtproto_codecs() -> Result<(), ServiceError> {
        let inner_body = [0x11; 4];
        let container = MessageContainer::new(vec![Message::new(10, 1, &inner_body)]);
        let body = encode_message_container(&container)?;
        validate_service_body(&body, MSG_CONTAINER_CONSTRUCTOR_ID, 100, 2, 42)?;
        assert!(validate_service_body(&body, MSG_CONTAINER_CONSTRUCTOR_ID, 10, 2, 42).is_err());
        assert!(validate_service_body(&body, MSG_CONTAINER_CONSTRUCTOR_ID, 100, 0, 42).is_err());

        let packed = GzipPacked::new(include_bytes!("../tests/fixtures/gzip-container.bin"));
        let body = encode_gzip_packed(&packed)?;
        validate_service_body(&body, GZIP_PACKED_CONSTRUCTOR_ID, 11, 2, 42)?;
        assert!(validate_service_body(&body, GZIP_PACKED_CONSTRUCTOR_ID, 10, 2, 42).is_err());
        Ok(())
    }

    #[test]
    fn unknown_constructors_and_invalid_shapes_fail_closed() {
        let unknown = [0x11; 4];
        assert!(matches!(
            validate_service_body(&unknown, 0x1111_1111, 100, 2, 42),
            Err(ServiceError::UnsupportedConstructor(0x1111_1111))
        ));
        assert!(matches!(
            validate_service_body(&unknown, PING_CONSTRUCTOR_ID, 100, 2, 42),
            Err(ServiceError::InvalidConstructor { .. })
        ));
        assert!(matches!(
            validate_service_body(&[0; 3], PING_CONSTRUCTOR_ID, 100, 2, 42),
            Err(ServiceError::InvalidBody)
        ));
    }
}
