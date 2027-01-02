# Core progress

Source of truth for AGENT-CORE. Update at every wave boundary and record the related
pull request or issue in the pinned Status Board (#2).

Status vocabulary: `DRAFT` = written but not reviewed/compiled; `READY` = self-reviewed
source checkpoint, not a release claim; `CI PASSED` = required checks green on the exact
head; `RELEASED` = contract tag published after review. A local edit is never evidence
of a passing build. **This document does not cache mutable CI/tag results: Status Board
#2 is authoritative for the current SHA, Run IDs, and tag.** No live Test DC, physical
device, GitHub Release, or `core-ready-v1.0.0` claim is made here.

## Master Prompt and identity

- `docs/prompts/PROMPT-AGENT-CORE.md`: 159,000 bytes, SHA-256
  `aa782da61338c1bbc6022098fcad93f9e5d6ee9affa2e07f48ebdeb0b3234d57`;
  1,998 lines plus final newline. The prompt itself is not edited by this work.
- Brand `TELEEE`; Android applicationId `io.github.akunaiku2ux.teleee`; Rust `1.89.0`;
  local TL pin `237`; Android `arm64-v8a` / `aarch64-linux-android`, minimum API 26.
- ADR `0001`–`0031` are the current core decision set. ADR-0031 records the
  FakeTLS Sans-I/O transport checkpoint and its streaming ServerHello reader
  addendum; the original code head `ef3c67c…` is CI PASSED and the new increment's
  exact-head evidence is tracked separately; ADR-0028 records the
  merged Obfuscated2 transport checkpoint and its remaining MTProxy/FakeTLS/live
  gates; ADR-0029 records the separate pure-Rust DC wire-ID policy boundary;
  ADR-0023 records the G0/G3
  DoD boundary, the non-compliant historical tag, and the new contract-version rule;
  ADR-0024 records the separate manual MTProto object codec and its remaining gates;
  ADR-0026 records the Lab-only session-store semantics and its security boundary;
  ADR-0027 records the G1 FFI auth surface and its UI mapping.

## G0 — Research, ADR, contract, and scaffold

**Scope: G0 contract `0.3.0` source/coordination checkpoint. CI/tag completion is not
asserted by this file; read Status Board #2 for the exact-head batch and actual tag.**
The contract tag remains `core-contract-v0.3.0` at `a725dc8`; later coordination commits
do not move it. The user has run AGENT-UI. The core handoff is written in
`docs/contracts/ui-handoff-map.md`; UI acknowledgment is tracked in Issue #4/G4 and is
not invented by core. The current tracker state is recorded in Status Board #2.

- `docs/contracts/core-api-spec.md`, `uniffi-contract.md`, and `events-and-errors.md`
  define the actual Android surface, future BAB 32 operations, lifecycle/thread/
  cancellation/idempotency/resource ownership, events, stable error metadata, and
  redactor gates. The future catalog now has **124/124 operation rows marked `NI-`**.
- G1 FFI auth surface now exposes typed stubs for `start_phone_login`,
  `verify_login_code`, `submit_login_password`, and `start_qr_login` (ADR-0027).
  `LoginChallenge` is opaque and owned by the caller; `LoginOutcome` distinguishes
  `PasswordRequired` from `Authenticated { account_ref }`, and password login returns
  `Authenticated`. These are `NotImplemented(G1)` stubs, not live login. The older
  target-only `PhoneInput`/`CodeInput`/`SecretInput` shapes are retained only as
  historical contract notes. `inject_master_key(account, key)` remains an explicit
  `NI-G2` target, not a hidden onboarding implementation.
- `stg-core` retains network/PQC/storage causes and derives stable error categories;
  `stg-ffi` carries `FfiErrorInfo` on every error variant. `NotImplemented` carries
  `operation` and `target_wave`; generated Kotlin must expose `targetWave`. `operation`
  is not the target wave.
- The three **core** workflows have job timeouts; the temporary bootstrap workflow is
  removed. UI-owned `ci-android-apk.yml` and `release.yml` are recognized separately,
  not counted as core workflows. Android CI builds release storage, PQC, TLS, and the
  isolated downloader spike, executes host diagnostics, and checks bindings, ELF, size,
  and checksums. Both 16 KiB linker flags are explicit; LOAD alignment, GNU_RELRO end
  alignment, and `sha256sum -c` are gates. `.github/scripts/verify_g0_contract.py`
  makes the non-compiling contract/configuration audit a `ci-core` gate and now accepts
  the two explicitly UI-owned workflow files without weakening the three-core inventory.
- On PR #6 merge ref `0ef29cd…`, the old audit falsely rejected the five-file workflow
  directory; the patched audit passes that same tree in a non-compiling static check.
  This is a reproduced root cause, not a claim that PR #6 CI is green or that Issue #4
  is closed. Current exact-head results remain in Status Board #2.
- `docs/g0-research-matrix.md` answers every BAB 29 question with a confidence label,
  verification plan, and fail-closed fallback. Unknown server values remain unknown;
  no live Test DC or physical-device result is inferred from source or CI.
- Event bus, persistent outbox, listener API, and allowlist redactor remain
  `NotImplemented` for their later waves. No local Rust compilation is permitted or
  performed; compilation belongs to GHA with toolchain `1.89.0`.
- Workspace lists 19 crates under `rust/`; all 19 manifests/sources are inventoried.
  Pinned public protocol inputs and their limits are in `schemas/PROVENANCE.md`.
- Dependency decisions are drafted: SurrealKV 1.4.0 without default encryption,
  UniFFI 0.32.2, Rusqlite 0.43.0 bundled, and rustls ring + explicit webpki-roots.
  Registry metadata alone is not Android compatibility evidence.
- `Cargo.lock` historical bootstrap run `52623420302` produced 480 packages; the reviewed
  pins and vendored SurrealKV are checked by exact-head supply-chain CI, with results
  recorded in Status Board #2 rather than cached here.
- `docs/self-review-g0.md` contains the non-compiling static review and explicitly
  separates historical checkboxes from current evidence.

### Historical evidence — not current-head proof

On previous code head `f0ef1cf4a0e6074cf4ac559d5c78962871818a58`, core PR run
`52734511654` and Android PR run `52734511582` were reported successful. They are
kept only as historical evidence and do **not** verify a later checkpoint. Earlier
run IDs in the self-review are likewise historical. PR #6 is UI-owned and was not
modified by this core work; its checks are not a substitute for the core batch.

## G1 — Pure protocol and live Test DC

In progress, not complete. The parser/registry increment includes strict/pinned CRC32,
deterministic registry generation, profile roots, transitive closure, golden output,
and layer diffs. `stg-tl` has bounded primitive/vector/object codec work; `stg-wire`
has Sans-I/O Abridged/Intermediate/Padded Intermediate framing and a separate manual
MTProto codec for `rpc_result`, bare/boxed `message`, `msg_container`, `msg_copy`, and
`gzip_packed`. The manual schema is `schemas/mtproto-manual.tl`; it is not merged into
the pinned API registry because the API has a different `message` constructor. Bounded
gzip inflation, checksum/header/trailing validation, compressed-container validation,
and a bounded reordered-ID replay window are written with deterministic fixtures.

The local `stg-wire::service` module contains the 27-constructor policy table,
explicit/API outgoing seq_no allocation, client msg_id allocation, bounded service
vector and bad-message codecs, session-tagged ACK batching, and bad-salt/resend
planners. Code head `fcbf49d0b6f36d9d02014502024db2a0dca27f1f` has exact-head
`ci-core` `52836127434`, `ci-android-ffi` `52836131729`, and `ci-android-apk`
`52836135985`, all **SUCCESS**. These runs verify that code head, including the final
policy/test edits; the subsequent documentation-only `[skip ci]` checkpoint has no
new CI result inferred. The complete response/notification outgoing-owner and
session/integration table, authorization keys, PFS/SRP, encrypted transport, and
complete `stg-net`/`stg-lab`/`stg-probe` integration remain open. The remaining
record-layer, session, network, Lab/probe, service-message, and live Test DC work is
tracked in Issue #9. Live Test DC requires `STG_TEST_DC_ONLY=1` and explicit
authorization and remains unverified. No `core-wave1-ready` claim is made.

### G1 record-layer code checkpoint — 2026-12-29

- `stg-wire::record` implements MTProto 2.0 KDF, AES-256-IGE over audited AES block
  primitives, constant-time `msg_key` verification, opaque record bodies, injected
  CSPRNG/time, mandatory expected session validation, direction/length/padding
  checks, and bounded replay handling.
- The module is exported from `stg-wire`; direct pinned dependencies are `aes
  0.9.1`, `sha2 0.11.3`, `subtle 2.6.1`, and `zeroize 1.8.1`. No `SessionStore`
  redefinition or `app-android/**` change is included.
- Independent synthetic KDF/IGE/full-envelope fixtures and tests beside the
  implementation cover tamper, direction, session, length, padding, time, RNG,
  duplicate, and replay-outside-window cases. The initial fixture `msg_id`
  mismatch was corrected and both envelopes were independently decrypted again
  with Python/OpenSSL. ADR-0025 and `docs/self-review-g1-record-layer.md` contain
  the BAB 28 review, repair history, and final fixture provenance.
- **Exact code head `945d547cac545b87039b49a92efe4cbbad75525d` has CI PASSED:**
  `ci-core` run `52852508246` (host fmt/clippy/tests, supply-chain, and no_std),
  `ci-android-ffi` run `52852508183`, and `ci-android-apk` run `52852508222` are
  all **SUCCESS**. Earlier runs `52851202776` and `52852002248` are repair history,
  not final evidence. The following documentation-only `[skip ci]` checkpoint has
  no new CI result inferred for its SHA.
- At that record-layer checkpoint, Obfuscated2 and the later auth-key/PFS/SRP,
  session/network integration, and live Test DC gates were still open. Obfuscated2
  Sans-I/O has since been merged separately in PR #24. Live Test DC still requires
  `STG_TEST_DC_ONLY=1` and explicit authorization. No `core-wave1-ready`, release,
  physical-device, or G1–G5 completion claim is made.

### G1 Lab session-store merged checkpoint — 2026-12-31

- `stg_lab::LabSessionStore` implements the existing `SessionStore` trait with a
  bounded, in-memory Lab adapter. It stores opaque caller-encrypted bytes, supports
  owned load/replace/delete/clear, enforces the existing byte limit plus 64 Lab
  scopes, and redacts Debug output. ADR-0026 and `docs/self-review-g1-lab-session.md`
  record the semantics and the returned-`Vec` zeroization limitation.
- PR #16 merged the Lab-only adapter. This source checkpoint does not redefine the
  trait, implement encryption or persistence, expose native login, open sockets, or
  contact a Test DC. Its tests are deterministic. Exact-head and post-merge CI
  evidence is recorded in Status Board #2; no CI result is inferred for later
  documentation-only commits. At that checkpoint, Obfuscated2, auth-key/PFS/SRP,
  network integration, Lab/probe live operations, core/FFI login, and the full
  replay/ACK audit remain open. No `core-wave1-ready` or release claim is made.

### G1 FFI auth surface — merged checkpoint — 2026-12-31

- `stg-core` and `stg-ffi` now expose the four challenge-based auth operations
  requested in Issue #9 comment `8238641814`: `start_phone_login`,
  `verify_login_code`, `submit_login_password`, and `start_qr_login`.
- `LoginChallenge`, `LoginOutcome`, `Authenticated`, and `QrChallenge` are mapped
  through core/FFI types with redacted Debug output. Sensitive inputs are wrapped in
  `Zeroizing<String>` at the FFI boundary. Every operation currently returns
  `NotImplemented { operation, target_wave = "G1" }` with stable `FfiErrorInfo`;
  no socket, state transition, fake session, or live login is implemented.
- ADR-0027, `docs/self-review-g1-ffi-auth.md`, and the contract/handoff updates record
  the deliberate reconciliation with older target-only auth types. PR #18 merged the
  FFI auth surface into main at code head `3bf69a4434295a04f3c2b3faf925ae984d3761eb`
  and merge commit `483de64e9b6015698703d7085454b5f94732c680`. Exact-head and
  post-merge CI evidence is recorded in Status Board #2; no CI result is inferred for
  later documentation-only commits.
- UI wiring is a separate UI-owned batch (PR #19); this CORE checkpoint contains no
  `app-android/**` changes. At that checkpoint, Obfuscated2, auth-key/PFS/SRP, real
  session/network integration, Lab/probe live operations, deterministic mock-server
  coverage, and the full replay/ACK audit remain open. No `core-wave1-ready`, release,
  physical-device, or live Test DC claim is made.

### G1 Obfuscated2 Sans-I/O checkpoint — 2026-12-29

- `stg-wire::obfuscated2` implements 64-byte handshake headers, independent
  AES-256-CTR directional streams, injected CSPRNG, empty or exactly parsed
  16-byte MTProxy secret handling, zeroization, deterministic vectors, and typed
  fail-closed errors without Telegram/gotd wrappers or socket I/O.
- PR #24 is **MERGED** at `1e476fdf206699c36d72876961e4be62c70ebeee`. Exact code
  head `5463dd97d7d27a23fb287617335cb909577e09e0` has CI PASSED: `ci-core` run
  `52934580070`, `ci-android-ffi` run `52934580066`, and `ci-android-apk` run
  `52934580050` are all **SUCCESS**. Documentation head `2b70805` was separately
  verified by `workflow_dispatch` runs `52939765278`, `52939765222`, and
  `52939765511`; post-merge `main` runs `52940745035`, `52940744987`, and
  `52940744994` are also **SUCCESS**. Runs on `8e2acd7` and `1dfe25b` are repair
  history, not final evidence.
- Socket I/O, MTProxy link parsing, FakeTLS/`ee`, authorization-key/PFS/SRP,
  session/network integration, and live Test DC verification remain outside the
  original Obfuscated2 increment. No `core-wave1-ready` or release claim is made.

### G1 DC wire-ID policy checkpoint — 2026-12-29

- `stg-net::dc::DcWireId` provides a separate signed, nonzero signed-16-bit wire
  representation and explicit `mtproxy_media_only` and
  `plain_obfuscated_handshake` transformations, with typed invalid/overflow errors
  and deterministic boundary tests. Existing `DcId` logical/account behavior is
  preserved through the shared `TEST_DC_OFFSET` constant.
- ADR-0029 and `docs/self-review-g1-dc-wire-id.md` record the gotd source paths and
  the deliberate exclusion of CDN candidate selection, sockets, auth-key/PFS/SRP,
  session/network integration, and live Test DC. PR #26 is this policy checkpoint;
  its current state, exact-head CI evidence, and repair history are tracked in
  PR #26 and Status Board #2. No local Rust compilation, merge, or live verification
  is claimed by this file.

### G1 MTProxy link/FakeTLS primitive checkpoint — 2026-12-29

- `stg-wire::mtproxy` adds bounded raw/encoded secret and reference share-link
  parsing with zeroizing key storage, redacted debug output, and typed failure.
- `stg-wire::faketls` adds bounded TLS records and Sans-I/O ClientRandom timestamp
  and ServerHello HMAC verification; it does not generate a browser ClientHello,
  perform a socket handshake, or nest Obfuscated2.
- ADR-0030, `docs/mtproxy-faketls-vectors.md`, and
  `docs/self-review-g1-mtproxy-faketls.md` record the gotd/tdesktop distinction,
  independent synthetic fixtures, self-review, and remaining exclusions. A Python
  independent static model passed; no local Rust compilation was performed.
- **Code head `01cbfa2869b139c62928df4ea098c32e60486278` has CI PASSED:**
  `ci-core` run `52955362609` (host fmt/clippy/tests, supply-chain, and no_std),
  `ci-android-ffi` run `52955362615`, and `ci-android-apk` run `52955362638` are
  all **SUCCESS**. Earlier `d57755f`/`c53c694` runs are repair history. The
  following documentation-only `[skip ci]` checkpoint has no new CI result inferred
  for its SHA; final documentation-head evidence is tracked in PR #28/Status Board #2.
- No live Test DC, physical-device, release, G1-completion, or `core-wave1-ready`
  claim is made. Any future live probe still requires `STG_TEST_DC_ONLY=1` plus
  explicit authorization.

### G1 FakeTLS Sans-I/O transport checkpoint — 2026-12-29

- `stg-wire::faketls_transport` now contains a minimal reference ClientHello
  generator, incremental FakeTLS payload records, nested Obfuscated2 handshake,
  parsed-secret adapters, bounded buffering, redacted state, and fail-closed
  transport errors. It performs no socket, DNS, MTProto auth-key, session, or
  live Test DC operation.
- The minimal profile is not gotd's full uTLS Chrome fingerprint. Browser-
  compatible production ClientHello, streaming socket handshake, `stg-net`/Lab/
  probe integration, auth-key/PFS/SRP, replay/ACK integration, physical-device,
  and live verification remain open.
- ADR-0031, `docs/self-review-g1-mtproxy-faketls-transport.md`, and the updated
  vector document record the source review and independent Python/OpenSSL model
  checks. Code head `ef3c67c5a7cd146585cfdd75854102f6a2f20b99` has CI PASSED:
  `ci-core` run `52960557243` (host `163972125774`, supply-chain `163972126112`,
  no_std `163972126129`), `ci-android-ffi` run `52960559984` (job
  `163972135823`), and `ci-android-apk` run `52960563095` (job `163972146143`)
  are all **SUCCESS**. Initial head `4795644…` core run `52960105969` was a
  test-offset repair; its FFI/APK runs were successful. The following
  documentation-only `[skip ci]` checkpoint has no new CI result inferred for its
  SHA; final documentation-head evidence is tracked in PR #31/Status Board #2.
- No merge, live result, release, G1-completion, or `core-wave1-ready` claim is
  made by this checkpoint. APK annotations include UI-owned lint warnings despite
  the successful aggregate job; they are recorded as a caveat, not clean evidence.

### G1 FakeTLS streaming ServerHello reassembly checkpoint — 2026-12-29

- `FakeTlsServerHelloReader` now reassembles bounded ServerHello packets across
  arbitrary record fragmentation. `feed` returns a consumed count relative to its
  input and leaves a suffix after the complete packet unconsumed; `next_packet`
  returns the complete packet or `false` while more input is required.
- The reader mirrors the existing ServerHello record structure, uses checked
  arithmetic and `MAX_SERVER_HELLO_PACKET_BYTES`, zeroizes internal temporary
  state, and poisons after structural, bound, arithmetic, or allocation errors.
  HMAC verification remains in `FakeTlsHandshake::complete`; no socket, DNS,
  browser profile, auth-key/PFS/SRP, session, or live Test DC operation is added.
- Source tests cover one-byte fragments, a partial prefix plus coalesced chunk,
  suffix preservation, invalid initial records, and poisoning. ADR-0031 has an
  addendum, `docs/self-review-g1-faketls-server-hello-stream.md` records the BAB
  28 static review, and `docs/mtproxy-faketls-vectors.md` records the independent
  Python model. Formatter WASM and `git diff --check` are static checks only.
- Exact-head remote CI on `80f31f6561c654d04ebd90dcc990764f44228199` is
  **SUCCESS**: `ci-core` `52973537523` (host `164015090550`, supply-chain
  `164015090874`, no_std `164015090950`), `ci-android-ffi` `52973541273` (job
  `164015101528`), and `ci-android-apk` `52973544958` (job `164015123802`).
  The APK annotation caveat (`failure`-level `CI-EVIDENCE` despite aggregate
  SUCCESS) is retained for review. PR #33 was merged at `557140cec4df1c634f78515ebe17285685109e48`;
  post-merge core/FFI runs were SUCCESS and the earlier APK run was CANCELLED after
  external PR #32 advanced `main`. Later `main` FFI/APK runs were SUCCESS; no exact-head
  core run is inferred. Live Test DC, physical-device, release, G1 completion, and
  `core-wave1-ready` remain open.

### G1 server msg_id/time policy checkpoint — 2026-12-29

- `stg-wire::message_id` now provides explicit server yield types (`01` server
  response and `11` from-server), creation-time decoding at nanosecond precision,
  a monotonic server allocator with injected time/jitter, and `ServerTime` with
  explicit seed/observation/reset semantics. Yield `2`, client IDs used as server
  IDs, invalid times, overflow, and outside-window messages fail closed.
- `ServerTime` starts uninitialized unless an explicit seed is supplied. The first
  verified server-message observation replaces the seed; later observations only
  raise the offset by more than 100 µs. Reset is explicit and does not reset a
  session or perform a resend. The existing client allocator in `service.rs` is
  unchanged.
- `record::validate_received_record` now delegates server ID/time validation to
  the shared module before the existing `ReplayTracker`; duplicate handling and
  parity-based ACK behavior remain intact. No constructor-specific `seq_no`, ACK
  batching, or retransmit planner was redefined.
- ADR-0032 and `docs/self-review-g1-message-id-server-time.md` contain the BAB 28
  static review. Deterministic tests cover gotd vectors, monotonic/clock-regression
  fallback, second-boundary crossing, bootstrap/threshold/reset behavior, invalid
  types/times, and inclusive `[-300s,+30s]` boundaries. An independent Python model
  and WASM formatting passed; these are not Rust test or live-verification claims.
- **Exact code head `281fefeead17738a2e90b0b4cb27b4613d3cb5d3` has CI PASSED:**
  `ci-core` `52977304652` (host `164027652238`, supply-chain `164027652218`, no_std
  `164027651953`), `ci-android-ffi` `52977304634` (job `164027650202`), and
  `ci-android-apk` `52977304564` (job `164027652726`) are all **SUCCESS**. The APK
  annotation caveat (`failure`-level `CI-EVIDENCE` plus Node.js warnings despite
  aggregate SUCCESS) is retained. The following documentation-only `[skip ci]`
  checkpoint does not infer a result for its SHA; final documentation-head evidence
  is tracked in PR #35/Status Board #2. No merge, live Test DC, physical-device,
  release, G1 completion, or `core-wave1-ready` claim is made by this checkpoint.
  Session/socket/DNS/auth-key/PFS/SRP, Lab/probe/core/FFI integration, deterministic
  end-to-end mock/replay/ACK coverage, and live gates remain open. Live Test DC
  requires `STG_TEST_DC_ONLY=1` plus explicit approval.

### G1 Sans-I/O session owner checkpoint — 2026-12-29

- `stg-wire::session::SessionOwner` kini mengkomposisikan allocator client/server,
  `ServerTime`, `OutgoingSeqNo`, `ReplayTracker`, dan `AckBatcher` sebagai state satu
  sesi Sans-I/O. Outgoing client memakai synchronized server time sesuai default gotd;
  alokasi `msg_id` + `seq_no` di-commit atomik pada counter owner. Server allocator hanya
  untuk deterministic mock/server-side tests.
- Receive owner memvalidasi metadata sebelum observasi clock, mengikuti urutan gotd
  (observe time → window → replay → ACK), dan mempertahankan ACK duplikat serta exception
  constructor. New nanodetik validator/record API mencegah truncation fraksi `server_now`;
  API detik lama tetap tersedia.
- Test deterministik mencakup bootstrap verified record, atomic failure, replay window,
  reordered ID, duplicate ACK repair, service ACK exceptions, unknown/unverified
  constructor, dan threshold ACK. ADR-0033 dan `docs/self-review-g1-session-owner.md`
  berisi keputusan serta BAB 28 static review. Formatter WASM dan `git diff --check`
  hanya static checks; tidak ada local Rust build/test atau live verification.
- Repair code head `cf47ce549c5eed061dfdd85527a2484735f2fc60` mempunyai batch exact-head
  **SUCCESS**: core `52980686891`, FFI `52980690266`, APK `52980759993` (caveat annotation
  `CI-EVIDENCE` tetap dicatat). Batch awal core gagal karena tiga defect compile; dua run
  APK dispatch/cancel tidak dipakai sebagai evidence. Checkpoint dokumentasi-only berikutnya
  tidak mewarisi hasil tersebut untuk SHA-nya; evidence head dokumentasi final dicatat di
  PR #36/Status Board #2. Browser/socket/DNS transport,
  auth-key/PFS/SRP, retransmit dan reconciliasi end-to-end, end-to-end mock/body dispatch,
  Lab/probe/core/FFI integration, physical-device/release, dan live Test DC tetap terbuka.
  Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus explicit approval. Merge aktif-session
  memerlukan explicit **Continue**.

### G1 bad-message recovery and explicit session replacement — source checkpoint

- PR #36 telah **MERGED** di `0fdc9ebdf30c7cca8ae5cffc2713eaf4444b9602`. Post-merge
  `main` CI **SUCCESS**: core `53012178163` (host `164144460031`, supply-chain
  `164144459740`, no_std `164144460127`), FFI `53012178389` (job `164144459790`),
  APK `53012178142` (job `164144459383`; annotation `CI-EVIDENCE` caveat tetap dicatat).
- Increment recovery berikutnya mengoreksi code 17 dari mapping resend menjadi
  `SynchronizeTimeAndNewSession`, sesuai master prompt maupun gotd
  `handle_bad_msg.go`/`session.go`: clock harus memakai notification's own server
  `msg_id`, sesi lama diganti, dan pending request perlu direconciliasi oleh caller.
  Code 17 tidak mendapatkan `ResendBudget`.
- `SessionOwner::replace_with_new_session` menambahkan boundary eksplisit dengan
  reconciliasi caller, session ID nonzero/beda, konstruksi atomic, dan preservasi
  konfigurasi ACK. Helper code-17 juga me-reset clock dari notification server
  `msg_id` pada clone sebelum replacement; semua error meninggalkan owner lama utuh.
  Test deterministik mencakup atomic failure, clock correction, fresh allocation,
  serta threshold ACK custom. Ini bukan resend otomatis atau reconciliasi end-to-end.
- Code recovery head `83468b47c0a278896e43e6c654ed9aea78c4f0a9` mempunyai batch exact-head
  **SUCCESS**: core `53013005308` (host `164147281089`, supply-chain `164147281746`,
  no_std `164147281429`), FFI `53013005331` (job `164147266727`), APK `53013005304`
  (job `164147272910`; caveat annotation `CI-EVIDENCE` tetap dicatat). Checkpoint
  dokumentasi-only berikutnya tidak mewarisi hasil tersebut untuk SHA-nya; evidence
  head dokumentasi final dicatat di PR/Status Board. ADR-0033 addendum dan BAB 28.6
  mencatat review serta batas scope. Browser/socket/DNS, auth-key/PFS/SRP, body dispatch,
  transport/session integration, Lab/probe/core/FFI, physical-device/release, dan live
  Test DC tetap terbuka. Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus separate
  explicit approval.

### G1 request lifecycle and bounded retry — source checkpoint

- ADR-0034 menambahkan `stg_wire::request::RequestTracker`: status `Queued`, `Sent`,
  `Acked`, `Answered`, `Cancelled`, dan `Failed`, batas 1.024 record, serta budget
  send attempt yang disuplai caller. Tracker menyimpan metadata, bukan body atau secret.
- Request non-idempoten wajib menyimpan `random_id` sebelum pengiriman; varian write
  `SendMessage`, `SendMedia`, dan `ForwardMessages` eksplisit. RNG dapat disuntikkan
  melalui `RandomSource`. Request idempoten dapat di-authorize retry tanpa lookup,
  sedangkan non-idempoten memerlukan `confirm_random_id_reconciliation` dengan observed
  ID dan outcome `Found`/`NotFound` setelah caller melakukan reconciliasi server. `Found`
  melarang blind retransmission; setiap attempt retry memerlukan outcome baru. `Debug`
  meredact `random_id`.
- `mark_sent` hanya mencatat pengiriman yang sudah dilakukan caller dan memeriksa random
  ID yang sama. Retry dari `Sent`/`Acked` memerlukan authorization satu-use dan `msg_id`
  client yang lebih baru dalam sesi yang sama; alokasi `seq_no` dan monotonicitas global
  tetap milik `SessionOwner`. `pending_requests` memberi bounded view untuk reconciliasi
  disconnect, dan `purge_terminal` hanya melepaskan record terminal secara eksplisit.
  Tidak ada socket, resend otomatis, reset, disconnect, atau migrasi session implisit.
  Request lintas sesi harus direkonsiliasi dan di-enqueue ulang secara eksplisit oleh
  caller. Body dan persistensi pending request tetap di luar tracker.
- Test deterministik mencakup lifecycle, fresh ID, budget, stable/mismatch random ID,
  outcome reconciliasi, retry dari ACK, duplicate detection, invalid transitions,
  cancellation, RNG failure, dan kapasitas. Source di-parse
  dan diformat dengan WASM rustfmt; tidak ada local Cargo/Rustc build/test. Code head
  `c57fa92164708732b86891aa25e9dcbe65075251` memiliki exact-head **SUCCESS**: core run
  `53017568000`, FFI run `53017567979`, APK run `53017567938` (APK retaining the
  `CI-EVIDENCE` caveat). Head dokumentasi-only diverifikasi terpisah dan dicatat di
  PR #41/Status Board; hasil tidak diwariskan lintas head. Tidak ada live Test DC,
  physical-device, release, G1 completion, atau `core-wave1-ready` claim. Live Test DC
  memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval.

### G1 bounded disconnect reconciliation planner — source checkpoint

- ADR-0035 menambahkan `stg_wire::reconcile::plan_disconnect` sebagai planner Sans-I/O read-only atas `RequestTracker`. Plan mempertahankan urutan pending request, membatasi alokasi/action dengan `max_actions`, dan melaporkan `remaining_pending`/`truncated`; session ID harus nonzero dan cocok dengan tracker.
- Action caller-owned adalah `SendInitial`, `ResendRequired`, `ReconcileRandomId`, `HoldForAnswer`, dan `RetryExhausted`. Request idempoten dengan budget tersisa dapat direncanakan untuk resend, sedangkan request non-idempoten tanpa outcome selalu meminta lookup `random_id` terlebih dahulu—bahkan saat budget habis. `Found` menghasilkan hold untuk answer; hanya `NotFound` dengan budget tersisa yang menghasilkan resend dengan stable `random_id` yang sama.
- Planner tidak memanggil `authorize_retry`, melakukan lookup, mengalokasikan header, mengirim packet, mereset/migrasi session, menyimpan body, atau melakukan durable recovery. Caller tetap harus menggunakan authorization satu-use, fresh `msg_id`/`seq_no` dari session owner, send aktual, dan `mark_sent`. Terminal records tidak menghasilkan action; tidak ada global receipt monotonicity.
- Test deterministik ditulis untuk initial send, plan tanpa authorization implisit, stable/mismatch random ID, `Found`/`NotFound`, budget habis tetapi unreconciled write, `Acked`, `WriteOperation::Other`, terminal records, session/bound validation, truncation, dan redaction. Formatter WASM dan `git diff --check` hanya static checks; tidak ada local Cargo/Rustc build/test.
- Source head `73e1fc9942255eed797685accaf424d743e9f3ef` memiliki exact-head **SUCCESS**: core run `53025070448` (host `164187427825`, no_std `164187427418`, deny/audit `164187427960`), FFI run `53025070470` (job `164187428164`), dan APK run `53025070415` (job `164187426222`; annotation `CI-EVIDENCE run=53025070415 test=success lint=success asmDebug=success asmRelease=success` serta warning UI/Node.js tetap dicatat). Head dokumentasi-only diverifikasi terpisah dan dicatat di PR #44/Status Board #2; hasil tidak diwariskan lintas head.
- Audit terbuka sebelumnya—tanggal ADR-0034, same-outcome reconciliation, pemetaan operasi/`Other`, batas `SessionOwner::seq_no`, durable-storage boundaries, dan ambiguous errors—tidak ditutup oleh planner. Browser/socket/DNS, auth-key/PFS/SRP, constructor-specific seq_no/ACK/bad-message end-to-end, `stg-store-api` session traits, `stg-net` paths, Lab/probe/core/FFI surfaces, deterministic mock-server end-to-end, physical-device/release gates, dan live Test DC tetap terbuka. Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval. Tidak ada merge, G1 completion, release, atau `core-wave1-ready` claim.

### G1 pending-request storage contract — source checkpoint

- ADR-0036 menambahkan `PendingRequestStore` ke `stg-store-api` untuk opaque caller-encrypted pending-request/body bytes. Key lengkap adalah `AccountScope + session_id + request_id`, sehingga request ID yang sama di sesi pengganti tidak collision. Record memakai optimistic version; create/CAS/delete membedakan `NotFound` dan stale-writer `Conflict`. Listing berbatas 256 entry memakai urutan deterministic dan cursor eksklusif untuk recovery seluruh pending request.
- `LabPendingRequestStore` mengimplementasikan kontrak dengan process-memory `Mutex`, kapasitas 64 record, owned copies, bounded 1 MiB values, dan `Zeroizing` untuk buffer yang disimpan. Ini adalah adapter Lab deterministik, **bukan durable production storage atau encryption vault**; durability, encryption at rest, dan integrasi production tetap terbuka.
- Test deterministik ditulis untuk scope/session isolation, duplicate create, stale CAS/delete, missing key, invalid key/version, batas byte/kapasitas, clear, redaction `Debug`, serta pagination deterministic, cursor eksklusif/akhir, dan validasi limit/page. Formatter WASM dan `git diff --check` hanya static checks; tidak ada local Cargo/Rustc build/test. Source head `92a88d0dd43d1be2b18008f229d0a88b1d78533e` memiliki exact-head **SUCCESS**: core `53031520941` (host `164208867345`, no_std `164208866698`, deny/audit `164208867163`), FFI `53031519107` (job `164208858869`), dan APK `53031519155` (job `164208993436`; annotation `CI-EVIDENCE` serta warning UI/Node.js tetap dicatat). Head dokumentasi-only diverifikasi terpisah di PR #47/Status Board #2; hasil tidak diwariskan lintas head.
- Increment ini tidak menutup acceptance gate durable pending-request/body storage Issue #9, constructor-specific end-to-end, `stg-net`, Lab/probe/core/FFI integration, deterministic mock-server, physical-device/release, atau live Test DC. Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval. Tidak ada merge, G1 completion, release, atau `core-wave1-ready` claim.

## G2 — Storage, PQC, cloud drive, and synchronization

In progress as scaffold/primitives only; not complete. Account/session isolation,
encrypted adapters, CDC/Time-Machine, backup/scanner/thumbnails/notes/cache/config,
signed sync, stream handles, and real HTTP/torrent transfer remain deliverables.
Existing storage/PQC/TLS diagnostics and bounded primitives are not production
implementations. No `core-wave2-ready` claim is made.

## G3 — Chat, Ghost Chat, bridge, and core/FFI completion

Not complete. Chat and Ghost Chat remain typed `NI-G3` targets; `stg-core` and
`stg-ffi` must reach the BAB 26 final DoD with zero `NotImplemented` at this wave.
The current lifecycle/diagnostic FFI surface is a G0 scaffold, not completion of G3.
No `core-wave3-ready` claim is made.

## G4 — Integration with AGENT-UI

Not complete as an overall wave. `docs/contracts/ui-handoff-map.md` is the core side of
the handoff: actual FFI methods, error metadata, auth challenge mapping, domain aliases,
and the operations that need UI derivation or a new handoff issue. Issues #4 and #8 are
closed in the tracker; their closure does not by itself claim physical-device verification
or completion of later auth/session work. PR #6 is historical UI scaffold evidence.
Current UI auth wiring is tracked separately in PR #19; this document does not infer its
CI result or include UI-owned changes.

## G5 — Audit, hardening, and release

Not complete. Fuzzing, threat-model closure, independent PQC/dependency review,
physical-device and R8/JNA verification, security documentation, and release checklist
remain. `core-ready-v1.0.0` is forbidden until every G0–G5 gate is green and reviewed.

## G0 verification and tag queue

1. Write all core changes and tests first, self-review, then run **one consolidated
   CI batch** on the resulting exact head. Checkpoint commits use `[skip ci]`; no local
   Rust build/check/test/rustc/cargo-ndk/uniffi-bindgen is allowed.
2. Status Board #2 must record the final full SHA, core host/supply-chain/no_std jobs,
   Android job, binding/metadata/checksum results, and actual conclusions. A green run
   for another SHA is not evidence for this head.
3. Historical `core-contract-v0.1.0` at `7fcc9eb` was published prematurely and its
   target contains a forbidden AI co-author trailer. Do not use or move it. Tag
   `core-contract-v0.2.0` is a historical candidate, not the 0.3.0 migration baseline.
   `core-contract-v0.3.0` is already published at `a725dc8` after the prior exact-head
   gates; do not move it. The Master Prompt's BAB 22 name `core-contract-v0.1.0` is
   reconciled by ADR-0023 as a documented naming deviation. Later non-contract
   coordination commits do not require moving that tag; Status Board #2 records the
   current exact-head CI and any subsequent contract decision.
4. Any handoff issue remains open until explicit UI mapping evidence exists. Live Test
   DC and physical-device verification remain separate G1/release gates and are not hidden
   by CI success. Stop before merging the active session PR and ask the user to choose
   **Continue**.

## Current Core coordination checkpoint

- PR #18 merged the G1 FFI auth surface. Its code head is
  `3bf69a4434295a04f3c2b3faf925ae984d3761eb` and its merge commit on main is
  `483de64e9b6015698703d7085454b5f94732c680`. PR #7 is also merged. Exact-head and
  post-merge CI evidence is recorded in Status Board #2; this document does not cache
  mutable run results.
- The four FFI auth operations remain honest `NotImplemented(G1)` stubs. No live login,
  session/network integration, or G1 completion is claimed.
- PR #19 is the separate UI-owned auth-wiring batch. Its branch and CI state are recorded
  in Status Board #2; this checkpoint makes no `app-android/**` changes and does not treat
  UI CI as CORE evidence.
- Issue #9 remains **OPEN** for the remaining G1 record-layer, session, network, Lab/probe,
  deterministic-test, and live Test DC work. Issues #4 and #8 are closed.
- This documentation-only checkpoint uses `[skip ci]`; no new CI result is claimed for its
  SHA. Status Board #2 is authoritative for the current documentation SHA and any run
  results.
- PR #31 was externally **MERGED** at `003ab484b13641af5f6e36a2c2be229248d99ea9`
  (head `ca06f33…`); this checkpoint does not claim an agent-performed merge.
  Its code/documentation-head batches and the post-merge `main` batch were SUCCESS:
  core `52962662267`, FFI `52962662385`, and APK `52962662355` on the merge commit.
  PR #33 contains the streaming ServerHello reader increment and was **MERGED** at
  `557140cec4df1c634f78515ebe17285685109e48` after explicit **Continue**. Its
  exact-head CI is recorded above; post-merge core/FFI were SUCCESS, the earlier APK
  run was CANCELLED after external PR #32 advanced `main`, and later main FFI/APK
  runs were SUCCESS. No exact-head core result is inferred for that later SHA.
- Workspace recovery fast-forwarded local HEAD to the current `main` `809ed3dab1a7e0c9874cb9561e565dd7cf628ef1`
  after backing up the seven pre-existing UI/docs worktree entries to
  `/tmp/teleee-ui-preserve-after-pr32.K5xwk7`; remote-only files were restored and
  local edits were hash-checked. The overlapping `docs/ui-progress.md` was not
  overwritten. This recovery is not a new CORE source commit.
- Live Test DC was not run and requires `STG_TEST_DC_ONLY=1` plus explicit authorization.
  Physical-device, R8/JNA release, GitHub Release, `core-wave1-ready`, and
  `core-ready-v1.0.0` claims remain unverified.

## G1 service-body validation / atomic receive checkpoint — 2026-12-29

- Increment service-body pada branch ini menambahkan `rust/stg-wire/src/service_body.rs` dan
  menghubungkannya ke `SessionOwner::receive_service_record`. Validator mencakup seluruh 27
  constructor dalam `CONSTRUCTOR_POLICIES`, pemeriksaan constructor/length/field/trailing bytes,
  batas vector, dan reuse codec MTProto untuk container/gzip. Nested application `Object` tetap
  gate dispatch caller; ini bukan klaim constructor-by-constructor end-to-end. PR #47 storage
  telah di-merge eksternal pada `646d56bc84ca2752f4e8ec4c4df53701d4767170`; merge itu tidak
  dianggap sebagai merge increment service-body ini.
- Receive sekarang menjalankan clock/window/replay/ACK pada clone `ServerTime`, `ReplayTracker`,
  dan `AckBatcher`, lalu commit hanya setelah semua sukses. Behavior error yang sebelumnya dapat
  menyimpan observasi clock diganti dengan atomic failure; urutan sukses dan kebijakan replay/time
  tidak ditulis ulang. ADR-0033 addendum dan BAB 28.7 (`docs/self-review-g1-service-body.md`)
  mencatat perubahan serta batas scope.
- Test deterministik ditambahkan untuk body service valid/malformed, constructor mismatch,
  trailing data, vector/future-salt, container/gzip, retry ID setelah body gagal, dan replay
  `TooOld` tanpa partial state. Audit tambahan mencakup `msgs_all_info`, respons tanpa field,
  dan `rpc_result` wrapper ID dengan nested object tetap opaque. Test service lama memakai body
  sesuai skema.
- Formatter WASM dan `git diff --check` hanya static evidence. Tidak ada local native Rust
  build/test, live Test DC, physical-device verification, tag, release, merge, G1-completion,
  atau `core-wave1-ready` claim. Code head `d548b45bd86cc69a9c99513e75b8046f6c81eea1` telah
  mempunyai exact-head **SUCCESS** (core `53035456293`, FFI `53035456451`, APK `53035456217`).
  Code head audit `1cecc953c5b8b1063e1361a4509a3e2d1628f4b7` juga mempunyai exact-head
  **SUCCESS** (core `53036632850`, FFI `53036632746`, APK `53036632590`); hasil tidak
  diwariskan lintas SHA. Hasil checkpoint dokumentasi-only dicatat terpisah di PR follow-up/
  Status Board #2.
- Masih terbuka: durable production pending-request/body storage dan encryption/key management,
  session traits, `stg-net` connection/multiplexer/pool/migration/login/retry/proxy, Lab/probe/
  core/FFI integration, deterministic mock-server end-to-end, dan independent physical-device/
  live/release gates. Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval.

## G1 nested application Object caller gate — 2026-12-29

- Increment berbatas menambahkan `rust/stg-wire/src/nested.rs` dan export `stg_wire::nested`.
  `decode_application_object` memakai registry `stg-tl` untuk decode satu application `Object`
  lengkap, termasuk nested generated objects/vectors, dengan batas 1 MiB dan kedalaman 64 serta
  penolakan trailing bytes. API mengembalikan `TlValue` yang borrows input; ia tidak memanggil
  application handler atau mengubah `SessionOwner`.
- Dynamic `Object` tetap menolak constructor function. Caller dengan kontrak function/generic
  eksplisit harus memakai `Reader::read_value_with_generics`; tidak ada fallback permisif.
- `validate_service_body` dan behavior receive PR #50 tidak diubah. Wrapper manual `rpc_result`,
  `msg_copy`, container, dan gzip tetap opaque di layer tersebut; caller harus mengekstrak setiap
  nested body dan memanggil gate ini sebelum dispatch. Increment ini bukan klaim recursive
  wrapper dispatch atau constructor-by-constructor end-to-end Issue #9. ADR-0119 dan
  `docs/self-review-g1-nested-object.md` mencatat keputusan dan batas scope.
- Test deterministik menulis kasus nested object/vector, unknown nested constructor,
  truncation/empty input, trailing bytes, depth limit, dan oversized input. Rejection function
  constructor diwarisi dari decoder dynamic `Object` dan diaudit statis tanpa fixture profil.
  `git diff --check` adalah static check; tidak ada local native Rust build/test, Clippy,
  Android cross-build, live Test DC, physical-device verification, tag, release, atau merge.
  Exact-head CI harus dituliskan untuk SHA aktual di PR/Status Board #2; hasil PR #50 tidak
  diwariskan. UI-owned worktree entries tetap berada di luar commit CORE ini.
- Masih terbuka: automatic wrapper-specific nested dispatch/application integration, durable
  production storage dan key management, `stg-net`, Lab/probe/core/FFI integration, deterministic
  mock-server end-to-end, serta live/device/release gates. Live Test DC memerlukan
  `STG_TEST_DC_ONLY=1` plus separate explicit approval; merge memerlukan explicit **Continue**.

## Post-merge follow-up — PR #52

- PR #52 di-merge setelah otorisasi eksplisit pengguna (`silahkan merge`) pada commit merge
  `93df234c4e704662b5a7bc347a6cc600e814404b` (`2026-12-31T21:47:54Z`); jangan ulangi merge itu.
  Exact-head CI `2a9532a882803a73bd57a1cfb3400000b82cacdd` tetap **SUCCESS** (core
  `53041863472`, FFI `53041863653`, APK `53041863701`). Post-merge `push` CI pada commit merge
  juga **SUCCESS**: core `53043602488`, FFI `53043602502`, APK `53043602490`.
- Checkout CORE lokal telah fast-forward ke commit merge tersebut. Tujuh entri UI/docs yang
  sudah ada tetap unstaged dan hash-preserved; tidak ada path UI-owned dalam PR #52. Hasil CI
  tersebut adalah bukti remote, bukan build native lokal, live Test DC, physical-device
  verification, release, G1 completion, atau `core-wave1-ready` claim.

## G1 nested wrapper dispatch plan — source checkpoint

- Increment baru menambahkan `rust/stg-wire/src/dispatch.rs` dan export `stg_wire::dispatch`.
  `plan_nested_dispatch` mengomposisikan codec manual `rpc_result`, `msg_copy`, `msg_container`,
  dan `gzip_packed` dengan `decode_application_object`, lalu menyimpan body application yang
  sudah tervalidasi beserta metadata dan korelasi request. `NestedDispatchPlan::dispatch` /
  `dispatch_application_body` memanggil handler hanya setelah seluruh pohon lolos validasi.
- Hasil `rpc_result` harus berupa satu application `Object`; wrapper manual di dalamnya ditolak,
  bukan ditebak. Container bersarang yang tersembunyi oleh `msg_copy`/`rpc_result` ditolak; nested
  RPC result tidak boleh menimpa korelasi request. Batas tambahan: depth 64, 8.192 wire body, dan 32 MiB
  akumulasi wire/decompressed input. Batas body/container/TL/gzip yang sudah ada tetap berlaku.
- Test deterministik mencakup direct object, RPC metadata, container/`msg_copy`, fixture gzip
  independen, sibling malformed tanpa callback, nested-container/RPC rejection, depth/budget,
  context invalid, dan constructor service non-application. SHA-256 fixture dan keputusan dicatat
  di ADR-0120 serta `docs/self-review-g1-nested-dispatch.md`.
- Increment ini belum mengubah replay/duplicate suppression, ACK, `SessionOwner`, autentikasi,
  atau storage. Caller wajib menerapkan kebijakan replay sebelum dispatch. Tidak ada local
  native Rust build/test, Clippy, Android cross-build, live Test DC, physical-device
  verification, tag, release, merge, G1-completion, atau `core-wave1-ready` claim. Exact-head CI
  harus dijalankan dan dicatat untuk SHA aktual; Live Test DC memerlukan `STG_TEST_DC_ONLY=1`
  plus separate explicit approval.
- Repair checkpoint: fixture gzip awal memakai CRC32 naïf `0xc8422306`; generator TL yang
  menormalkan punctuation/whitespace menghasilkan ID kanonik `0xe725d44f`. Fixture telah
  diregenerasi dan hash ADR-0120 diperbarui. Core run `53044416698` pada head `41aa581…`
  juga menemukan diff rustfmt dan Clippy `derivable_impls`; keduanya diperbaiki. FFI/APK run
  sebelumnya hanya bukti head lama. WASM rustfmt dan verifikasi Python/hash fixture adalah
  static/editing checks, bukan build native; exact-head CI repair dilacak terpisah di PR #54.

## G1 nested dispatch verification matrix — source checkpoint

- Increment bounded ini menambahkan tiga regression test di `rust/stg-wire/src/dispatch.rs` tanpa
  mengubah production code: malformed application object di belakang `msg_copy` mencegah seluruh
  callback, korelasi `rpc_result` dalam container tetap mempertahankan inner `msg_id`/`seqno` dan
  `req_msg_id`, serta handler error menghentikan callback berikutnya tanpa klaim rollback.
- ADR-0121 dan `docs/self-review-g1-nested-dispatch-verification.md` mencatat batas bukti statis.
  WASM rustfmt dan `git diff --check` hanya membantu editing/static review; exact-head CI harus
  dijalankan dan dicatat untuk SHA aktual. Tidak ada build native lokal, live Test DC,
  physical-device verification, tag, release, merge, G1 completion, atau `core-wave1-ready` claim.
- Replay/ACK integration, application/service constructor integration, durable production storage
  dan key management, `stg-net`, Lab/probe/core/FFI integration, deterministic mock-server coverage,
  serta live/device/release gates tetap terbuka. Live Test DC memerlukan `STG_TEST_DC_ONLY=1`
  plus separate explicit approval.

## G1 bounded RPC error codec — source checkpoint

- Increment bounded ini menambahkan `rust/stg-wire/src/rpc.rs` dan export `stg_wire::rpc`.
  Codec `rpc_error` memakai batas body MTProto yang sama, memeriksa constructor/field/padding dan
  exact consumption, serta mempertahankan raw `TlString` termasuk non-UTF-8. `RpcErrorKind` mem-parse
  `FLOOD_WAIT_<n>` dan `<name>_MIGRATE_<n>` dengan checked `u32`; nama tak dikenal, suffix malformed,
  dan overflow tetap `Other` tanpa truncation. Debug output ter-redact.
- ADR-0122 dan `docs/self-review-g1-rpc-error.md` mencatat batas bukti statis. Modul ini tidak
  menambahkan `rpc_error` ke outgoing `CONSTRUCTOR_POLICIES`, tidak mengubah `decode_application_object`,
  `plan_nested_dispatch`, replay/ACK, `SessionOwner`, schema, atau UI-owned paths. RPC response
  registration/dispatch integration tetap merupakan gate terpisah.
- WASM rustfmt dan `git diff --check` hanya static/editing checks; exact-head CI harus dijalankan
  dan dicatat untuk SHA aktual. Tidak ada build native lokal, live Test DC, physical-device
  verification, tag, release, merge, G1 completion, atau `core-wave1-ready` claim. Live Test DC
  memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval.

## G1 bounded RPC response correlation — historical standalone checkpoint

- Increment berikutnya menambahkan `rust/stg-wire/src/response.rs` serta export `stg_wire::response`.
  `ResponseRegistry` adalah registry bounded satu sesi (maksimum 1.024 registration) yang mengambil
  request ID dan client msg ID dari `RequestTracker` yang sudah `Sent`/`Acked`. Response decoder
  dipilih eksplisit: `RpcError` memakai codec ADR-0122, sedangkan `ApplicationObject` tetap memakai
  `decode_application_object` tanpa melemahkan gate dynamic Object.
- Response `rpc_result` dikorelasikan melalui `req_msg_id`; `decode_body` hanya menerima hasil yang
  sudah ter-delimit dan ID request eksplisit dari caller. Constructor service termasuk `rpc_error`,
  `future_salt` bare element, dan wrapper manual ditolak pada jalur application response. Decode menerima
  mutable `RequestTracker` sebagai batas integrasi eksplisit: setelah payload lengkap tervalidasi, sukses
  decode mencatat request terkait `Answered` dan mengonsumsi registration. `rpc_error` tetap respons RPC
  yang valid dengan typed error, bukan kegagalan transport. Respons malformed/mismatch/stale/wrong-session
  tidak mengubah registration atau status tracker. Setelah retry dengan msg ID baru, caller harus
  unregister/register ulang secara eksplisit; respons lama ditolak.
- ADR-0127 dan `docs/self-review-g1-rpc-response.md` mencatat batas bukti statis. Increment ini tidak
  mengubah `plan_nested_dispatch`, replay/`SessionOwner` ACK processing, outgoing `CONSTRUCTOR_POLICIES`, schema,
  transport/storage, Lab/probe/core/FFI, atau UI-owned source. WASM rustfmt dan `git diff --check`
  hanya static/editing checks. Tidak ada build native lokal, live Test DC, physical-device
  verification, tag, release, merge, G1 completion, atau `core-wave1-ready` claim. Live Test DC
  memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval.
- Source head `4ed61f6a977b03056edfed40b0b35089e4e683d3` mempunyai exact-head GitHub Actions
  **SUCCESS** yang sudah dibaca kembali: core run `53095443220` (host `164416330656`, no_std
  `164416330818`, deny/audit `164416330831`), FFI run `53095434055` (job `164416244167`), dan APK
  run `53095433885` (job `164416242671`). APK mencatat `CI-EVIDENCE run=53095433885 test=success
  lint=success asmDebug=success asmRelease=success`, `VERIFY PASS`, `CI-SIGN PASS`, dan
  `MERGED-GATE PASS`. Duplicate core dispatch `53095434145` dibatalkan oleh concurrency dan tidak
  dipakai sebagai bukti. Follow-up dokumentasi `[skip ci]` tidak mewariskan CI ke SHA-nya sendiri.

## G1 atomic RPC response/session composition — source checkpoint

- Increment berikutnya menghubungkan `SessionOwner::receive_rpc_response` dengan `ResponseRegistry` dan
  `RequestTracker` untuk satu `rpc_result` langsung. Owner, registry, dan tracker harus satu sesi; receive
  dan decode berjalan pada snapshot privat, lalu owner/replay/ACK, registry, dan tracker di-commit bersama
  hanya jika keduanya sukses. Tidak ada public `Clone` yang membuka duplikasi state sesi atau pending request.
- Receive memakai policy `RPC_RESULT_CONSTRUCTOR_ID` yang sudah ada. Decode memakai gate ADR-0127; respons
  `rpc_error` tetap typed answered response. Respons malformed/mismatch/stale/wrong-session/replay failure
  tidak mengubah state asli. Test membuktikan record yang sama dapat retry valid setelah respons malformed.
- Cakupan tetap direct top-level `rpc_result`; container, `msg_copy`, gzip, nested application tree, dan
  bare `rpc_error` sebagai service record tetap gate terpisah. Tidak ada socket, auth, storage, session
  replacement, atau automatic retry. ADR-0126 dan `docs/self-review-g1-atomic-rpc-response.md` ditulis
  sebelum CI. Exact-head core/FFI/APK harus dijalankan ulang untuk source head baru; bukti `4ed61f6…`
  hanya historical untuk increment standalone. Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus separate
  explicit approval. Tidak ada merge, tag, release, G1 completion, atau `core-wave1-ready` claim.
- Source head `c46c3549cd8846d7bce4c4780df3d41a7baacbd7` mempunyai exact-head GitHub Actions
  **SUCCESS** yang sudah dibaca kembali: core run `53096002793` (host `164418024031`, no_std
  `164418024257`, deny/audit `164418024312`), FFI run `53096002974` (job `164418025237`), dan APK
  run `53096002895` (job `164418024043`). Output watch APK memuat `CI-EVIDENCE run=53096002895
  test=success lint=success asmDebug=success asmRelease=success`, `VERIFY PASS`, `CI-SIGN PASS`, dan
  `MERGED-GATE PASS`. Follow-up dokumentasi `[skip ci]` tidak mewariskan CI ke SHA-nya sendiri.

## Historical RPC error repair notes

- Repair checkpoint: head `a0a9b38…` mempunyai core run `53049122023` gagal pada Clippy
  `collapsible_if` dan test-only `E0716` karena encoded buffer sementara. APK run `53049127253`
  pada head lama tetap historical. Repair menyimpan encoded buffer sebelum decoding dan
  merapikan classifier. Core run `53049600751` pada `bd25c1f…` kemudian menemukan prefix
  non-UTF-8 dapat salah diklasifikasikan sebagai nama migrasi; FFI `53049603433` dan APK
  `53049606366` pada head itu hanya historical. Repair berikutnya mewajibkan nama migrasi
  ASCII graphic agar input non-UTF-8 tetap `Other` dengan raw bytes utuh; exact-head CI repair
  belum diklaim sampai read-back selesai.

## G1 deterministic ACK mock-server composition — source checkpoint

- Increment test-only menambahkan dua test pada `rust/stg-wire/tests/mock_server.rs`:
  count-threshold ACK batch dan duplicate repair dengan round-trip `msgs_ack`,
  serta pengecualian ACK `new_session_created`/`ping`, flush waktu, dan rejection
  atomic body malformed. ADR-0132 dan BAB 28.12 ditulis sebelum CI; ADR-0131 tetap
  menjadi milik alur UI PR #66.
- Tidak ada production Rust, lifecycle/session replacement, automatic ACK sender,
  recursive dispatch, networking, storage, atau UI-owned path yang diubah. Tujuh
  entri UI/docs lokal tetap dipertahankan di luar commit CORE ini.
- Source head `5239005f8e5bb92f173bea08d2cda3575117516a` telah exact-head
  **SUCCESS**: core `53117871928`, FFI `53117871809`, dan APK `53117871789`.
  Follow-up dokumentasi-only `[skip ci]` tidak mewariskan CI ke SHA-nya. Tidak ada
  build native lokal, live Test DC, physical-device verification, release, merge,
  G1 completion, atau `core-wave1-ready` claim; hasil head sebelumnya tidak
  diwariskan.

## G1 deterministic bad-message mock-server composition — source checkpoint

- Increment test-only menambahkan satu test `bad_msg_notification` pada harness yang
  sama: codec valid kode 64 dengan caller-owned satu-attempt `ResendBudget`, planner
  kode 17 tanpa session replacement, dan rejection atomic kode 999. ADR-0133 dan
  BAB 28.13 ditulis sebelum CI; ADR-0131 tetap milik UI PR #66.
- Tidak ada production Rust, automatic resend, container split, session reset,
  connection replacement, recursive dispatch, networking, storage, atau UI-owned
  path yang diubah. Tujuh entri UI/docs lokal tetap dipertahankan di luar commit.
- Source head `19eb251887a73bee8cfdcaf1a9add7b2ebbad3a3` telah exact-head
  **SUCCESS**: core `53119141346` (job `164490187823`, `164490187619`,
  `164490187796`), FFI `53119143768` (job `164490194870`), dan APK `53119146182`
  (job `164490202776`). Anotasi APK memuat `CI-EVIDENCE`, `VERIFY PASS`,
  `CI-SIGN PASS`, dan `MERGED-GATE PASS`; lint UI dan Node.js deprecation tetap
  catatan nonfatal. Follow-up dokumentasi-only `[skip ci]` tidak mewariskan CI ke
  SHA-nya. Tidak ada build native lokal, live Test DC, perangkat fisik, release,
  merge, G1 completion, atau `core-wave1-ready` claim; hasil head sebelumnya tidak
  diwariskan.

## G1 deterministic bad-server-salt mock-server composition — source checkpoint

- Increment test-only menambahkan satu test `bad_server_salt` pada harness yang
  sama: codec valid code 48, planner `Ignore` tanpa recent-send match, plan
  `UpdateSaltAndResend(99)` dengan match, dan rejection atomic code tidak didukung.
  ADR-0135 dan BAB 28.14 ditulis sebelum CI; ADR-0134 tetap milik UI PR #69.
- Tidak ada production Rust, salt storage, recent-send registry, automatic resend,
  session reset, connection replacement, recursive dispatch, networking, storage,
  atau UI-owned path yang diubah. Tujuh entri UI/docs lokal tetap dipertahankan di
  luar commit.
- Source head `f9a793764b52768c3999f8ec60db08745b943cae` telah exact-head
  **SUCCESS**: core `53126793053` (job `164514116285`, `164514116528`,
  `164514116590`), FFI `53126795167` (job `164514122644`), dan APK `53126797465`
  (job `164514129684`). Anotasi APK memuat `CI-EVIDENCE`, `VERIFY PASS`,
  `CI-SIGN PASS`, dan `MERGED-GATE PASS`; lint UI dan Node.js deprecation tetap
  catatan nonfatal. PR #67 telah di-merge pada merge commit
  `b6b840f20ced02a6d25d776df1f2f1fc6281a9f5`; hasil CI-nya hanya historical untuk
  increment tersebut. Follow-up dokumentasi-only `[skip ci]` tidak mewariskan CI ke
  SHA-nya. Tidak ada build native lokal, live Test DC, perangkat fisik, release,
  merge baru, G1 completion, atau `core-wave1-ready` claim; hasil head sebelumnya
  tidak diwariskan.

## G1 deterministic service ID vector mock-server coverage — source checkpoint

- Increment test-only menambahkan dua test pada harness yang sama untuk
  `msgs_state_req` dan `msg_resend_req`: valid positive-ID round trip, boxed
  `Vector<long>` framing, outgoing/incoming seq_no dan ACK policy, serta rejection
  malformed, truncated, bare-vector, trailing, oversized, dan nonpositive input.
  Setiap rejection service diperiksa dengan snapshot session sebelum/sesudah.
- ADR-0137 dan BAB 28.15 ditulis sebelum CI. Tidak ada production Rust, recovery,
  recent-send management, storage, networking, atau UI-owned path yang diubah.
  Tujuh entri UI/docs lokal tetap dipertahankan di luar commit.
- Source `8e9c229d7b0431632b369509891a7ec8f4bb758e` telah exact-head **SUCCESS**:
  core `53129992080` (job `164524107934`, `164524107703`, `164524107893`), FFI
  `53129992033` (job `164524104114`), dan APK `53129992125` (job `164524104065`).
  Anotasi APK pada `gh run watch` memuat `CI-EVIDENCE`, `VERIFY PASS`, `CI-SIGN PASS`,
  dan `MERGED-GATE PASS`.
- Checkpoint awal `ad5a2f1dcda32b93094dbdbeae69fb05d013d419` memiliki core run
  `53129316783` yang gagal pada rustfmt; perbaikan formatting menghasilkan
  `8e9c229…`. Hasil head sebelumnya tidak diwariskan. Follow-up dokumentasi-only
  `[skip ci]` tidak mewariskan CI ke SHA-nya.
- Tidak ada build native lokal, live Test DC, perangkat fisik, release, merge baru,
  G1 completion, atau `core-wave1-ready` claim.

## G1 deterministic info and future-salt mock-server composition — source checkpoint

- Increment test-only menambahkan dua test untuk `msgs_all_info` dan
  `future_salts`: valid boxed-vector/string dan bare fixed-size salt vector,
  policy `Unverified`/`Never`, serta rejection missing-field, truncated, incorrect
  framing, nonpositive ID, oversized count, dan trailing input. Setiap rejection
  service diperiksa dengan snapshot session sebelum/sesudah.
- ADR-0142 dan BAB 28.16 ditulis sebelum CI. ADR-0137 pada `origin/main` adalah
  renumbering historical service-ID-vector ADR; tidak ada production Rust,
  recovery, recent-send management, storage, networking, atau UI-owned path yang
  diubah. Tujuh entri UI/docs lokal tetap dipertahankan di luar commit.
- Source `9bf2ad5f81570c28fc7a7e98525cea30b519b6b4` (setelah perbaikan rustfmt
  dari `d8aac5f5197e967185c19bc2285c0e86ad7f6b23`) exact-head **SUCCESS**:
  core `53201884890` (job `164750693199`, `164750693026`, `164750693157`), FFI
  `53201884738` (job `164750692674`), dan APK `53201884742` (job `164750805897`).
  Anotasi APK memuat `CI-EVIDENCE` dengan test/lint/asmDebug/asmRelease success,
  `CI-SIGN PASS`, `VERIFY PASS`, dan `MERGED-GATE PASS`.
- Run awal `d8aac5f…` core `53201426590` gagal pada rustfmt; `9bf2ad5…` menerapkan
  diff rustfmt yang dilaporkan CI. Hasil head sebelumnya tidak diwariskan.
  Follow-up dokumentasi-only `[skip ci]` tidak mewariskan CI ke SHA-nya.
- Tidak ada build native lokal, live Test DC, perangkat fisik, release, merge baru,
  G1 completion, atau `core-wave1-ready` claim.

## G1 bounded DC migration planner — source checkpoint

- Increment Sans-I/O menambahkan `rust/stg-net/src/migration.rs` dan export-nya di
  `rust/stg-net/src/lib.rs`: planner rantai DC terbatas, empat keluarga RPC
  migrasi, policy sesi user/bot, marker `initConnection`, serta migrasi token QR
  yang dipinjam dan ter-redact. Tidak ada socket, DNS, parser RPC kedua, dependensi
  baru, lockfile, schema, workflow, atau path milik UI yang diubah.
- `MAX_MIGRATION_HOPS = 3` dan batas token 1024 byte adalah batas resource lokal,
  bukan konstanta server Telegram. Target harus DC logis 1..5 dan mewarisi profil
  produksi/Test; loop, target sama, percampuran profil, token kosong/terlalu besar,
  dan kelelahan hop ditolak tanpa menggerakkan snapshot planner.
- ADR-0037 dan BAB 28.17 ditulis sebelum CI bersama unit test untuk seluruh keluarga
  migrasi, offset wire/key-exchange, policy user/bot, redaction token, invalid input,
  loop, hop bound, dan atomic rejection. Tujuh entri UI/docs lokal tetap di luar
  commit dan tidak di-stage.
- Gerbang verifikasi exact-head `ci-core`, `ci-android-ffi`, dan `ci-android-apk`
  dicatat pada PR/Status Board setelah run; hasil head lain tidak diwariskan. Tidak
  ada build native lokal, live Test DC, perangkat fisik, release, G1 completion,
  atau `core-wave1-ready` claim pada checkpoint ini. Integrasi RPC/transport,
  auth-key/PFS/SRP, penyimpanan sesi, socket/DC/DNS live, dan gerbang device/release
  tetap terbuka.

## G1 bounded auth-key PQ codecs and pinned RSA selection — source checkpoint

- Increment Sans-I/O menambahkan `rust/stg-wire/src/auth_key.rs`: encoder
  `req_pq_multi`, decoder `resPQ` dengan borrow tanpa alokasi dari count input,
  validasi constructor/nonce/`pq`/boxed vector/padding/exact consumption, serta
  seleksi kunci RSA publik produksi/Test berdasarkan fingerprint yang dipin.
  Decoder menolak `pq` bukan 64 bit, vector kosong/berlebih/truncated, padding
  nonzero, trailing, dan input oversized. Seleksi unknown, duplicate, atau opposite
  profile gagal tertutup.
- Tiga golden fixture independen ditambahkan di `rust/stg-wire/tests/fixtures/`;
  tes juga memeriksa korelasi nonce, iterator fingerprint, hash PEM terhadap
  `schemas/PROVENANCE.md`, redaction, dan constructor ID pada profil `bot-worker`.
  ADR-0038 dan BAB 28.18 ditulis sebelum CI. Tidak ada dependensi, lockfile, schema
  declaration, generated registry, workflow, FFI/UDL, socket, RNG, private key, atau
  path UI yang diubah. Tujuh entri UI/docs lokal tetap di luar commit.
- Pada checkpoint codec tersebut, faktorisasi Pollard-rho/Brent, validasi `p < q`
  dan `p*q`, RSA_PAD, DH/safe-prime, PFS/SRP, state handshake lengkap, transport
  live, dan gerbang device/release masih terbuka. Gate faktorisasi berikutnya telah
  didokumentasikan terpisah pada ADR-0039/BAB 28.19. Exact-head CI dicatat pada
  PR/Status Board; hasil head lain tidak diwariskan. Tidak ada build native lokal,
  live Test DC, perangkat fisik, release, G1 completion, atau `core-wave1-ready`
  claim pada checkpoint ini.

## G1 bounded Pollard-rho/Brent pq factorization — source checkpoint

- Increment Sans-I/O menambahkan `rust/stg-wire/src/pq.rs` dan export-nya. Modul
  memfaktorisasi `pq` 64-bit dengan Brent, aritmetika `u128` anti-overflow untuk
  seluruh domain `u64`, seed deterministik/fallback, batas 1.000.000 iterasi per seed
  dan maksimal 8 seed, serta validasi semiprima: dua faktor prima berbeda, `p < q`,
  dan `p*q` tepat sama dengan modulus asli. Input bahkan/terlalu kecil, prima, kuadrat,
  dan produk dengan faktor tambahan ditolak tanpa hasil parsial.
- `ResPq::pq_u64` kini men-decode byte `pq` sebagai **big-endian**, sesuai dokumentasi
  TL; helper `factor_pq` dan `factor_pq_with_seed` menghubungkan codec ke modul tanpa
  mengubah state codec. `PqFactors` meredact Debug dan zeroize nilai tersimpan pada
  drop; salinan dari getter tetap tanggung jawab caller. Tidak ada RNG implisit,
  socket, RSA_PAD, DH, PFS/SRP, dependensi, lockfile, schema, workflow, FFI/UDL, atau
  path UI yang ditambahkan.
- Golden response independen `res-pq-official.bin` (64 byte, SHA-256
  `085da0a77945e002f7297ad1915f5f8a8a78d5b20af89a2d35dad95198e047a1`) memuat vektor
  Telegram `pq = 0x17ed48941a08f981`, faktor `0x494c553b` dan `0x53911073`.
  Vektor besar `p = 4294967279`, `q = 4294967291`,
  `pq = 18446743979220271189` juga diuji; OpenSSL memverifikasi kedua faktor prima.
  Tes mencakup determinisme, fallback seed, batas iterasi, input invalid, aritmetika
  penuh `u64`, dan redaction. Model Python independen diperiksa terhadap OpenSSL dan
  Python `pow`; WASM rustfmt dan `git diff --check` hanya static checks.
- ADR-0039 dan BAB 28.19 ditulis sebelum CI bersama addendum ADR-0038/BAB 28.18.
  Exact-head `ci-core`, `ci-android-ffi`, dan `ci-android-apk` harus diverifikasi pada
  head final dan dicatat pada PR/Status Board; hasil head lain tidak diwariskan.
  Tidak ada build native lokal, live Test DC, perangkat fisik, release, merge baru,
  G1 completion, atau `core-wave1-ready` claim pada checkpoint ini. RSA_PAD, DH/
  safe-prime, PFS/SRP, integrasi handshake/transport, dan gerbang live/device/release
  tetap terbuka. Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit
  approval.

## G1 bounded RSA_PAD and pinned RSA public-key handling — source checkpoint

- Increment Sans-I/O menambahkan `rust/stg-wire/src/rsa_pad.rs` dan export-nya.
  Parser menerima tepat satu PKCS#1 `RSA PUBLIC KEY` PEM/DER yang kanonik,
  menolak bentuk indefinite, non-minimal, negatif, trailing, oversized, PKIX,
  atau private-key label tanpa menebak. Kunci Telegram divalidasi sebagai modulus
  ganjil 2048-bit dengan exponent 65537; `PinnedRsaKey::parse_pinned` juga
  mencocokkan fingerprint hasil parse dengan fingerprint yang dipilih dari
  `resPQ`.
- Fingerprint dihitung sebagai SHA-1 atas `TL(n:string) || TL(e:string)` dengan
  nilai big-endian minimal. Field TL panjang memakai `0xfe` plus panjang
  **3 byte little-endian**, lalu padding nol sampai kelipatan 4; delapan byte
  digest 12..20 dibaca sebagai signed little-endian `i64`. Hasil produksi/Test
  dicocokkan dengan `schemas/PROVENANCE.md`.
- `rsa_pad` mengikuti BAB 8.2 persis: inner data maksimal 144 byte, padding
  acak sampai 192 byte lalu dibalik, `temp_key` acak 32 byte per percobaan,
  SHA-256 atas `temp_key || data_with_padding`, AES-256-IGE ber-IV nol atas
  224 byte, XOR `temp_key` dengan SHA-256 ciphertext, candidate
  `adjusted_key || aes_encrypted` 256 byte, retry bila candidate
  `>= modulus`, dan eksponensiasi modular publik tepat 256 byte big-endian.
  Padding awal dibuat sekali; retry hanya mengganti temp key dan langkah
  berikutnya. Batas lokal 64 percobaan adalah anti-DoS, bukan konstanta server.
  Semua random input berasal dari `record::RandomSource` yang diinjeksikan.
- Aritmetika memakai 32 limb `u64` little-endian (2048 bit), modular
  multiplication fixed-loop, dan 32 ronde untuk exponent publik `u32`; tidak
  ada dependensi big-integer baru atau perubahan lockfile. Ini bukan klaim
  constant-time untuk eksponen rahasia DH. Buffer sementara, key, ciphertext,
  dan nilai aritmetika meredact/zeroize sesuai batasnya.
- Fixture independen `rsa-pad-zero.bin` (256 byte, SHA-256
  `e7f8903bc62da5a0fd544abd09f2ea52a8af7034d30ae3151c1329a451671321`) berasal
  dari vektor gotd `TestRSAPad` dengan 144 byte `a`, production key, dan
  `ZeroRand`. Model Python/OpenSSL mereproduksi ciphertext dan skenario retry;
  model fixed-limb independen memeriksa addition, multiplication, small pow,
  dan full 2048-bit pow terhadap Python bigint.
- ADR-0040 dan BAB 28.20 ditulis sebelum CI. Tes mencakup SHA-1 standar,
  fingerprint kedua profil, malformed PEM/DER, policy kunci, golden vector,
  retry, retry exhaustion, random failure, input oversized, aritmetika, dan
  redaction. Tidak ada build native lokal, live Test DC, perangkat fisik,
  release, merge baru, overall G1 completion, atau `core-wave1-ready` claim
  pada checkpoint ini. Exact-head CI dicatat pada PR/Status Board. `req_DH_params`,
  DH/safe-prime, PFS/SRP, integrasi handshake/transport, dan gerbang
  live/device/release tetap terbuka. Live Test DC memerlukan
  `STG_TEST_DC_ONLY=1` plus separate explicit approval.


## G1 bounded DH safe-prime and public-value validation — source checkpoint

- Increment Sans-I/O berikutnya menambahkan `rust/stg-wire/src/dh.rs` dan
  export `stg_wire::dh`. `DhParams` menerima tepat 256 byte big-endian untuk
  `p` 2048-bit ganjil dan `g` 2..7; token `ValidatedDhParams` hanya dikeluarkan
  setelah validasi generator serta primality `p` dan `(p-1)/2` berhasil.
- Validasi memakai 54 prime trial division hingga 251 lalu minimal 40 ronde
  Miller–Rabin untuk masing-masing nilai (default 40, maksimum lokal 64).
  Basis diambil hanya dari `record::RandomSource` yang diinjeksikan dengan
  masking/rejection sampling ke interval `[2,n-2]`; RNG failure dan base
  exhaustion adalah error bertipe. Aritmetika memakai 32 limb `u64`, Montgomery
  REDC dengan limb carry tambahan, dan window 4-bit untuk eksponen publik.
- Aturan generator mengikuti gotd/Telegram untuk `g=2..7`. Nilai publik client
  dan server harus strict `2^1984 < value < p-2^1984`; token hasil validasi
  diperlukan. Cache in-memory maksimum 8 entri memakai pasangan lengkap
  `(g,p)` dan round count, bukan prefix; cache penuh tidak menolak pair valid
  baru tetapi tidak menyimpannya.
- Fixture independen `dh-official.bin` berisi `p || g_a || g_b` (768 byte,
  SHA-256 `2fe8345ed85fb70cbee0bed0d4080b39889d833aef09c700e6093dd7f406bdd3`).
  Modulus dan eligibility `g=3` berasal dari vektor `TestCheckGP`; byte
  `g_a || g_b` berasal dari contoh `TestGAB` dengan `g=2` dan hanya dipakai
  untuk pengujian range publik, bukan klaim pertukaran DH `g=3`. Model Python
  independen memeriksa aritmetika Montgomery hingga 2048 bit, full-width pow,
  safe prime kecil/komposit, dan 40 ronde untuk official `p` serta `(p-1)/2`.
- ADR-0147 dan BAB 28.21 ditulis sebelum CI bersama test fixture/hash,
  aritmetika, seluruh aturan generator, batas strict, safe prime di atas
  trial-division, komposit tanpa faktor kecil, RNG/base exhaustion, cache,
  redaction, dan jalur official penuh. Tidak ada dependensi/lockfile/schema/
  workflow/FFI/socket/RNG implisit/path UI yang berubah. Tidak ada build
  native lokal, live Test DC, perangkat fisik, release, merge baru, overall
  G1 completion, atau `core-wave1-ready` claim pada checkpoint ini. Exact-head
  CI dicatat pada PR/Status Board. `server_DH_params_ok`, secret-exponent
  timing review, DH shared secret/auth key, PFS/SRP, integrasi handshake/
  transport, dan gerbang live/device/release tetap terbuka. Live Test DC
  memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval.


## G1 DH shared-secret and handshake KDF — source checkpoint

- Increment Sans-I/O berikutnya menambahkan fixed-width secret-exponent path
  pada `ValidatedDhParams::derive_shared_secret`, owned `DhSharedSecret` dengan
  redaction/zeroize, konversi ke record `AuthKey`, serta helper auth-key hash,
  nonce hash, initial salt, dan temporary AES KDF di `auth_key.rs`.
- Eksponensiasi rahasia memakai jadwal 512-nibble fixed-work, mask-based window
  selection, fixed carry propagation, dan akumulasi invalid arithmetic sampai
  akhir loop. Eksponen tetap domain fixed 2048-bit lebih dari satu karena vektor
  gotd tidak membatasi ke `p-2`; shared secret degenerasi tetap ditolak.
- Fixture `dh-shared-official.bin` berisi 12 blok 256 byte (3.072 byte, SHA-256
  `eb439e04e80032a7cd9062c19fabf21abcda0b1c2be89343a8ae958ae2584a39`), termasuk
  vektor dua arah, vektor gotd kedua, dan shared value dengan leading zero.
  Model Python fixed-limb dan bigint memeriksa seluruh vektor saat editing.
- ADR-0041 dan BAB 28 review ditulis sebelum CI. Tes mencakup fixture/hash,
  metadata, semua nonce-hash tag, leading-zero nonce/shared value, salt,
  redaction, schedule equivalence, dan fail-closed cases. Tidak ada build native
  lokal, live Test DC, perangkat fisik, release, merge baru, overall G1
  completion, atau `core-wave1-ready` claim pada checkpoint ini. Exact-head CI
  dicatat pada PR/Status Board. PFS/SRP, integrasi handshake/transport, dan
  gerbang live/device/release tetap terbuka. Live Test DC memerlukan
  `STG_TEST_DC_ONLY=1` plus separate explicit approval.


## G1 PR #104 merged and post-merge CI checkpoint

- PR #104 (`f956b0a626a4ef3a40a974369c9d7c7bed927af0`) merged as
  `e906f2aebb735bbfdf3a5e4a4a768296b4c4b4cd` at `2027-01-02T14:54:19Z`; do not repeat
  the merge. Exact-source core `53310815935`, FFI `53310815838`, and APK `53310815904`
  were SUCCESS. Post-merge core `53313600970`, FFI `53313600990`, and APK
  `53313600933` are all SUCCESS; APK `VERIFY PASS`, `CI-SIGN PASS`, and
  `MERGED-GATE PASS` remain CI caveats rather than device/live evidence.
- The merged increment is limited to fixed-width DH shared-secret derivation, auth-key
  metadata, nonce hashes, initial salt, temporary AES KDF, deterministic fixtures/tests,
  and fail-closed validation. It does not implement `server_DH_params`/`set_client_DH_params`,
  PFS/SRP, transport/session integration, or a live handshake. Issue #9 remains OPEN.
- The seven protected local UI/docs differences remain unstaged after backup, stash,
  fast-forward, and three-way reconciliation. No local native Rust build/test/lint,
  live Test DC, physical-device verification, tag, release, overall G1 completion, or
  `core-wave1-ready` claim is made. Live Test DC requires `STG_TEST_DC_ONLY=1` plus
  separate explicit approval.


## G1 bounded DH handshake codecs and Sans-I/O state — source checkpoint

- Increment berikutnya menambahkan `rust/stg-wire/src/handshake.rs` untuk codec
  `req_DH_params`, `server_DH_params`, inner data client/server,
  `set_client_DH_params`, dan `dh_gen_ok/retry/fail`, plus state machine Sans-I/O
  yang fail-closed. AES-IGE dipakai melalui wrapper internal record layer; padding
  dan exponent hanya dari `RandomSource` yang diinjeksikan. Tidak ada socket,
  RNG implisit, PFS/SRP transport/session integration, atau live handshake.
- `ValidatedDhParams::derive_generator_public` menambahkan derivasi fixed-width
  `g_b` dengan jadwal eksponen rahasia yang sama. State retry memakai aux hash
  attempt sebelumnya sebagai `retry_id` little-endian dan memerlukan exponent
  baru; hanya `dh_gen_ok` yang diverifikasi yang melepaskan record `AuthKey`.
- Tes deterministik mencakup TL/AES round trip, leading-zero `g_b`, semua varian
  `dh_gen`, nonce/hash mismatch, retry-success, fail, retry limit, replay, dan
  RNG failure/exhaustion dengan fixture resmi. ADR-0151 dan BAB 28.22 ditulis
  sebelum CI. Native build/test/lint, exact-head core/FFI/APK, live Test DC,
  perangkat fisik, release, overall G1 completion, dan `core-wave1-ready` tetap
  belum diklaim. Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus separate
  explicit approval.


## G1 Lab connection-status contract — source checkpoint

- Increment berikutnya menambahkan `ConnectionStatus`/`ConnectionSubstate` di
  `stg-core` dan `StgEngine::connection_status()` di `stg-ffi`. Snapshot awal
  adalah `NotConnected` dengan `dc_id=None` dan `clock_skew_ms=None`; skew
  memakai tanda server-minus-SNTP/local-reference, nilai DC hanya logical 1..=5,
  `Ready` wajib memiliki DC, dan shutdown membersihkan
  snapshot. Local `initialize()` tidak mengubah status koneksi.
- FFI mengekspos `Option<i32>`/`Option<i64>` dan enum typed sehingga nilai
  unreported tidak diubah menjadi nol atau ready palsu. ADR-0160, kontrak
  core/UniFFI, dan UI handoff map mencatat field yang harus dipetakan AGENT-UI;
  tidak ada path `app-android/**` atau `docs/ui-progress.md` yang diubah.
- Tes deterministik mencakup default unreported, validasi snapshot, pembatasan
  engine state, mapping FFI, dan pembersihan shutdown. Increment ini belum
  menambahkan producer jaringan live, PFS/SRP transport/session integration,
  event delivery, atau verifikasi perangkat fisik. Native build/test/lint dan
  exact-head CI belum diklaim pada checkpoint source ini. Live Test DC masih
  memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval; tidak ada
  overall G1 completion, release, atau `core-wave1-ready` claim.

## G1 SRP password proof — source checkpoint

- `stg-wire::srp` menambahkan PH1 → PBKDF2-HMAC-SHA512 (100.000 iterasi) → PH2,
  derivasi `A`, `u`, `k`, `v`, `S`, dan `M1` yang kompatibel dengan vektor gotd.
  API menerima `ValidatedDhParams`; exponent deterministik untuk mock server dan
  `RandomSource` CSPRNG untuk produksi tetap dipisahkan. Secret intermediate
  memakai zeroizing owner dan debug answer diredam.
- Fixture resmi `srp-official.bin` (1.118 byte, SHA-256
  `6601de65c7c3243e198c9bf2bad90d867a3886e83aa6e46a6d9b531358ba4ae9`) mencatat
  password/salt/`P`/`B`/`a`/expected `A`/expected `M1`. Tes mencakup vektor resmi,
  exponent nol, `B` invalid, `u` nol, RNG failure, dan redaction. ADR-0161 mencatat
  provenance dan batas bukti; Python oracle bukan pengganti kompilasi Rust native.
- Increment ini belum mengintegrasikan SRP ke PFS renewal, transport/session,
  `message_id::ServerTime`, atau snapshot connection-status. Mock-server replay/ACK
  dan live Test DC tetap gate terpisah. Exact-head CI belum diklaim pada checkpoint
  source ini; live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit
  approval. Tidak ada overall G1, release, atau `core-wave1-ready` claim.
