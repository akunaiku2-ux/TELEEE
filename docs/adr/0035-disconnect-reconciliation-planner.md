# ADR-0035: Bounded disconnect reconciliation planner

- Status: **G1 CODE CHECKPOINT — source head `73e1fc9942255eed797685accaf424d743e9f3ef` has remote CI SUCCESS (core/FFI/APK). Final documentation-head evidence is tracked separately in PR #44. Not live-verified, not G1 complete, and not released.**
- Tanggal: 2026-12-29 UTC (konteks sesi; audit tanggal checkpoint ADR-0034 tetap terbuka).
- Scope: `rust/stg-wire/src/reconcile.rs`, the `reconcile` export in `rust/stg-wire/src/lib.rs`, deterministic unit tests, this ADR, `docs/self-review-g1-disconnect-reconciliation.md`, and CORE progress/specification notes. The existing `request.rs` tracker is reused without changing its merged implementation. No dependency, lockfile, workflow, schema, `stg-net`, Lab/probe/core/FFI, Android, or UI-owned path is changed by this increment.

## Konteks dan sumber

BAB 8.8 dari `docs/prompts/PROMPT-AGENT-CORE.md` mensyaratkan request idempoten dikirim ulang setelah koneksi putus, sedangkan request non-idempoten direkonsiliasi melalui `random_id`. ADR-0034 menyediakan `RequestTracker`, enam status, stable `random_id`, bounded attempts, dan outcome `Found`/`NotFound`, tetapi sengaja tidak melakukan lookup, socket I/O, atau retransmission. Planner ini melengkapi batas Sans-I/O tersebut: ia hanya mengubah metadata yang sudah terekam menjadi daftar tindakan yang harus ditinjau caller.

Referensi konseptual tetap gotd pin `fa000d40b71cadc554e5129ba2612ab11d46d9ea` untuk pending-request reconciliation pada boundary connection/session. Tidak ada klaim bahwa planner ini telah diintegrasikan dengan implementasi gotd, server, atau transport TELEEE.

## Keputusan API

1. `plan_disconnect(tracker, connection_session_id, max_actions)` menerima borrow `&RequestTracker` dan tidak mengubah tracker, authorization, status, attempt, header, atau body. `connection_session_id` harus nonzero dan sama dengan session tracker; `max_actions` harus positif. Session mismatch dan konfigurasi invalid mengembalikan `RequestError` tanpa membuat plan parsial.
2. `ReconciliationPlan` menyimpan session ID, bounded `actions`, dan total `pending_len`. Actions mempertahankan urutan insertion tracker. Alokasi dibatasi oleh `min(max_actions, pending_len)`; `remaining_pending` dan `truncated` memberi tahu caller bahwa review harus dilanjutkan secara eksplisit. Tidak ada loop tak terbatas atau queue otomatis.
3. `ReconciliationAction` memiliki lima tindakan caller-owned:
   - `SendInitial`: request `Queued` masih membutuhkan initial send oleh caller. Untuk non-idempoten, stable `random_id` tetap dibawa dalam action.
   - `ResendRequired`: request `Sent`/`Acked` idempoten, atau non-idempoten dengan outcome `NotFound`, memiliki budget yang masih tersedia. Action ini bukan authorization; caller tetap memanggil `authorize_retry`, mendapatkan fresh `msg_id`/`seq_no` dari session owner, melakukan send, lalu mencatatnya dengan `mark_sent`.
   - `ReconcileRandomId`: request non-idempoten `Sent`/`Acked` belum mempunyai outcome reconciliasi. Caller harus melakukan lookup server untuk retained `random_id`.
   - `HoldForAnswer`: outcome `Found` berarti original write mungkin sudah diterapkan; planner melarang resend dan meminta caller menunggu/rekonsiliasi answer.
   - `RetryExhausted`: budget attempt habis setelah keputusan yang diizinkan; caller dapat meninjau dan menandai request gagal, tetapi planner tidak mengubah status secara implisit.
4. Urutan fail-closed untuk non-idempoten adalah penting: outcome `None` selalu menghasilkan `ReconcileRandomId`, bahkan ketika `attempts >= max_attempts`. Hanya `NotFound` yang dapat membuka kemungkinan `ResendRequired`, dan hanya selama budget tersisa. `Found` menghasilkan `HoldForAnswer` tanpa memperhatikan sisa budget. Dengan demikian request yang mungkin sudah diterapkan server tidak langsung dinyatakan gagal tanpa pemeriksaan random ID.
5. Request `Answered`, `Cancelled`, dan `Failed` tidak termasuk `pending_requests`, sehingga tidak menghasilkan action. Request `Sent` dan `Acked` diperlakukan sesuai aturan tracker yang sudah ada; planner tidak menerapkan monotonicitas global receipt atau menebak parity `seq_no` per constructor.
6. `random_id` hanya tersedia melalui getter/action yang sengaja untuk reconciliasi caller. `Debug` untuk action dan plan meredact nilai tersebut. Planner tidak menyimpan body, password, auth key, server response, socket, atau durable state.

## Kegagalan dan batas bukti

- Planner memvalidasi bentuk record yang terekam dan gagal tertutup pada konfigurasi/status yang tidak konsisten. Error tidak memutasi tracker. `Vec::try_reserve` mengembalikan `AllocationFailed` pada kegagalan alokasi; tidak ada panic allocation yang disengaja.
- Plan adalah snapshot metadata. Perubahan tracker setelah plan dibuat harus divalidasi ulang oleh caller sebelum action dieksekusi. Planner tidak menyimpan claim bahwa lookup, ACK, answer, atau server state telah terjadi.
- `ResendRequired` tidak menghapus kebutuhan authorization satu-use. Caller masih harus memperbarui `msg_id` dan `seq_no` sesuai policy constructor/session; planner tidak melakukan alokasi header atau pengiriman ulang.
- Planner tidak melakukan server lookup, automatic resend, session reset/migration, durable pending-request/body storage, transport migration, atau exactly-once delivery. Persistensi body dan request tetap menjadi deliverable store/caller yang terpisah.
- Audit yang masih terbuka dari increment sebelumnya tetap terbuka: tanggal ADR-0034, handling outcome reconciliasi yang sama, pemetaan operasi dan `WriteOperation::Other`, batas `SessionOwner::seq_no`, durable-storage boundaries, dan ambiguous errors. Planner tidak menutup audit tersebut dengan asumsi.
- Browser/socket/DNS, auth-key/PFS/SRP, constructor-specific seq_no/ACK/bad-message end-to-end, `stg-store-api` session traits, `stg-net` paths, Lab/probe/core/FFI surfaces, deterministic mock-server end-to-end, physical-device/release gates, dan live Test DC tetap terbuka. Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval.

## Opsi, trade-off, dan pemicu tinjau ulang

- Queue otomatis dan `authorize_retry` implisit ditolak karena akan mengaburkan ownership body, fresh header, dan keputusan jaringan. Lima action eksplisit dipilih agar caller dapat memutuskan tanpa planner mengirim packet.
- Bounded plan dapat memerlukan beberapa pemanggilan untuk seluruh pending request. Ini disengaja untuk membatasi alokasi/work per review; caller harus memeriksa `truncated` dan tidak menganggap plan parsial sebagai seluruh state.
- Keputusan ditinjau ulang jika API request/tracker berubah, jika server reconciliation membutuhkan evidence selain `Found`/`NotFound`, jika session replacement diintegrasikan, atau jika durable pending-request store ditambahkan.

## Verifikasi deterministik yang ditulis

Test mencakup: initial send untuk idempoten dan non-idempoten; resend idempoten tanpa authorization implisit; lookup sebelum retry non-idempoten; reuse stable `random_id`; `Found` versus `NotFound`; budget habis tetapi unreconciled write tetap direkonsiliasi; `Acked`; `WriteOperation::Other`; terminal records; session mismatch; invalid bounds; bounded/truncated plan; dan redaction `random_id` dari `Debug`. Formatter WASM telah mem-parsing/memformat source dan `git diff --check` adalah static check. Tidak ada local Cargo/Rustc build, test, Clippy, Android cross-build, physical-device test, atau live probe yang dijalankan.

Source head `73e1fc9942255eed797685accaf424d743e9f3ef` memiliki:

- `ci-core` run `53025070448` **SUCCESS**: host `164187427825`, no_std `164187427418`, deny/audit `164187427960`.
- `ci-android-ffi` run `53025070470` **SUCCESS**: job `164187428164`.
- `ci-android-apk` run `53025070415` **SUCCESS**: job `164187426222`; annotation `CI-EVIDENCE run=53025070415 test=success lint=success asmDebug=success asmRelease=success` tetap dicatat, beserta warning UI/Node.js yang ada. Agregat SUCCESS bukan review UI yang bersih.

Head dokumentasi-only berikutnya diverifikasi secara terpisah dan hasilnya dicatat di PR #44/Status Board #2. Tidak ada hasil CI yang diwariskan lintas head. Tidak ada live Test DC, physical-device, release, G1 completion, merge, tag, atau `core-wave1-ready` claim pada checkpoint ini.
