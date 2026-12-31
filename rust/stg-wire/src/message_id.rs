#![forbid(unsafe_code)]

//! Sans-I/O MTProto message identifiers, server yield bits, and server time.
//!
//! A message identifier couples the approximate creation time (Unix seconds in
//! the upper 32 bits and a fraction of a second in the lower 32 bits) with a
//! two-bit yield. The yield values are `0` for client messages, `1` for server
//! responses, and `3` for messages from the server. Value `2` is not a valid
//! message type and is rejected rather than guessed.
//!
//! This module performs no socket, DNS, cryptographic, or session I/O. The
//! caller supplies all time and jitter values. `ServerMessageIdAllocator` keeps
//! generated server IDs monotonic within one server session; resetting it is
//! explicitly a new-session operation. `ServerTime` tracks an explicitly seeded
//! or observed server-minus-local offset and never silently falls back to the
//! local clock.

use core::fmt;

pub const NANOS_PER_SECOND: i64 = 1_000_000_000;
pub const MESSAGE_ID_FRACTION_BITS: u32 = 32;
pub const MESSAGE_ID_JITTER_BITS: u32 = 22;
pub const MESSAGE_ID_JITTER_MASK: u32 = (1 << MESSAGE_ID_JITTER_BITS) - 1;
pub const SERVER_TIME_PAST_WINDOW_SECONDS: i64 = 300;
pub const SERVER_TIME_FUTURE_WINDOW_SECONDS: i64 = 30;
/// TDLib/gotd only raise an observed offset by at least this amount.
pub const MIN_SERVER_OFFSET_STEP_NANOS: i64 = 100_000;

const MESSAGE_ID_MODULO: u64 = 4;
const SERVER_TIME_PAST_WINDOW_NANOS: i64 = SERVER_TIME_PAST_WINDOW_SECONDS * NANOS_PER_SECOND;
const SERVER_TIME_FUTURE_WINDOW_NANOS: i64 = SERVER_TIME_FUTURE_WINDOW_SECONDS * NANOS_PER_SECOND;
const YIELD_CLIENT: u64 = 0;
const YIELD_SERVER_RESPONSE: u64 = 1;
const YIELD_FROM_SERVER: u64 = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MessageType {
    Client,
    ServerResponse,
    FromServer,
}

impl MessageType {
    pub const fn yield_bits(self) -> u64 {
        match self {
            Self::Client => YIELD_CLIENT,
            Self::ServerResponse => YIELD_SERVER_RESPONSE,
            Self::FromServer => YIELD_FROM_SERVER,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MessageIdError {
    InvalidMessageId,
    InvalidMessageType,
    UnknownYield(u8),
    InvalidTime,
    TimeNotInitialized,
    TimeOverflow,
    MessageIdOverflow,
    MessageIdExhausted,
    MessageOutsideTimeWindow,
}

impl fmt::Display for MessageIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMessageId => f.write_str("invalid MTProto message identifier"),
            Self::InvalidMessageType => {
                f.write_str("message identifier has a non-server yield for this operation")
            }
            Self::UnknownYield(yield_bits) => {
                write!(f, "unknown MTProto message yield bits {yield_bits}")
            }
            Self::InvalidTime => f.write_str("message time must be nonnegative"),
            Self::TimeNotInitialized => {
                f.write_str("server time offset has not been seeded or observed")
            }
            Self::TimeOverflow => f.write_str("server time arithmetic overflowed"),
            Self::MessageIdOverflow => f.write_str("message ID timestamp overflow"),
            Self::MessageIdExhausted => {
                f.write_str("message ID space exhausted; start a new server session")
            }
            Self::MessageOutsideTimeWindow => {
                f.write_str("server message is outside the synchronized time window")
            }
        }
    }
}

/// Returns the protocol type encoded by the two low bits of a positive ID.
pub fn message_type(msg_id: i64) -> Result<MessageType, MessageIdError> {
    if msg_id <= 0 {
        return Err(MessageIdError::InvalidMessageId);
    }
    match (msg_id as u64) & (MESSAGE_ID_MODULO - 1) {
        YIELD_CLIENT => Ok(MessageType::Client),
        YIELD_SERVER_RESPONSE => Ok(MessageType::ServerResponse),
        YIELD_FROM_SERVER => Ok(MessageType::FromServer),
        yield_bits => Err(MessageIdError::UnknownYield(yield_bits as u8)),
    }
}

/// Decodes the approximate creation time in Unix nanoseconds.
///
/// The fraction is decoded with integer arithmetic, including the caller's
/// jitter bits, just as the reference implementation does. The low word must
/// be nonzero for client IDs; server yield bits already make it nonzero.
pub fn message_creation_nanos(msg_id: i64) -> Result<i64, MessageIdError> {
    message_type(msg_id)?;
    if msg_id as u32 == 0 {
        return Err(MessageIdError::InvalidMessageId);
    }
    let seconds = i64::try_from((msg_id as u64) >> MESSAGE_ID_FRACTION_BITS)
        .map_err(|_| MessageIdError::TimeOverflow)?;
    let fraction = u64::from(msg_id as u32);
    let seconds_nanos = seconds
        .checked_mul(NANOS_PER_SECOND)
        .ok_or(MessageIdError::TimeOverflow)?;
    let fraction_nanos = fraction
        .checked_mul(NANOS_PER_SECOND as u64)
        .ok_or(MessageIdError::TimeOverflow)?
        / (1_u64 << MESSAGE_ID_FRACTION_BITS);
    seconds_nanos
        .checked_add(i64::try_from(fraction_nanos).map_err(|_| MessageIdError::TimeOverflow)?)
        .ok_or(MessageIdError::TimeOverflow)
}

/// Validates a server response/from-server ID and its inclusive receive window.
///
/// `server_now_unix_seconds` must come from a synchronized server clock. The
/// accepted interval is `[server_now - 300s, server_now + 30s]`. This existing
/// seconds-based API retains its original validation order; new session owners
/// should use `validate_server_message_id_nanos` to retain clock fractions.
pub fn validate_server_message_id(
    msg_id: i64,
    server_now_unix_seconds: i64,
) -> Result<i64, MessageIdError> {
    if !matches!(
        message_type(msg_id)?,
        MessageType::ServerResponse | MessageType::FromServer
    ) {
        return Err(MessageIdError::InvalidMessageType);
    }
    if server_now_unix_seconds < 0 {
        return Err(MessageIdError::InvalidTime);
    }
    let created = message_creation_nanos(msg_id)?;
    let server_now = server_now_unix_seconds
        .checked_mul(NANOS_PER_SECOND)
        .ok_or(MessageIdError::TimeOverflow)?;
    validate_server_message_window(created, server_now)
}

/// Validates a server ID against a synchronized Unix-nanosecond clock.
///
/// Unlike the seconds API, this entry point does not truncate the current
/// server time. The accepted interval remains inclusive at
/// `[server_now - 300s, server_now + 30s]`; invalid types, negative time, and
/// arithmetic overflow fail closed.
pub fn validate_server_message_id_nanos(
    msg_id: i64,
    server_now_unix_nanos: i64,
) -> Result<i64, MessageIdError> {
    if !matches!(
        message_type(msg_id)?,
        MessageType::ServerResponse | MessageType::FromServer
    ) {
        return Err(MessageIdError::InvalidMessageType);
    }
    if server_now_unix_nanos < 0 {
        return Err(MessageIdError::InvalidTime);
    }
    let created = message_creation_nanos(msg_id)?;
    validate_server_message_window(created, server_now_unix_nanos)
}

fn validate_server_message_window(
    created: i64,
    server_now_unix_nanos: i64,
) -> Result<i64, MessageIdError> {
    let earliest = server_now_unix_nanos
        .checked_sub(SERVER_TIME_PAST_WINDOW_NANOS)
        .ok_or(MessageIdError::TimeOverflow)?;
    let latest = server_now_unix_nanos
        .checked_add(SERVER_TIME_FUTURE_WINDOW_NANOS)
        .ok_or(MessageIdError::TimeOverflow)?;
    if created < earliest || created > latest {
        return Err(MessageIdError::MessageOutsideTimeWindow);
    }
    Ok(created)
}

/// Monotonic generator for server response (`01`) and from-server (`11`) IDs.
///
/// Jitter is non-secret caller input. The low 22 bits are XORed into the
/// fractional part; the remaining bits select a bounded fallback step when the
/// injected clock regresses or repeats. A failed allocation leaves `last`
/// unchanged. The client allocator in `service` is intentionally not changed.
#[derive(Clone, Debug, Default)]
pub struct ServerMessageIdAllocator {
    last: i64,
}

impl ServerMessageIdAllocator {
    pub const fn new() -> Self {
        Self { last: 0 }
    }

    pub fn next(
        &mut self,
        now_unix_nanos: i64,
        jitter: u32,
        kind: MessageType,
    ) -> Result<i64, MessageIdError> {
        if now_unix_nanos < 0 {
            return Err(MessageIdError::InvalidTime);
        }
        let yield_bits = match kind {
            MessageType::Client => return Err(MessageIdError::InvalidMessageType),
            MessageType::ServerResponse | MessageType::FromServer => kind.yield_bits(),
        };
        let seconds = now_unix_nanos / NANOS_PER_SECOND;
        let nanos = now_unix_nanos % NANOS_PER_SECOND;
        let base = (seconds as u64)
            .checked_mul(1_u64 << MESSAGE_ID_FRACTION_BITS)
            .ok_or(MessageIdError::MessageIdOverflow)?;
        let fraction = ((((nanos as u64) << MESSAGE_ID_FRACTION_BITS) / NANOS_PER_SECOND as u64)
            ^ u64::from(jitter & MESSAGE_ID_JITTER_MASK))
            & !3;
        let candidate = i64::try_from(base | fraction | yield_bits)
            .map_err(|_| MessageIdError::MessageIdOverflow)?;
        let candidate = if candidate > self.last {
            candidate
        } else {
            let step = i64::from((jitter >> MESSAGE_ID_JITTER_BITS) & 0x3ff) + 1;
            let increment = step
                .checked_mul(MESSAGE_ID_MODULO as i64)
                .ok_or(MessageIdError::MessageIdExhausted)?;
            let aligned = self.last & !(MESSAGE_ID_MODULO as i64 - 1);
            aligned
                .checked_add(increment)
                .ok_or(MessageIdError::MessageIdExhausted)?
                | yield_bits as i64
        };
        if candidate <= self.last
            || candidate <= 0
            || candidate & 3 != yield_bits as i64
            || candidate as u32 == 0
            || message_type(candidate)? != kind
        {
            return Err(MessageIdError::MessageIdExhausted);
        }
        self.last = candidate;
        Ok(candidate)
    }

    pub const fn last(&self) -> i64 {
        self.last
    }

    /// Forgetting the old ID is permitted only after a new server session.
    pub fn reset_for_new_session(&mut self) {
        self.last = 0;
    }
}

/// Server-minus-local clock offset with explicit bootstrap semantics.
///
/// `new` starts uninitialized. `with_seed` accepts an explicit persisted or
/// otherwise trusted offset, but the first observed server message replaces it
/// even when the replacement is lower. Later observations only raise the offset
/// by more than 100 microseconds. `reset_message` is the explicit correction
/// path for a bad-message notification; it does not reset session state.
#[derive(Clone, Debug, Default)]
pub struct ServerTime {
    offset_nanos: Option<i64>,
    observed: bool,
}

impl ServerTime {
    pub const fn new() -> Self {
        Self {
            offset_nanos: None,
            observed: false,
        }
    }

    pub const fn with_seed(offset_nanos: i64) -> Self {
        Self {
            offset_nanos: Some(offset_nanos),
            observed: false,
        }
    }

    /// Seeds only before the first observation. Returns whether state changed.
    pub fn seed(&mut self, offset_nanos: i64) -> bool {
        if self.observed {
            return false;
        }
        self.offset_nanos = Some(offset_nanos);
        true
    }

    pub const fn offset(&self) -> Option<i64> {
        self.offset_nanos
    }

    pub const fn is_observed(&self) -> bool {
        self.observed
    }

    /// Returns server time using an explicit seed or an observed offset.
    /// An uninitialized clock fails closed instead of using local time alone.
    pub fn server_now(&self, local_now_unix_nanos: i64) -> Result<i64, MessageIdError> {
        if local_now_unix_nanos < 0 {
            return Err(MessageIdError::InvalidTime);
        }
        let offset = self
            .offset_nanos
            .ok_or(MessageIdError::TimeNotInitialized)?;
        let now = local_now_unix_nanos
            .checked_add(offset)
            .ok_or(MessageIdError::TimeOverflow)?;
        if now < 0 {
            return Err(MessageIdError::InvalidTime);
        }
        Ok(now)
    }

    /// Observes a validated server response/from-server message ID.
    /// Returns whether the offset changed. The caller must still enforce the
    /// receive time window and replay policy before dispatching the message.
    pub fn observe_message(
        &mut self,
        msg_id: i64,
        local_now_unix_nanos: i64,
    ) -> Result<bool, MessageIdError> {
        let server_time = server_message_creation_nanos(msg_id)?;
        self.observe(server_time, local_now_unix_nanos)
    }

    /// Explicitly resets the offset from a server message, including downwards.
    /// For `bad_msg_notification` code 17, pass the notification's own server
    /// `msg_id`, not its `bad_msg_id`; session failure/reset remains owner work.
    pub fn reset_message(
        &mut self,
        msg_id: i64,
        local_now_unix_nanos: i64,
    ) -> Result<(), MessageIdError> {
        let server_time = server_message_creation_nanos(msg_id)?;
        let offset = server_time_offset(server_time, local_now_unix_nanos)?;
        self.offset_nanos = Some(offset);
        self.observed = true;
        Ok(())
    }

    fn observe(
        &mut self,
        server_time_nanos: i64,
        local_now_unix_nanos: i64,
    ) -> Result<bool, MessageIdError> {
        let offset = server_time_offset(server_time_nanos, local_now_unix_nanos)?;
        if !self.observed {
            self.offset_nanos = Some(offset);
            self.observed = true;
            return Ok(true);
        }
        let current = self
            .offset_nanos
            .ok_or(MessageIdError::TimeNotInitialized)?;
        let threshold = current
            .checked_add(MIN_SERVER_OFFSET_STEP_NANOS)
            .ok_or(MessageIdError::TimeOverflow)?;
        if offset > threshold {
            self.offset_nanos = Some(offset);
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

fn server_message_creation_nanos(msg_id: i64) -> Result<i64, MessageIdError> {
    if !matches!(
        message_type(msg_id)?,
        MessageType::ServerResponse | MessageType::FromServer
    ) {
        return Err(MessageIdError::InvalidMessageType);
    }
    message_creation_nanos(msg_id)
}

fn server_time_offset(
    server_time_nanos: i64,
    local_now_unix_nanos: i64,
) -> Result<i64, MessageIdError> {
    if server_time_nanos < 0 || local_now_unix_nanos < 0 {
        return Err(MessageIdError::InvalidTime);
    }
    server_time_nanos
        .checked_sub(local_now_unix_nanos)
        .ok_or(MessageIdError::TimeOverflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id_at(nanos: i64, message_type: MessageType) -> Result<i64, MessageIdError> {
        ServerMessageIdAllocator::new().next(nanos, 0, message_type)
    }

    #[test]
    fn server_yield_types_match_the_pinned_gotd_vector() -> Result<(), MessageIdError> {
        let now = 1_539_214_926_000_013_600;
        let response = id_at(now, MessageType::ServerResponse)?;
        let from_server = id_at(now, MessageType::FromServer)?;
        assert_eq!(response, 0x5bbe_8e4e_0000_e429);
        assert_eq!(from_server, 0x5bbe_8e4e_0000_e42b);
        assert_eq!(message_type(response)?, MessageType::ServerResponse);
        assert_eq!(message_type(from_server)?, MessageType::FromServer);
        assert_eq!(message_creation_nanos(response)?, 1_539_214_926_000_013_599);
        assert_eq!(
            message_type(0x5bbe_8e4e_0000_e42a),
            Err(MessageIdError::UnknownYield(2))
        );
        assert_eq!(
            ServerMessageIdAllocator::new().next(now, 0, MessageType::Client),
            Err(MessageIdError::InvalidMessageType)
        );
        Ok(())
    }

    #[test]
    fn server_allocator_is_monotonic_across_types_and_clock_regression()
    -> Result<(), MessageIdError> {
        let now = 1_700_000_000_123_456_789;
        let mut ids = ServerMessageIdAllocator::new();
        let response = ids.next(now, 0x0012_3456, MessageType::ServerResponse)?;
        let response_again = ids.next(now, 0x0012_3456, MessageType::ServerResponse)?;
        let from_server = ids.next(now, 0x0012_3456, MessageType::FromServer)?;
        let regressed = ids.next(now - 1_000_000_000, 0x0012_3456, MessageType::FromServer)?;
        assert!(response < response_again);
        assert!(response_again < from_server);
        assert!(from_server < regressed);
        for (id, expected_type) in [
            (response, MessageType::ServerResponse),
            (response_again, MessageType::ServerResponse),
            (from_server, MessageType::FromServer),
            (regressed, MessageType::FromServer),
        ] {
            assert_eq!(message_type(id)?, expected_type);
            assert_ne!(id as u32, 0);
        }
        assert_eq!(ids.last(), regressed);
        ids.reset_for_new_session();
        assert_eq!(ids.last(), 0);
        assert_eq!(
            ids.next(1_700_000_000_000_000_000, 0, MessageType::ServerResponse)?,
            0x6553_f100_0000_0001
        );
        Ok(())
    }

    #[test]
    fn server_fallback_can_cross_a_second_without_losing_yield() -> Result<(), MessageIdError> {
        let now = 1_700_000_000_999_999_999;
        let mut ids = ServerMessageIdAllocator::new();
        let first = ids.next(now, 0, MessageType::ServerResponse)?;
        let second = ids.next(now, 0, MessageType::ServerResponse)?;
        let third = ids.next(now, 0, MessageType::ServerResponse)?;
        assert_eq!(first, 0x6553_f100_ffff_fff9);
        assert_eq!(second, 0x6553_f100_ffff_fffd);
        assert_eq!(third, 0x6553_f101_0000_0001);
        assert!(first < second && second < third);
        assert_eq!(message_type(third)?, MessageType::ServerResponse);
        Ok(())
    }

    #[test]
    fn server_id_errors_do_not_advance_state() {
        let mut ids = ServerMessageIdAllocator::new();
        assert_eq!(
            ids.next(-1, 0, MessageType::FromServer),
            Err(MessageIdError::InvalidTime)
        );
        assert_eq!(ids.last(), 0);
        assert!(ids.next(i64::MAX, 0, MessageType::FromServer).is_err());
        assert_eq!(ids.last(), 0);
        assert_eq!(
            ids.next(1_700_000_000_000_000_000, 0, MessageType::Client),
            Err(MessageIdError::InvalidMessageType)
        );
        assert_eq!(ids.last(), 0);
    }

    #[test]
    fn server_time_bootstrap_replaces_seed_and_only_raises_observations()
    -> Result<(), MessageIdError> {
        let local = 1_700_000_000_000_000_000;
        let mut clock = ServerTime::with_seed(3 * NANOS_PER_SECOND);
        assert!(!clock.is_observed());
        assert_eq!(clock.server_now(local)?, local + 3 * NANOS_PER_SECOND);
        assert!(clock.observe_message(
            id_at(local - 600 * NANOS_PER_SECOND, MessageType::FromServer)?,
            local
        )?);
        assert!(clock.is_observed());
        assert_eq!(clock.offset(), Some(-600 * NANOS_PER_SECOND));
        assert_eq!(clock.server_now(local)?, local - 600 * NANOS_PER_SECOND);
        assert!(!clock.observe_message(
            id_at(local - 660 * NANOS_PER_SECOND, MessageType::FromServer)?,
            local
        )?);
        assert!(!clock.observe_message(
            id_at(
                local - 600 * NANOS_PER_SECOND + 50_000,
                MessageType::FromServer
            )?,
            local
        )?);
        assert!(clock.observe_message(
            id_at(local - 540 * NANOS_PER_SECOND, MessageType::FromServer)?,
            local
        )?);
        assert_eq!(clock.offset(), Some(-540 * NANOS_PER_SECOND));
        assert!(!clock.seed(0));
        assert_eq!(clock.offset(), Some(-540 * NANOS_PER_SECOND));
        clock.reset_message(
            id_at(local - 720 * NANOS_PER_SECOND, MessageType::FromServer)?,
            local,
        )?;
        assert_eq!(clock.offset(), Some(-720 * NANOS_PER_SECOND));
        Ok(())
    }

    #[test]
    fn server_time_rejects_uninitialized_bad_types_and_bad_clocks() -> Result<(), MessageIdError> {
        let local = 1_700_000_000_000_000_000;
        let mut clock = ServerTime::new();
        assert_eq!(
            clock.server_now(local),
            Err(MessageIdError::TimeNotInitialized)
        );
        assert!(clock.seed(10));
        assert_eq!(clock.offset(), Some(10));
        // Use a valid client ID directly; server allocators reject client IDs.
        let client = (local / NANOS_PER_SECOND) << 32 | 4;
        assert_eq!(
            clock.observe_message(client, local),
            Err(MessageIdError::InvalidMessageType)
        );
        assert_eq!(clock.offset(), Some(10));
        assert_eq!(
            clock.observe_message(2, local),
            Err(MessageIdError::UnknownYield(2))
        );
        assert_eq!(
            clock.observe_message(id_at(local, MessageType::FromServer)?, -1),
            Err(MessageIdError::InvalidTime)
        );
        assert_eq!(clock.offset(), Some(10));
        Ok(())
    }

    #[test]
    fn server_time_window_is_inclusive_and_fail_closed() -> Result<(), MessageIdError> {
        let now = 1_700_000_000_i64;
        for delta in [-300, 30] {
            let id = id_at((now + delta) * NANOS_PER_SECOND, MessageType::FromServer)?;
            assert_eq!(
                validate_server_message_id(id, now)?,
                (now + delta) * NANOS_PER_SECOND
            );
        }
        for delta in [-301, 31] {
            let id = id_at((now + delta) * NANOS_PER_SECOND, MessageType::FromServer)?;
            assert_eq!(
                validate_server_message_id(id, now),
                Err(MessageIdError::MessageOutsideTimeWindow)
            );
        }
        let client = ((now as u64) << 32 | 4) as i64;
        assert_eq!(
            validate_server_message_id(client, now),
            Err(MessageIdError::InvalidMessageType)
        );
        assert_eq!(
            validate_server_message_id(2, now),
            Err(MessageIdError::UnknownYield(2))
        );
        assert_eq!(
            validate_server_message_id(0, now),
            Err(MessageIdError::InvalidMessageId)
        );
        assert_eq!(
            validate_server_message_id(id_at(now * NANOS_PER_SECOND, MessageType::FromServer)?, -1),
            Err(MessageIdError::InvalidTime)
        );
        assert_eq!(
            validate_server_message_id(
                id_at(now * NANOS_PER_SECOND, MessageType::FromServer)?,
                i64::MAX
            ),
            Err(MessageIdError::TimeOverflow)
        );
        Ok(())
    }
}
