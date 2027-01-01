#![forbid(unsafe_code)]

//! Bounded Sans-I/O planning for Telegram DC migrations.
//!
//! This module plans the next DC and the caller-owned actions required after a
//! migration response. It does not open sockets, perform DNS, encode an RPC, or
//! contact a Test DC. Raw `rpc_error` classification remains in `stg-wire`; this
//! module accepts its already-classified base name and numeric parameter instead
//! of maintaining a second parser for attacker-controlled error strings.
//!
//! Every plan requires the first request on the new connection/key to be wrapped
//! by the transport owner in `invokeWithLayer(layer, initConnection(...))`. The
//! planner records the caller-supplied layer and never invents device, OS, app,
//! language, proxy, or query fields. Those fields must come from the application
//! owner. The plan is only a requirement marker; it is not evidence that an RPC
//! was encoded or sent.
//!
//! A planner owns only a bounded chain of logical DC IDs. It rejects profile
//! mixing, same-DC responses, repeated targets, and chains beyond its local
//! anti-livelock bound. Failed planning does not advance the chain. User and bot
//! sessions remain distinct: user migrations request export/import authorization,
//! while bot migrations request a separate bot session. QR login-token migration
//! is user-only and borrows the token without copying or logging it.

use core::fmt;

use crate::{DcId, DcWireError, DcWireId};

/// Local anti-livelock bound, not a Telegram protocol constant.
///
/// Three migrations permit four distinct logical DCs in one planner chain. A
/// caller that needs a longer recovery chain must start a new explicitly reviewed
/// planner instead of silently extending this bound.
pub const MAX_MIGRATION_HOPS: usize = 3;

/// Local allocation-free bound for a borrowed login token.
///
/// This is an anti-DoS/resource limit for the planner, not a claim about a
/// server-side token-size guarantee. The token remains owned by its caller.
pub const MAX_LOGIN_TOKEN_BYTES: usize = 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MigrationKind {
    Phone,
    Network,
    User,
    File,
    LoginToken,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountOwner {
    User,
    Bot,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionMigrationPolicy {
    ExportImportAuthorization,
    SeparateBotSession,
    ImportLoginToken,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MigrationError {
    InvalidLayer,
    InvalidTarget,
    ProfileMismatch,
    SameDataCenter,
    MigrationLoop,
    ChainExhausted,
    UnsupportedMigration,
    UnsupportedOwner,
    InvalidLoginToken,
    Wire(DcWireError),
}

impl fmt::Display for MigrationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::InvalidLayer => "initConnection layer must be nonzero",
            Self::InvalidTarget => "migration target is not a logical DC 1 through 5",
            Self::ProfileMismatch => "production and Test DC profiles cannot be mixed",
            Self::SameDataCenter => "migration response names the current DC",
            Self::MigrationLoop => "migration target repeats an earlier DC in this chain",
            Self::ChainExhausted => "migration chain reached its local hop bound",
            Self::UnsupportedMigration => "RPC error name is not a supported migration family",
            Self::UnsupportedOwner => "this migration owner or operation is not supported",
            Self::InvalidLoginToken => "login token must be nonempty and within the local bound",
            Self::Wire(error) => {
                return write!(formatter, "DC wire transformation failed: {error}");
            }
        };
        formatter.write_str(text)
    }
}

/// Immutable result of one validated migration step.
///
/// `wire_id` is the signed Obfuscated2 handshake value after exactly one test
/// offset transformation. `key_exchange_id` is the separate key-exchange value.
/// The two values must not be passed through another offset transformation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MigrationPlan {
    kind: MigrationKind,
    owner: AccountOwner,
    from: DcId,
    to: DcId,
    hop: usize,
    session_policy: SessionMigrationPolicy,
    init_connection_layer: u32,
    wire_id: DcWireId,
    key_exchange_id: DcWireId,
}

impl MigrationPlan {
    pub const fn kind(self) -> MigrationKind {
        self.kind
    }

    pub const fn owner(self) -> AccountOwner {
        self.owner
    }

    pub const fn from(self) -> DcId {
        self.from
    }

    pub const fn to(self) -> DcId {
        self.to
    }

    pub const fn hop(self) -> usize {
        self.hop
    }

    pub const fn session_policy(self) -> SessionMigrationPolicy {
        self.session_policy
    }

    pub const fn init_connection_layer(self) -> u32 {
        self.init_connection_layer
    }

    /// The transport owner must wrap the first request on this new DC/key.
    pub const fn requires_init_connection(self) -> bool {
        true
    }

    pub const fn wire_id(self) -> DcWireId {
        self.wire_id
    }

    pub const fn key_exchange_id(self) -> DcWireId {
        self.key_exchange_id
    }
}

/// A bounded migration chain. Construction and every step are deterministic.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MigrationPlanner {
    current: DcId,
    visited: [Option<DcId>; MAX_MIGRATION_HOPS + 1],
    len: usize,
    init_connection_layer: u32,
}

impl MigrationPlanner {
    pub fn new(current: DcId, init_connection_layer: u32) -> Result<Self, MigrationError> {
        if init_connection_layer == 0 {
            return Err(MigrationError::InvalidLayer);
        }
        let mut visited = [None; MAX_MIGRATION_HOPS + 1];
        visited[0] = Some(current);
        Ok(Self {
            current,
            visited,
            len: 1,
            init_connection_layer,
        })
    }

    pub const fn current(&self) -> DcId {
        self.current
    }

    pub fn hops_taken(&self) -> usize {
        self.len - 1
    }

    pub fn remaining_hops(&self) -> usize {
        MAX_MIGRATION_HOPS.saturating_sub(self.hops_taken())
    }

    /// Plans one of the four RPC migration families using the already-classified
    /// base name (`PHONE`, `NETWORK`, `USER`, or `FILE`) and its numeric suffix.
    /// The target inherits the current production/Test profile; it cannot switch
    /// profiles implicitly.
    pub fn plan_rpc_migration(
        &mut self,
        owner: AccountOwner,
        name: &[u8],
        parameter: u32,
    ) -> Result<MigrationPlan, MigrationError> {
        let kind = if name == b"PHONE" {
            MigrationKind::Phone
        } else if name == b"NETWORK" {
            MigrationKind::Network
        } else if name == b"USER" {
            MigrationKind::User
        } else if name == b"FILE" {
            MigrationKind::File
        } else {
            return Err(MigrationError::UnsupportedMigration);
        };
        let target = self.target_from_parameter(parameter)?;
        self.plan(owner, kind, target)
    }

    /// Plans `auth.loginTokenMigrateTo(dc_id, token)` without copying the token.
    /// The returned value borrows it for the caller's subsequent TL encoder.
    /// Bot-owned QR migration is rejected rather than silently creating a bot
    /// session with a user login token.
    pub fn plan_login_token_migration<'a>(
        &mut self,
        owner: AccountOwner,
        target: DcId,
        token: &'a [u8],
    ) -> Result<LoginTokenMigration<'a>, MigrationError> {
        if owner != AccountOwner::User {
            return Err(MigrationError::UnsupportedOwner);
        }
        if token.is_empty() || token.len() > MAX_LOGIN_TOKEN_BYTES {
            return Err(MigrationError::InvalidLoginToken);
        }
        let plan = self.plan(owner, MigrationKind::LoginToken, target)?;
        Ok(LoginTokenMigration { plan, token })
    }

    fn target_from_parameter(&self, parameter: u32) -> Result<DcId, MigrationError> {
        if !(1..=5).contains(&parameter) {
            return Err(MigrationError::InvalidTarget);
        }
        let logical = u8::try_from(parameter).map_err(|_| MigrationError::InvalidTarget)?;
        if self.current.is_test() {
            DcId::test(logical).map_err(|_| MigrationError::InvalidTarget)
        } else {
            DcId::production(logical).map_err(|_| MigrationError::InvalidTarget)
        }
    }

    fn plan(
        &mut self,
        owner: AccountOwner,
        kind: MigrationKind,
        target: DcId,
    ) -> Result<MigrationPlan, MigrationError> {
        if owner == AccountOwner::Bot && kind == MigrationKind::LoginToken {
            return Err(MigrationError::UnsupportedOwner);
        }
        if self.current.is_test() != target.is_test() {
            return Err(MigrationError::ProfileMismatch);
        }
        if self.current == target {
            return Err(MigrationError::SameDataCenter);
        }
        if self.len > MAX_MIGRATION_HOPS {
            return Err(MigrationError::ChainExhausted);
        }
        if self
            .visited
            .iter()
            .take(self.len)
            .any(|entry| *entry == Some(target))
        {
            return Err(MigrationError::MigrationLoop);
        }
        let next_len = self
            .len
            .checked_add(1)
            .ok_or(MigrationError::ChainExhausted)?;

        // Compute every fallible value before changing the chain. In particular,
        // the test offset is applied once here, not again by a transport caller.
        let logical_wire = DcWireId::new(target.get()).map_err(MigrationError::Wire)?;
        let wire_id = logical_wire
            .plain_obfuscated_handshake(target.is_test())
            .map_err(MigrationError::Wire)?;
        let key_exchange_id =
            DcWireId::new(target.key_exchange_id()).map_err(MigrationError::Wire)?;
        let session_policy = match (owner, kind) {
            (_, MigrationKind::LoginToken) => SessionMigrationPolicy::ImportLoginToken,
            (AccountOwner::User, _) => SessionMigrationPolicy::ExportImportAuthorization,
            (AccountOwner::Bot, _) => SessionMigrationPolicy::SeparateBotSession,
        };
        let plan = MigrationPlan {
            kind,
            owner,
            from: self.current,
            to: target,
            hop: self.len,
            session_policy,
            init_connection_layer: self.init_connection_layer,
            wire_id,
            key_exchange_id,
        };

        let slot = self
            .visited
            .get_mut(self.len)
            .ok_or(MigrationError::ChainExhausted)?;
        *slot = Some(target);
        self.current = target;
        self.len = next_len;
        Ok(plan)
    }
}

/// A login-token migration plan with a borrowed, caller-owned secret.
///
/// There is deliberately no `Clone` implementation and no token-bearing
/// `Debug` output. Dropping this value does not zeroize the caller's buffer;
/// the owner remains responsible for zeroization after encoding.
pub struct LoginTokenMigration<'a> {
    plan: MigrationPlan,
    token: &'a [u8],
}

impl<'a> LoginTokenMigration<'a> {
    pub fn plan(&self) -> &MigrationPlan {
        &self.plan
    }

    pub fn token(&self) -> &'a [u8] {
        self.token
    }
}

impl fmt::Debug for LoginTokenMigration<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LoginTokenMigration")
            .field("plan", &self.plan)
            .field("token", &"<redacted>")
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn planner(test: bool) -> MigrationPlanner {
        let current = if test {
            DcId::test(1)
        } else {
            DcId::production(1)
        }
        .unwrap();
        MigrationPlanner::new(current, 237).unwrap()
    }

    #[test]
    fn all_rpc_families_plan_without_changing_profile() {
        let cases: [(&[u8], MigrationKind); 4] = [
            (b"PHONE", MigrationKind::Phone),
            (b"NETWORK", MigrationKind::Network),
            (b"USER", MigrationKind::User),
            (b"FILE", MigrationKind::File),
        ];
        for (name, expected_kind) in cases {
            let mut planner = planner(false);
            let plan = planner
                .plan_rpc_migration(AccountOwner::User, name, 2)
                .unwrap();
            assert_eq!(plan.kind(), expected_kind);
            assert_eq!(plan.from().get(), 1);
            assert_eq!(plan.to().get(), 2);
            assert_eq!(plan.hop(), 1);
            assert_eq!(
                plan.session_policy(),
                SessionMigrationPolicy::ExportImportAuthorization
            );
            assert!(plan.requires_init_connection());
            assert_eq!(plan.init_connection_layer(), 237);
            assert_eq!(plan.wire_id().get(), 2);
            assert_eq!(plan.key_exchange_id().get(), 2);
            assert_eq!(planner.current().get(), 2);
            assert_eq!(planner.hops_taken(), 1);
        }
    }

    #[test]
    fn test_dc_and_bot_policy_use_one_offset_and_separate_session() {
        let mut planner = planner(true);
        let plan = planner
            .plan_rpc_migration(AccountOwner::Bot, b"NETWORK", 2)
            .unwrap();
        assert!(plan.to().is_test());
        assert_eq!(
            plan.session_policy(),
            SessionMigrationPolicy::SeparateBotSession
        );
        assert_eq!(plan.wire_id().get(), 10_002);
        assert_eq!(plan.key_exchange_id().get(), 10_002);
        assert_eq!(planner.current().get(), 2);
        assert!(planner.current().is_test());
    }

    #[test]
    fn login_token_is_user_only_borrowed_and_redacted() {
        let token = [0xde, 0xad, 0xbe, 0xef];
        let mut planner = planner(false);
        let target = DcId::production(3).unwrap();
        let migration = planner
            .plan_login_token_migration(AccountOwner::User, target, &token)
            .unwrap();
        assert_eq!(migration.plan().kind(), MigrationKind::LoginToken);
        assert_eq!(
            migration.plan().session_policy(),
            SessionMigrationPolicy::ImportLoginToken
        );
        assert_eq!(migration.token(), token.as_slice());
        let rendered = format!("{migration:?}");
        let token_debug = format!("{token:?}");
        assert!(rendered.contains("<redacted>"));
        assert!(!rendered.contains(token_debug.as_str()));
        assert_eq!(planner.current().get(), 3);

        let before = planner.clone();
        assert!(matches!(
            planner.plan_login_token_migration(AccountOwner::Bot, target, &token),
            Err(MigrationError::UnsupportedOwner)
        ));
        assert_eq!(planner, before);
        assert!(matches!(
            planner.plan_login_token_migration(AccountOwner::User, target, &[]),
            Err(MigrationError::InvalidLoginToken)
        ));
        assert_eq!(planner, before);
        assert!(matches!(
            planner.plan_login_token_migration(
                AccountOwner::User,
                target,
                &[0_u8; MAX_LOGIN_TOKEN_BYTES + 1],
            ),
            Err(MigrationError::InvalidLoginToken)
        ));
        assert_eq!(planner, before);
    }

    #[test]
    fn invalid_names_targets_and_profile_mixing_are_atomic() {
        let mut planner = planner(false);
        let before = planner.clone();
        assert_eq!(
            planner.plan_rpc_migration(AccountOwner::User, b"CUSTOM", 2),
            Err(MigrationError::UnsupportedMigration)
        );
        assert_eq!(planner, before);
        for parameter in [0, 6, u32::MAX] {
            assert_eq!(
                planner.plan_rpc_migration(AccountOwner::User, b"PHONE", parameter),
                Err(MigrationError::InvalidTarget)
            );
            assert_eq!(planner, before);
        }
        assert_eq!(
            planner.plan_rpc_migration(AccountOwner::User, b"PHONE", 1),
            Err(MigrationError::SameDataCenter)
        );
        assert_eq!(planner, before);

        let test_target = DcId::test(2).unwrap();
        assert!(matches!(
            planner.plan_login_token_migration(AccountOwner::User, test_target, &[1]),
            Err(MigrationError::ProfileMismatch)
        ));
        assert_eq!(planner, before);
        assert_eq!(
            MigrationPlanner::new(before.current(), 0),
            Err(MigrationError::InvalidLayer)
        );
    }

    #[test]
    fn token_bound_and_initial_budget_are_explicit() {
        let mut planner = planner(false);
        assert_eq!(planner.remaining_hops(), MAX_MIGRATION_HOPS);
        let target = DcId::production(2).unwrap();
        let token = [7_u8; MAX_LOGIN_TOKEN_BYTES];
        let migration = planner
            .plan_login_token_migration(AccountOwner::User, target, &token)
            .unwrap();
        assert_eq!(migration.token(), token.as_slice());
        assert_eq!(planner.hops_taken(), 1);
        assert_eq!(planner.remaining_hops(), MAX_MIGRATION_HOPS - 1);
    }

    #[test]
    fn loops_and_hop_bound_fail_without_partial_advancement() {
        let mut planner = planner(false);
        planner
            .plan_rpc_migration(AccountOwner::User, b"PHONE", 2)
            .unwrap();
        planner
            .plan_rpc_migration(AccountOwner::User, b"NETWORK", 3)
            .unwrap();
        let before_loop = planner.clone();
        assert_eq!(
            planner.plan_rpc_migration(AccountOwner::User, b"USER", 2),
            Err(MigrationError::MigrationLoop)
        );
        assert_eq!(planner, before_loop);

        planner
            .plan_rpc_migration(AccountOwner::User, b"FILE", 4)
            .unwrap();
        let before_bound = planner.clone();
        assert_eq!(planner.remaining_hops(), 0);
        assert_eq!(
            planner.plan_rpc_migration(AccountOwner::User, b"PHONE", 5),
            Err(MigrationError::ChainExhausted)
        );
        assert_eq!(planner, before_bound);
        assert_eq!(planner.current().get(), 4);
        assert_eq!(planner.hops_taken(), MAX_MIGRATION_HOPS);
    }
}
