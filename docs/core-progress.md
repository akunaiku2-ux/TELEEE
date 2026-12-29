# Core progress

Source of truth for AGENT-CORE. Update at every wave boundary and record the related pull request or issue in the pinned Status Board (#2).

Status vocabulary: `DRAFT` = written but not reviewed/compiled; `READY` = self-reviewed and pushed with `[skip ci]`; `CI PASSED` = required checks green; `RELEASED` = contract tag published after review. A local edit is never evidence of a passing build.

## Master Prompt

- `docs/prompts/PROMPT-AGENT-CORE.md`: 159,000 bytes, SHA-256 `aa782da61338c1bbc6022098fcad93f9e5d6ee9affa2e07f48ebdeb0b3234d57`.
- Checkpoint: `2d6cd46` `[skip ci]`; source copy matched byte-for-byte. `wc -l` reports 1998 because there is no final newline.

## G0 — Contract and toolchain foundation

**State: DRAFT — self-review and remote CI not complete.**

- Workspace draft lists 19 crates under `rust/`.
- Target is Android `arm64-v8a` only (`aarch64-linux-android`), Rust 1.89, minimum Android API 26, with 16 KiB ELF page alignment checks.
- The G0 draft now contains all 19 crate manifests/sources/tests, ADRs 0001–0020, contracts, required documents, three verification workflows, and a manual lockfile-bootstrap workflow. No local Rust compilation is permitted or performed.
- Pinned public protocol inputs are in `schemas/`; see `schemas/PROVENANCE.md` for source hashes and verification limits.
- Dependency decisions are drafted: SurrealKV 1.4.0 without default encryption, matching UniFFI 0.32.2, Rusqlite 0.43.0 bundled, and rustls ring + explicit webpki-roots. Android compatibility is not proven by registry metadata alone.
- GitHub Actions are pinned to full commit SHA values. CI contains host formatting/lint/tests, dependency/license checks, resolved-feature checks, Android cross-build, 16 KiB checks, and binding consistency. Live Test DC and physical-device checks remain explicit/manual gates.
- `Cargo.lock` from `16b5f50` (465 packages) described the previous rqbit 8.1.1 graph. The dependency repair checkpoint changes Tokio, leaky-bucket, and the rqbit Git revision, so that lockfile is not evidence for the new graph; a manual CI bootstrap must regenerate it before the next verification batch.
- The previous static lockfile review is historical only. The new graph must be checked for the full rqbit revision, Tokio 1.53.5, leaky-bucket 1.1.2, quick-xml 0.41.0, and the absence of `crypto-hash`, OpenSSL, native-TLS, and platform-verifier packages. AWS-LC remains an explicit Android/audit gate through rqbit SHA-1.
- Static BAB 28 review is recorded in `docs/self-review-g0.md`; it is not a substitute for CI.

## G1 — Protocol specification

Not started. Deliverables: complete TL serialization parser/generator with versioned schema, canonical encoding tests, MTProto 2.0 authorization-key derivation, SHA-1 RSA fingerprints, AES/CTR/IGE transport, session/container handling, and a documented clean-room provenance review.

## G2 — Client, storage, and synchronization

Not started. Deliverables: account/session isolation, reconnect and recovery state machine, SQLite metadata plus SurrealKV content trees, crash recovery, and deterministic synchronization tests.

## G3 — Android FFI

Not started. Deliverables: one UniFFI ABI generation path, Kotlin wrapper contract, cancellable calls, no leaked secrets in errors/logs, and Android `arm64-v8a` artifact checks.

## G4 — Product capabilities

Not started. Deliverables: chat/PQC Ghost Chat, multi-bot isolation, cloud-drive CDC/Time-Machine, bounded downloader, and Protocol Lab. Capability completion requires functional and security tests; live-service claims require live evidence.

## G5 — Hardening and handoff

Not started. Deliverables: fuzz targets, threat-model closure, license/dependency audit, reproducibility record, AGENT-UI handoff, and release checklist. `core-ready-v1.0.0` is forbidden until every G0–G5 gate is green and reviewed.

## Current verification queue

1. Dispatch `ci-bootstrap.yml` (workflow `ci-bootstrap-g0`) on this branch to regenerate `rust/Cargo.lock` for the dependency repair checkpoint. A push made with `GITHUB_TOKEN` may not trigger another workflow, so dispatch `ci-core` and `ci-android-ffi` explicitly on the same branch after the bootstrap commit.
2. Review host, supply-chain, no_std, Android, and binding results together; repair all classes of errors within the allowed repair budget without weakening tests or advisories.
3. Independently verify RSA fingerprints against primary documentation and a controlled Test DC exchange before live use (G1/live gate).
4. Record actual run IDs and update this file plus pinned Status Board #2; stop before merging and await the user's **Continue**.
