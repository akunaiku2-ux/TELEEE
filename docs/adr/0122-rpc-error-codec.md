# ADR 0122 — Bounded RPC error codec

Status: G1 bounded source checkpoint. Exact-head CI evidence must be recorded separately for the actual source head; this ADR does not inherit results from earlier increments.

## Context

The pinned schema declares `rpc_error#2144ca19 error_code:int error_message:string = RpcError`, and the master prompt requires the RPC error code, name, and numeric parameters to be available in typed form. The generated registry contains `rpc_error`, but `stg-wire` did not have a dedicated bounded codec or typed classifier. `future_salt#0949d9dc` is a different declaration and is used as a bare element of the `future_salts` vector; it must not be confused with a standalone RPC response constructor.

## Decision

Add `stg_wire::rpc`, a Sans-I/O module with:

- `RPC_ERROR_CONSTRUCTOR_ID` and bounded `encode_rpc_error`/`decode_rpc_error` functions using the existing 1 MiB MTProto message-body limit, TL string padding checks, and exact consumption;
- an owned-handle/borrowed-input `RpcError` value retaining the original `TlString` bytes, including non-UTF-8 data, with redacting `Debug` output;
- typed `RpcErrorKind` classification for `FLOOD_WAIT_<decimal>` and `<name>_MIGRATE_<decimal>`, with checked `u32` parsing;
- `Other` classification for unknown names, malformed suffixes, and numeric overflow without truncating or rejecting the original message bytes.

The codec does not add `rpc_error` to `CONSTRUCTOR_POLICIES`, does not allocate an outgoing top-level message, and does not change `decode_application_object`, `plan_nested_dispatch`, replay/ACK behavior, or `SessionOwner`. RPC response routing remains a separate caller/integration contract.

## Verification boundary

Deterministic tests beside the module cover round-trip, flood-wait and migration parameters, unknown names, non-UTF-8 bytes, wrong constructors, truncation, trailing bytes, oversize input, numeric overflow, redaction, and the `rpc_error`/`future_salt` constructor boundary. WASM rustfmt and `git diff --check` are static/editing checks only. No local native Rust build, Clippy, tests, Android cross-build, live Test DC, physical-device verification, tag, release, merge, G1 completion, or `core-wave1-ready` claim is made by this ADR. Required exact-head CI must be run and recorded separately.

## Remaining gates

RPC response registration and dispatch integration, constructor-by-constructor end-to-end coverage, replay/ACK integration, durable production storage/key management, `stg-net`, Lab/probe/core/FFI integration, deterministic mock-server coverage, and independently approved live/device/release gates remain open.
