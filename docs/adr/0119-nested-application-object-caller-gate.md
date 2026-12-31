# ADR 0119 — Nested application Object caller gate

Status: G1 implementation increment. Exact-head CI evidence is tracked in Status Board #2; this ADR does not cache or inherit run results.

## Context

PR #50 validates the complete manual service wrappers before `SessionOwner` observes clock, replay, or ACK state. Its `rpc_result`, `msg_copy`, container, and gzip branches deliberately preserve nested application `Object` bytes as opaque. Treating that wrapper validation as application validation would skip constructor and schema checks, while recursively guessing wrapper semantics would cross the existing manual/API schema boundary.

## Decision

- Add `stg_wire::nested::decode_application_object`, a Sans-I/O caller gate for one complete incoming application `Object`.
- Reuse `stg-tl` generated constructor metadata and `Reader`; recursively validate nested generated objects and vectors, borrow the decoded value from the input, and require exact input consumption.
- Apply the existing 1 MiB MTProto message-body byte limit and a maximum recursive depth of 64. Unknown constructors, malformed fields, truncation, trailing bytes, excessive depth, and oversized input fail closed.
- Keep dynamic `Object` decoding restricted to incoming type constructors. Function constructors require an explicit caller-supplied generic/function contract through `Reader::read_value_with_generics`; they are not silently accepted as responses.
- Leave `validate_service_body` and `SessionOwner` behavior unchanged. A caller must extract each nested body from the manual wrapper and invoke this gate before application dispatch.

## Non-goals and remaining gates

This increment does not automatically recurse through manual `rpc_result`, `msg_copy`, `msg_container`, or gzip wrappers, does not dispatch application operations, and does not claim constructor-by-constructor end-to-end Issue #9 coverage. Wrapper-specific recursive dispatch, response/function policy, transport/session integration, durable production storage, `stg-net`, deterministic mock-server end-to-end coverage, live Test DC, physical-device verification, release, and G1 completion remain open.

## Verification boundary

The increment includes deterministic unit tests beside the implementation for nested objects, unknown nested constructors, truncation, trailing bytes, recursive depth, and oversized input. Function-constructor rejection is inherited from the existing dynamic `Object` decoder and is covered by static review, not by a profile-dependent fixture. Static review and `git diff --check` are the only local checks. No local native Rust build, test, Clippy, Android cross-build, live Test DC, physical-device verification, tag, release, merge, or `core-wave1-ready` claim is made by this ADR. Required exact-head CI must be run and recorded separately for the actual source head.
