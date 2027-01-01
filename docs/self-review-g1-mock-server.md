# Self-review BAB 28.10 — deterministic mock-server composition coverage

**Status: test-only implementation, ADR-0129, and this review were written before CI. Source head `ab74d242abb824ae84a4f4d6b438285f5301d9e8` has exact-head GitHub Actions SUCCESS for core, Android FFI, and Android APK; the documentation-only follow-up has no inherited CI claim. Not G1 complete, live-verified, physical-device verified, released, merged, or `core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## BAB 28.10.1 — scope and ownership review

Changed inputs for this increment:

- `rust/stg-wire/tests/mock_server.rs`: integration-only deterministic mock-server regression tests;
- `docs/adr/0129-deterministic-mock-server-coverage.md`: scope and verification boundary;
- this BAB 28.10 self-review.

No production Rust module, public API, dependency, lockfile, schema, workflow, generated registry, credential, live endpoint, or UI-owned source file is changed. The seven preserved local UI/docs worktree entries remain separate and unstaged. ADR-0127 and ADR-0128 are left to the PR #63 coordination lane; this increment uses ADR-0129 and does not edit existing ADR files.

## BAB 28.10.2 — correctness review

- The first test feeds an encrypted Intermediate frame one byte at a time, then decrypts it and calls the existing atomic `SessionOwner::receive_rpc_response` path. It checks the typed RPC error, registry consumption, request `Answered` state, and owner replay/ACK commit.
- The tamper test changes ciphertext after transport framing and requires `MessageKeyMismatch`; the fresh owner remains unobserved with no replay or ACK entries.
- The replay test drives 1,001 encrypted server records through the existing owner. It checks duplicate suppression for the latest ID and `ReplayTooOld` for the oldest ID while retaining the bounded collection.
- The wrapper test checks the existing over-limit gzip fixture, a container count above `MAX_CONTAINER_MESSAGES`, and an unknown constructor. Each failure occurs before clock observation, replay insertion, or ACK mutation.
- The tests use existing codecs and policies; they do not introduce a second implementation of MTProto, gzip, encryption, replay, or response correlation.

## BAB 28.10.3 — security and failure review

- The mock server uses a fixed test-only key and padding. It does not read credentials, use an OS RNG, open a socket, or contact a real DC. Keys remain test fixtures and are not represented as production key management.
- Tamper and malformed-wrapper failures are asserted before session state changes. No test weakens constant-time message-key verification, bounded allocation, constructor gates, replay limits, or dynamic application-object checks.
- No recursive wrapper dispatch, automatic retransmission, session replacement, authentication, storage, or network behavior is added. The tests do not claim application-handler execution or constructor-by-constructor end-to-end coverage.

## BAB 28.10.4 — verification and remaining gates

The complete test file, ADR-0129, and this review were written before triggering CI. WASM rustfmt and `git diff --check` are static/editing checks only, not native Rust compilation or test evidence.

For source head `ab74d242abb824ae84a4f4d6b438285f5301d9e8`, read-back confirms:

- `ci-core` run `53108008713` **SUCCESS**: deny/audit/dependency job `164455431254`, host fmt/clippy/tests job `164455431560`, and pure no_std job `164455431588`.
- `ci-android-ffi` run `53108008793` **SUCCESS**: Android arm64-v8a API 26 job `164455430798`.
- `ci-android-apk` run `53108008783` **SUCCESS**: Android arm64-v8a APK job `164455430630`.

Results from PR #62 or any earlier head are not inherited. The documentation-only `[skip ci]` follow-up does not claim CI for its own SHA.

No local native Rust build, Clippy, test, Android cross-build, live Test DC, physical-device verification, tag, release, merge, G1 completion, or `core-wave1-ready` claim is made. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. Reconnect/retry mock-server coverage, broader replay/ACK integration, recursive wrapper/application dispatch, constructor-by-constructor end-to-end coverage, durable production storage/key management, `stg-net`, Lab/probe/core/FFI integration, and independent live/device/release gates remain open. Any future PR merge requires a new explicit **Continue**.
