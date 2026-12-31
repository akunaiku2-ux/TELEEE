# ADR-0033: Sans-I/O session owner

- Status: **G1 CODE CHECKPOINT — CI PASSED on repair code head `cf47ce549c5eed061dfdd85527a2484735f2fc60` (core `52980686891`, FFI `52980690266`, APK `52980759993`). Documentation-only `[skip ci]` checkpoint follows; not live-verified, not G1 complete, and not released.**
- Tanggal: 2026-12-29 UTC.
- Scope: `rust/stg-wire/src/session.rs`, the small metadata/nanosecond receive additions in `record.rs` and `message_id.rs`, the `session` export, and deterministic tests. No `stg-lab`, `stg-net`, `stg-probe`, `stg-core`, `stg-ffi`, workflow, schema, dependency, or lockfile change is included.

## Konteks dan sumber primer

Increment ini menghubungkan primitive yang sudah ada tanpa membuat owner jaringan atau authentication baru. Referensi gotd/td commit `fa000d40b71cadc554e5129ba2612ab11d46d9ea` yang dibaca langsung:

- `mtproto/options.go`: default `MessageID` memakai `ServerTime.Now`; `ServerTime` juga dipakai untuk msg_id time check.
- `mtproto/read.go`: setelah decrypt dan validasi session, offset diamati sebelum window, kemudian replay dan ACK diproses.
- `mtproto/server_time.go` dan `proto/message_id.go`: bootstrap seed, threshold observasi, yield, jitter, dan monotonic fallback.

Gotd adalah referensi perilaku, bukan wrapper Telegram, bukti live, atau otorisasi probe. `SessionStore` yang sudah ada tetap menjadi kontrak storage; owner ini tidak mengganti atau mengimplementasikannya. Lab tetap adapter in-memory caller-encrypted blobs.

## Keputusan API

1. `stg_wire::session::SessionOwner` menyimpan satu session ID, client `MessageIdAllocator`, server `ServerMessageIdAllocator` untuk mock server, `OutgoingSeqNo`, `ServerTime`, `ReplayTracker`, dan `AckBatcher`. Tidak ada socket, DNS, RNG, clock read, auth-key, PFS/SRP, login, storage, atau retransmission queue yang tersembunyi.
2. `allocate_api_rpc`, `allocate_constructor`, dan `allocate_constructor_explicit` memakai waktu server yang disinkronkan dari waktu lokal yang disuntikkan plus offset. Ini mengikuti default gotd, bukan fallback diam-diam ke jam lokal. Client allocator dan policy `seq_no` existing tidak diubah. Dua counter kecil di-clone untuk alokasi; keduanya hanya di-commit jika `msg_id` dan `seq_no` berhasil dialokasikan.
3. `allocate_server_message` hanya untuk deterministic mock/server-side tests. Ia menjaga yield server dan tidak menyentuh counter client. Real client tidak boleh menggunakannya untuk mengirim ID server.
4. `receive_record` dan `receive_service_record` menerima `DecryptedRecord` yang sudah diproduksi oleh verified record decryption path. Metadata session/direction/msg_id/seq_no/body/padding divalidasi sebelum setiap mutasi. Service policy divalidasi sebelum clock/replay; unknown dan `Unverified` constructor gagal tertutup.
5. Urutan receive mengikuti referensi: observasi `ServerTime`, validasi window dengan waktu server nanodetik, observasi replay, lalu queue ACK. Record verified pertama dapat bootstrap clock yang belum diinisialisasi; ini bukan authentication dan tidak boleh dipakai untuk packet yang belum diverifikasi. Observasi clock dapat tetap berubah ketika window/replay menolak record, sesuai urutan referensi; caller tetap tidak boleh dispatch record yang menghasilkan error.
6. `validate_server_message_id_nanos` dan `validate_received_record_at_nanos` menambahkan jalur nanodetik. API detik lama dipertahankan dengan urutan validasi lama; owner tidak lagi memotong fraksi `server_now` ketika memeriksa window.
7. Duplikat tidak di-dispatch ulang, tetapi keputusan ACK tetap independen sehingga ACK yang hilang dapat diperbaiki. `receive_service_record` memakai exception constructor (`Always`, `Never`, `Parity`) dan menolak policy yang unverified. Batch yang dikembalikan tetap harus dikirim atau dibuang eksplisit oleh caller.
8. `flush_due` dan `take_ack_batch` memakai local Unix milliseconds yang diturunkan dari timestamp yang disuntikkan. Caller harus menyediakan local clock yang monotonic untuk pengukuran interval; server offset tidak dipakai sebagai pengganti monotonic clock.

## Ownership, kegagalan, dan batas sesi

- Owner adalah satu sesi. Tidak ada reset implisit, pengosongan replay/ACK, atau reset allocator untuk bypass monotonicitas. New session memerlukan reconciliasi pending request oleh caller dan owner baru; reset/new-session bad-message dan retransmit belum diotomatisasi.
- Metadata error tidak mengubah clock, replay, atau ACK. Outgoing allocation error tidak mengubah counter client. Clock observation mengikuti urutan referensi sebelum window/replay; error pada primitive replay/ACK tidak memberikan dispatch authorization.
- `SessionOwner` tidak berbagi `ServerTime` secara otomatis antar-koneksi. Sharing clock lintas koneksi, migrasi session, pending-request reconciliation, body dispatch, dan integrasi transport tetap gate integrasi.
- Body constructor tidak didekode oleh owner. `receive_service_record` hanya mengkomposisikan metadata dan ACK policy; caller wajib memvalidasi body sebelum dispatch. Ini bukan klaim unknown-constructor handling end-to-end.
- Tidak ada secret atau auth-key dalam state/error/debug owner. Tidak ada live Test DC, physical-device, release, atau `core-wave1-ready` claim.

## Verifikasi deterministik yang ditulis

Test di `session.rs` mencakup vektor client gotd, server time sebagai input outgoing, atomic counter failure, clock yang belum diinisialisasi, yield server mock, bootstrap verified record, duplikat dan repair ACK, exception service ACK, unknown/unverified constructor tanpa mutasi, metadata invalid tanpa bootstrap, record terlalu tua, reordered unseen ID, batas replay 1.001 ID, serta threshold count/waktu ACK. Test record menambahkan boundary fraksi detik yang membuktikan jalur nanodetik tidak sama dengan wrapper detik.

Formatter WASM telah mem-parsing source dan `git diff --check` adalah static check. Tidak ada local Cargo/Rustc build, test, Clippy, Android cross-build, atau live probe yang dijalankan. Batch awal `52980088186` gagal pada core karena tiga defect compile yang didiagnosis dari anotasi remote; FFI/APK awal sukses. Repair head memperbaiki import test-only, derive `Copy`, dan shadowing `seqno` tanpa mengubah protocol behavior.

Repair code head `cf47ce549c5eed061dfdd85527a2484735f2fc60` mempunyai batch exact-head **SUCCESS**: `ci-core` `52980686891` (host `164038835531`, supply-chain `164038835071`, no_std `164038835633`), `ci-android-ffi` `52980690266` (job `164038845961`), dan `ci-android-apk` `52980759993` (job `164039077790`). APK tetap mempunyai annotation failure-level `CI-EVIDENCE` serta Node.js deprecation warnings meskipun agregat SUCCESS; caveat tersebut tidak dianggap clean evidence review. Run APK `52980694219` dan `52980711264` adalah dispatch/cancel history dan bukan evidence. Checkpoint dokumentasi-only berikutnya menggunakan `[skip ci]`; hasil repair head tidak diwariskan sebagai hasil SHA dokumentasi. PR #36/Status Board #2 mencatat evidence head dokumentasi final.

## Gerbang yang tetap terbuka

Browser/socket/DNS transport, auth-key/PFS/SRP, constructor/body dispatch end-to-end, retransmit dan session reset/reconciliation, deterministic mock-server end-to-end, Lab/probe/core/FFI integration, physical-device/release gates, dan live Test DC tetap terbuka sesuai Issue #9. Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval. PR/merge aktif-session memerlukan explicit **Continue**.
