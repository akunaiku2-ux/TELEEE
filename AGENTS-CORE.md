# AGENT-CORE working rules

AGENT-CORE owns `rust/**`, `schemas/**`, `docs/contracts/**`, the core architecture/security documents, ADRs `0001`–`0099`, and the three core workflows. It does not touch `app-android/**` or AGENT-UI-owned files.

## Non-negotiable execution rules

1. **Write all first, verify in batch.** Complete a wave's code, manifests, tests, and documents, then perform the BAB 28 static review before one consolidated CI batch. Checkpoint commits contain `[skip ci]`.
2. **No local Rust compilation.** Never run `cargo build`, `cargo check`, `cargo test`, `rustc`, `cargo ndk`, or `uniffi-bindgen` in the sandbox. Compilation, lint, tests, audits, and Android cross-compilation belong to GitHub Actions.
3. **Fail closed.** Unknown TL constructors, invalid signatures/tags/hashes, unsupported format versions, invalid KDF parameters, and verification failures are typed errors. Never downgrade to plaintext or an unauthenticated mode.
4. **Bound every input.** Enforce allocation, depth, frame, channel, connection, archive, and decompression limits. Do not hold a lock across `.await`.
5. **Protect secrets.** No hard-coded credentials. Logs and events use an allowlist redactor. Secret types do not implement `Debug`, and temporary key material is zeroized.
6. **Use audited primitives.** Cryptography comes from reviewed crates; no handwritten AES, SHA, CSPRNG, or PQC primitive. No OpenSSL, third-party Telegram client, unmaintained `pqcrypto-*`, or full SurrealDB/BSL dependency.
7. **Android `arm64-v8a` only.** Release code targets `aarch64-linux-android`, minimum API 26, with 16 KiB ELF alignment verified in CI. Host Linux is only a CI verification environment, not a release target.
8. **Honest status.** A feature is complete only with a commit and CI/test evidence. Mark unrun live tests and physical-device checks as unverified. Never hide a stub or unsupported operation behind a success result.
9. **Git hygiene.** Conventional commits begin `[CORE]`; no AI co-author trailer. CI-authored commits use `github-actions[bot]` and `41898282+github-actions[bot]@users.noreply.github.com`. Never force-push `main` or move a published tag.
10. **Coordination.** Update `docs/core-progress.md` and the pinned Status Board at wave boundaries. Stop immediately before merging the active session's PR and ask the user to select **Continue**.

## Module review questions

Every module records its responsibility and exclusions, input/output ownership and size limits, crash recovery, network/server-error behavior, cancellation at each await, attacker-controlled-input defenses, and deterministic tests with injected time/randomness.
