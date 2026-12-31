# ADR 0121 — Nested dispatch verification matrix

Status: G1 verification increment. Exact-head CI evidence must be recorded separately for the actual source head; this ADR does not inherit results from PR #54 or earlier increments.

## Context

ADR-0120 defines the bounded two-phase nested wrapper planner and its callback boundary. Its initial tests cover the main wrapper paths, but three ordering and correlation properties were not pinned by a dedicated regression test: a malformed application object hidden behind `msg_copy`, an `rpc_result` nested directly in a container, and a handler failure after earlier callbacks have already run.

## Decision

Add deterministic tests beside `stg_wire::dispatch` without changing production code, public API, wrapper policy, replay behavior, `SessionOwner`, authentication, storage, or UI-owned files:

- `malformed_wrapper_sibling_prevents_every_callback` wraps an invalid application body in `msg_copy` and places it after a valid container sibling. Planning must fail before any application callback.
- `container_rpc_correlation_and_metadata_are_preserved` places a direct application object and an `rpc_result` in one container. The plan must retain inner message IDs/sequence numbers and the explicit `req_msg_id` correlation in deterministic order.
- `handler_error_stops_later_callbacks_without_rollback` uses a handler that fails on the second of three valid callbacks. The second callback is observed, the third is not invoked, and the error is returned as `NestedDispatchError::Handler`; earlier side effects are not described as transactional.

These tests clarify existing behavior; they do not add replay/duplicate suppression, ACK updates, application authorization, socket I/O, session-state mutation, or constructor-by-constructor end-to-end coverage.

## Verification boundary

The tests are written beside the implementation and the changed Rust source is parsed/formatted with WASM rustfmt as an editing aid. Static source review and `git diff --check` are local checks only. No local native Rust build, test, Clippy, Android cross-build, live Test DC, physical-device verification, tag, release, or merge is claimed by this ADR. Required exact-head CI must be run and recorded separately.

## Remaining gates

Replay/ACK integration, application/service constructor integration, durable production storage and key management, `stg-net`, Lab/probe/core/FFI integration, deterministic mock-server coverage, and independently approved live/device/release gates remain open.
