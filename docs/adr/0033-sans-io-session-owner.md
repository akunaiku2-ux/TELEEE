# ADR-0033: Sans-I/O session owner

- Status: **G1 CODE CHECKPOINT — PR #36 was merged at `0fdc9ebdf30c7cca8ae5cffc2713eaf4444b9602`. Recovery code head `83468b47c0a278896e43e6c654ed9aea78c4f0a9` has CI PASSED (core `53013005308`, FFI `53013005331`, APK `53013005304`). Documentation-only checkpoint follows; not live-verified, not G1 complete, and not released.**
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
4. `receive_record` dan `receive_service_record` menerima `DecryptedRecord` yang sudah diproduksi oleh verified record decryption path. Metadata session/direction/msg_id/seq_no/body/padding divalidasi sebelum setiap mutasi. Service policy dan body service divalidasi sebelum clock/replay; unknown, `Unverified`, constructor mismatch, body terpotong, dan trailing field gagal tertutup.
5. Urutan receive mengikuti referensi: observasi `ServerTime`, validasi window dengan waktu server nanodetik, observasi replay, lalu queue ACK. Record verified pertama dapat bootstrap clock yang belum diinisialisasi; ini bukan authentication dan tidak boleh dipakai untuk packet yang belum diverifikasi. Addendum di bawah membuat seluruh observasi tersebut transactional pada salinan state: clock tetap berubah hanya setelah window, replay, dan ACK berhasil; caller tetap tidak boleh dispatch record yang menghasilkan error.
6. `validate_server_message_id_nanos` dan `validate_received_record_at_nanos` menambahkan jalur nanodetik. API detik lama dipertahankan dengan urutan validasi lama; owner tidak lagi memotong fraksi `server_now` ketika memeriksa window.
7. Duplikat tidak di-dispatch ulang, tetapi keputusan ACK tetap independen sehingga ACK yang hilang dapat diperbaiki. `receive_service_record` memakai exception constructor (`Always`, `Never`, `Parity`) dan menolak policy yang unverified. Batch yang dikembalikan tetap harus dikirim atau dibuang eksplisit oleh caller.
8. `flush_due` dan `take_ack_batch` memakai local Unix milliseconds yang diturunkan dari timestamp yang disuntikkan. Caller harus menyediakan local clock yang monotonic untuk pengukuran interval; server offset tidak dipakai sebagai pengganti monotonic clock.

## Ownership, kegagalan, dan batas sesi

- Owner adalah satu sesi. Tidak ada reset implisit, pengosongan replay/ACK, atau reset allocator untuk bypass monotonicitas. New session memerlukan reconciliasi pending request oleh caller dan owner baru atau `replace_with_new_session` yang eksplisit; reset/new-session bad-message end-to-end dan retransmit belum diotomatisasi.
- Metadata/body/policy error tidak mengubah clock, replay, atau ACK. Outgoing allocation error tidak mengubah counter client. Clock observation mengikuti urutan referensi sebelum window/replay pada salinan state, tetapi commit owner hanya terjadi setelah seluruh langkah sukses; error pada primitive replay/ACK tidak memberikan dispatch authorization atau partial mutation.
- `SessionOwner` tidak berbagi `ServerTime` secara otomatis antar-koneksi. Sharing clock lintas koneksi, migrasi session, pending-request reconciliation, body dispatch, dan integrasi transport tetap gate integrasi.
- `receive_service_record` memanggil `service_body::validate_service_body` untuk constructor dan field body yang terdaftar. Nested application `Object` pada `rpc_result`, `msg_copy`, container, dan gzip tetap menjadi gate constructor-aware dispatch caller; validasi wrapper tidak diklaim sebagai validasi aplikasi end-to-end.
- Tidak ada secret atau auth-key dalam state/error/debug owner. Tidak ada live Test DC, physical-device, release, atau `core-wave1-ready` claim.

## Verifikasi deterministik yang ditulis

Test di `session.rs` mencakup vektor client gotd, server time sebagai input outgoing, atomic counter failure, clock yang belum diinisialisasi, yield server mock, bootstrap verified record, duplikat dan repair ACK, exception service ACK, unknown/unverified constructor tanpa mutasi, metadata invalid tanpa bootstrap, record terlalu tua, reordered unseen ID, batas replay 1.001 ID, serta threshold count/waktu ACK. Test record menambahkan boundary fraksi detik yang membuktikan jalur nanodetik tidak sama dengan wrapper detik.

Formatter WASM telah mem-parsing source dan `git diff --check` adalah static check. Tidak ada local Cargo/Rustc build, test, Clippy, Android cross-build, atau live probe yang dijalankan. Batch awal `52980088186` gagal pada core karena tiga defect compile yang didiagnosis dari anotasi remote; FFI/APK awal sukses. Repair head memperbaiki import test-only, derive `Copy`, dan shadowing `seqno` tanpa mengubah protocol behavior.

Repair code head `cf47ce549c5eed061dfdd85527a2484735f2fc60` mempunyai batch exact-head **SUCCESS**: `ci-core` `52980686891` (host `164038835531`, supply-chain `164038835071`, no_std `164038835633`), `ci-android-ffi` `52980690266` (job `164038845961`), dan `ci-android-apk` `52980759993` (job `164039077790`). APK tetap mempunyai annotation failure-level `CI-EVIDENCE` serta Node.js deprecation warnings meskipun agregat SUCCESS; caveat tersebut tidak dianggap clean evidence review. Run APK `52980694219` dan `52980711264` adalah dispatch/cancel history dan bukan evidence. Checkpoint dokumentasi-only berikutnya menggunakan `[skip ci]`; hasil repair head tidak diwariskan sebagai hasil SHA dokumentasi. PR #36/Status Board #2 mencatat evidence head dokumentasi final.

## Gerbang yang tetap terbuka

Browser/socket/DNS transport, auth-key/PFS/SRP, constructor/body dispatch end-to-end, retransmit dan reconciliasi pending request end-to-end, deterministic mock-server end-to-end, Lab/probe/core/FFI integration, physical-device/release gates, dan live Test DC tetap terbuka sesuai Issue #9. Primitive replacement session pada addendum ini tidak mengklaim reconciliasi atau resend end-to-end. Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval. PR/merge aktif-session memerlukan explicit **Continue**.

## Addendum — code 17 dan replacement session eksplisit

Referensi primer tambahan yang dibaca langsung pada pin gotd yang sama:

- `mtproto/handle_bad_msg.go`: untuk code 17, clock direset dari **notification's own server `msg_id`**, bukan `bad_msg_id`; kemudian `failSession()` dipanggil. Code 16 adalah jalur koreksi waktu/resend, bukan alasan untuk mempertahankan sesi code 17.
- `mtproto/session.go`: `failSession` membuat msg_id yang telah dikirim pada sesi lama tidak dapat dipakai lagi; pending request dikirim ulang pada connection/sesi baru. `resetSession` membedakan reset sesi dengan pengosongan state session-bound secara eksplisit.

Implikasi API pada increment ini:

1. `plan_bad_message` memetakan code 16 ke `SynchronizeTimeAndResend`, tetapi code 17 ke `SynchronizeTimeAndNewSession`. Varian tersebut mempertahankan persyaratan master prompt untuk sinkronisasi offset sekaligus kewajiban gotd untuk mengganti sesi. Code 17 tidak mendapatkan `ResendBudget`; caller harus mereconciliasi pending request dan mengganti connection/sesi, bukan mengulang dengan counter lama.
2. `SessionOwner::replace_with_new_session` menerima session ID baru yang nonzero dan berbeda, `ServerTime` baru, waktu ACK, dan boolean `pending_requests_reconciled`. Boolean adalah input caller yang dipercayai; method tidak memiliki queue pending request dan tidak mengklaim reconciliasi nyata.
3. Replacement dibangun terlebih dahulu lalu diassign. Jika reconciliasi belum dikonfirmasi, ID sama/nol, atau konstruksi gagal, owner lama dan seluruh state tetap utuh. Pada keberhasilan, allocator, replay, ACK, dan seq_no session-bound direset hanya pada boundary session baru; konfigurasi ACK count/time dipertahankan.
4. `replace_with_new_session_after_bad_message` menerima hanya aksi code 17. Ia menyalin `ServerTime`, memanggil `reset_message(notification_msg_id, local_now)` dengan ID server notifikasi—bukan `bad_msg_id`—lalu memanggil replacement eksplisit. Clock dan session state lama tetap utuh pada semua error; socket disconnect, reset otomatis, dan resend tidak dilakukan.
5. Test deterministik mencakup code 17 tanpa resend budget, penolakan replacement tanpa reconciliasi/ID sama/nol/konfigurasi invalid, atomicity state lama, reset clock dari notification ID, reset state pada session baru, fresh allocation, dan preservasi threshold ACK custom.

Recovery code head `83468b47c0a278896e43e6c654ed9aea78c4f0a9` mempunyai batch exact-head **SUCCESS**:

| workflow | run | result |
| :--- | ---: | :--- |
| `ci-core` | `53013005308` | SUCCESS (host `164147281089`, supply-chain `164147281746`, no_std `164147281429`) |
| `ci-android-ffi` | `53013005331` | SUCCESS (job `164147266727`) |
| `ci-android-apk` | `53013005304` | SUCCESS (job `164147272910`; annotation `CI-EVIDENCE` caveat tetap dicatat) |

Hasil PR #36 dan post-merge `0fdc9eb…` tetap evidence untuk head sebelumnya. Checkpoint dokumentasi-only berikutnya tidak mewarisi hasil tersebut untuk SHA-nya; evidence head dokumentasi final dicatat di PR/Status Board. Tidak ada live Test DC, physical-device, release, G1 completion, atau `core-wave1-ready` claim.

## Addendum — validasi body service dan receive atomik (2026-12-29)

Increment ini menutup gap concrete pada API receive tanpa menambah socket, storage, atau dispatch aplikasi.

1. `rust/stg-wire/src/service_body.rs` menyediakan `validate_service_body`. Ia memeriksa constructor yang sama dengan metadata, panjang body berbasis 4 byte sampai `MAX_MESSAGE_BODY_BYTES`, kelengkapan field, dan tidak ada trailing bytes. Vector ID service dibatasi `MAX_SERVICE_IDS` (8.192); `future_salts` memakai bare vector fixed-size 16 byte. Decoder manual yang sudah ada dipakai untuk `msgs_ack`, state/resend vectors, bad-message notifications, serta wrapper MTProto. `rpc_result` memeriksa `req_msg_id` positif sedangkan nested `Object` tetap opaque; respons `rpc_answer_unknown`/`rpc_answer_dropped_running` hanya menerima header tepat 4 byte. Container dan gzip juga memeriksa relasi outer `msg_id`/`seq_no` melalui primitive MTProto yang sudah ada.
2. Seluruh 27 entri `CONSTRUCTOR_POLICIES` memiliki cabang validator. Constructor unknown dan policy `Unverified` tetap ditolak oleh `validate_incoming_seq_no` sebelum body diproses. `bad_msg_notification` dan `bad_server_salt` memakai planner existing untuk menolak kode yang belum didukung; validator tidak mengubah salt, sesi, atau resend.
3. Nested application `Object` pada `rpc_result`, `msg_copy`, container, dan gzip tetap opaque pada layer ini. Wrapper divalidasi secara struktural, tetapi constructor-aware application dispatch masih harus dilakukan caller. Ini bukan klaim constructor-by-constructor end-to-end Issue #9.
4. `SessionOwner::receive` sekarang meng-clone `ServerTime`, `ReplayTracker`, dan `AckBatcher`, menjalankan observasi clock → window → replay → ACK pada clone, lalu meng-assign ketiganya hanya setelah semua langkah sukses. Perubahan ini sengaja menggantikan behavior lama yang dapat menyimpan observasi clock ketika window/replay berikutnya gagal. Urutan sukses dan kebijakan replay/time tidak diubah; duplicate masih dapat memperbaiki ACK yang hilang.
5. Test deterministik mencakup body `new_session_created`/`ping` yang valid, body terpotong, constructor mismatch, trailing data, vector dan future-salt, container/gzip, retry dengan ID yang sama setelah body gagal, serta replay `TooOld` tanpa partial state. Audit tambahan mencakup `msgs_all_info` (boxed vector, count/ID invalid, truncation), respons tanpa field, dan `rpc_result` wrapper ID dengan nested object tetap opaque. Test lama diperbaiki memakai body sesuai skema, bukan body dummy yang sebelumnya tidak divalidasi.
6. `ReplayTracker` dan `AckBatcher` hanya mendapat `Clone` untuk transaction boundary; tidak ada policy primitive yang ditulis ulang. Tidak ada dependency, schema, workflow, UI-owned path, storage, network, atau release change.

Formatter WASM telah mem-parsing source dan `git diff --check` adalah static check. Tidak ada local Cargo/Rustc build, test, Clippy, cross-compilation, physical-device verification, atau live Test DC. Code head `1cecc953c5b8b1063e1361a4509a3e2d1628f4b7` mempunyai exact-head **SUCCESS** (core `53036632850`, FFI `53036632746`, APK `53036632590`); hasil untuk checkpoint dokumentasi-only dicatat terpisah dan tidak diwariskan lintas SHA. Live Test DC tetap memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval. Tidak ada merge, G1 completion, release, atau `core-wave1-ready` claim.
