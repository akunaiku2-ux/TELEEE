# ADR 0160 — Lab connection-status snapshot contract

Status: G1 source checkpoint. Exact-head CI and merge state are recorded in the
PR and Issue #9 coordination handoff. This is not a live Test DC, physical-device,
release, overall G1, or `core-wave1-ready` claim.

## Context

ADR-0146 and the UI handoff added `EngineSnapshot.dcId` and
`EngineSnapshot.clockSkewMs`, but CORE had no producer for those values or for
the connection substate required by BAB 8.4. The UI must continue to show an
honest unreported value rather than inventing a DC, skew, or ready state.

## Decision

Add a separate `stg_core::ConnectionStatus` snapshot and
`StgEngine::connection_status()` FFI operation. It contains:

- `dc_id: Option<i32>`: logical DC 1..=5, never a test/wire offset;
- `clock_skew_ms: Option<i64>`: server-minus-SNTP/local-reference offset in
  milliseconds, or `None` when no trusted observation exists;
- `substate`: `NotConnected`, `Handshaking`, `Initializing`, or `Ready`.

The initial value is `NotConnected` with both optional fields unset. Local
`Engine::initialize()` does not change it. A transport/session producer supplies
a validated snapshot through `Engine::update_connection_status`; the method does
not open a socket or authenticate that producer. Non-`NotConnected` snapshots
require the local engine to be `Ready`, and `Ready` requires a logical DC. A
disconnected snapshot cannot retain a DC or skew. Shutdown clears the snapshot.

The FFI record uses `Option<i32>`/`Option<i64>` and a UniFFI enum, so generated
bindings preserve unreported values instead of converting them to zero or a
false ready state. The UI owns mapping and store setters; no `app-android/**`
path is changed by this increment.

## Boundaries

This increment establishes the producer/consumer contract and deterministic
validation tests only. It does not implement a network producer, live handshake,
PFS/SRP integration, persistent session status, event delivery, or a physical
device/release gate. A future transport adapter must derive DC and skew from
validated connection/session state using the documented server-minus-reference
sign, not from UI strings or arbitrary input.
Live Test DC still requires `STG_TEST_DC_ONLY=1` plus separate explicit approval.
