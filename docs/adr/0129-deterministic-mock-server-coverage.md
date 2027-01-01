# ADR 0129 — Deterministic mock-server composition coverage

Status: G1 bounded test-only source checkpoint. Source head `ab74d242abb824ae84a4f4d6b438285f5301d9e8` has exact-head GitHub Actions SUCCESS for core, Android FFI, and Android APK (run IDs below). The integration tests, this ADR, and BAB 28.10 were written before CI. A documentation-only follow-up uses `[skip ci]` and does not claim CI for its own SHA.

## Context

Issue #9 still requires deterministic mock-server coverage. The existing transport, record, replay, service-body, response-registry, and session primitives have separate tests, but their composition has not been exercised as a deterministic server-side exchange. This increment adds coverage without changing production behavior or claiming a socket, authentication, storage, or live-network implementation.

PR #63 coordinates the UI lane's ADR renumbering (`0125` to `0127`) and reserves its new ADR number `0128`. This CORE increment uses the still-free number `0129` and does not edit those UI-owned ADR files or references.

## Decision

Add `rust/stg-wire/tests/mock_server.rs` as an integration-test-only harness. It uses the existing public Sans-I/O APIs and a deterministic server-side helper that allocates server message IDs and encrypts records with a fixed test key and padding. The harness performs no socket, OS randomness, DNS, authentication handshake, storage, or live Test DC operation.

The tests compose the existing components as follows:

- An encrypted server `rpc_result` containing a bounded `rpc_error` is encoded as an Intermediate frame and fed to `Decoder` one byte at a time. After decryption, `SessionOwner::receive_rpc_response` commits the owner replay/ACK state, response registration consumption, and request `Answered` transition together.
- A ciphertext bit flip is rejected by `decrypt_record` with `MessageKeyMismatch` before any session owner state is observed or changed.
- A deterministic mock server produces 1,001 encrypted records. The latest record is a duplicate rather than a new dispatch, while the oldest retained replay ID is rejected as `ReplayTooOld`; the replay collection remains bounded.
- The over-32-MiB gzip fixture, a container declaring `MAX_CONTAINER_MESSAGES + 1` entries, and an unknown service constructor are rejected before clock, replay, or ACK state is committed.

## Boundaries

This is test coverage only. It does not add a production mock-server API, recursive container/gzip/`msg_copy` dispatch, application-handler integration, constructor-by-constructor end-to-end dispatch, reconnect/retry behavior, durable storage, key management, `stg-net`, Lab/probe/core/FFI integration, or live/device/release verification. Existing `SessionOwner`, response registry, request tracker, and wrapper semantics are unchanged.

## Verification boundary

WASM rustfmt and `git diff --check` are static editing checks only. No local native Rust build, Clippy, test, Android cross-build, live Test DC, physical-device verification, tag, release, merge, G1 completion, or `core-wave1-ready` claim is made by this ADR. Required exact-head core, Android FFI, and Android APK CI must be run and read back separately. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval; any future PR merge requires explicit **Continue**.

## Exact-head evidence

For source head `ab74d242abb824ae84a4f4d6b438285f5301d9e8`, read-back confirms `completed`/`success` for all three `workflow_dispatch` runs:

- `ci-core` run `53108008713`: deny/audit/dependency job `164455431254`, host fmt/clippy/tests job `164455431560`, and pure no_std job `164455431588` succeeded.
- `ci-android-ffi` run `53108008793`: Android arm64-v8a API 26 job `164455430798` succeeded.
- `ci-android-apk` run `53108008783`: Android arm64-v8a APK job `164455430630` succeeded.

The subsequent documentation-only `[skip ci]` commit has no inherited CI result. Live Test DC, physical-device verification, release, merge, and G1 completion remain separate gates.

## Remaining gates

Reconnect/retry mock-server scenarios, broader replay/ACK integration, recursive wrapper/application dispatch, constructor-by-constructor end-to-end coverage, durable production storage/key management, `stg-net`, Lab/probe/core/FFI integration, and independently approved live/device/release gates remain open.
