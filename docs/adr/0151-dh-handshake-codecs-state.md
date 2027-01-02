# ADR 0151 — bounded DH handshake codecs and Sans-I/O state

> Renumbered from 0149 to 0151: number 0149 was already taken on main by
> the UI lane's G1.7 ADR when PR #107 merged. Content unchanged; all
> references updated mechanically.


Status: G1 source checkpoint. Exact-head CI, merge state, and remaining gates are
recorded separately in `docs/core-progress.md` and the Issue #9 coordination
handoff. This ADR does not claim a live handshake, transport/session integration,
PFS/SRP, physical-device verification, release, overall G1 completion, or
`core-wave1-ready`.

## Context

PR #104 completed fixed-width DH shared-secret derivation and the auth-key/KDF
helpers. The next protocol boundary is the TL/AES handshake exchange itself:
`req_DH_params`, `server_DH_params`, `server_DH_inner_data`,
`client_DH_inner_data`, `set_client_DH_params`, and `dh_gen_ok/retry/fail`.
The existing record layer authenticates encrypted MTProto messages, but it does
not authenticate the temporary-key `data_with_hash` handshake objects.

## Decision

Add `stg_wire::handshake` as a bounded, `no_std + alloc`, Sans-I/O module. Use
the pinned constructor IDs from `schemas/mtproto.tl` and `stg-tl` for canonical
TL byte strings and exact consumption. Keep socket I/O, nonce generation, and
CSPRNG selection outside the module; all random padding and secret exponents
come through `record::RandomSource`.

The module provides:

- request/response codecs and deterministic mock-server encoders;
- temporary-key AES-256-IGE through internal wrappers around the existing record
  primitive, with `SHA1(data) || data || 0..15 random bytes` framing;
- nonce correlation, the untagged `server_DH_params_fail` hash, and tagged
  `new_nonce_hash1/2/3` verification;
- owned inner-data values and explicit `ValidatedDhParams` composition;
- a fail-closed state machine with a local retry bound (default three, maximum
  three), fresh exponent sampling on every retry, previous-attempt aux hash as
  little-endian `retry_id`, and authorization-key release only after a verified
  `dh_gen_ok`.

`ValidatedDhParams::derive_generator_public` derives fixed-width `g_b` with the
same fixed-work secret-exponent schedule as shared-secret derivation. The small
generator is not incorrectly subjected to the peer-public-value input range;
the resulting `g_b` is still checked against Telegram's strict range.

## Boundaries and review triggers

The explicit validated-parameter entry point is a composition API, not a bypass
of safe-prime validation. The convenience entry point accepts an injected RNG
and `DhValidationCache`; callers remain responsible for the overall handshake
policy. No socket, implicit OS RNG, durable session store, PFS/SRP, Lab/FFI
surface, or live Test DC operation is added by this increment.

Revisit this decision if protocol vectors expose a different `retry_id` byte
order, if a server sends a handshake object outside the local bounds, or if the
state ownership/zeroization requirements change. Independent constant-time and
side-channel review remains a separate gate. Live Test DC requires
`STG_TEST_DC_ONLY=1` plus separate explicit approval; physical-device and release
verification remain separate.
