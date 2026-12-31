# ADR-0036: Pending-request storage contract and Lab adapter

- Status: **G1 CODE CHECKPOINT — source head `92a88d0dd43d1be2b18008f229d0a88b1d78533e` has exact-head remote CI SUCCESS (core/FFI/APK). The subsequent documentation-only head is verified separately in PR #47. This is not durable production storage, not live-verified, not G1 complete, and not released.**
- Tanggal: 2026-12-29 UTC.
- Scope: `rust/stg-store-api/src/lib.rs`, `rust/stg-lab/src/pending.rs`, the `pending` export in `rust/stg-lab/src/lib.rs`, deterministic tests, this ADR, `docs/self-review-g1-pending-request-storage.md`, and CORE progress notes. No dependency, lockfile, workflow, schema, `stg-net`, probe/core/FFI, Android, or UI-owned path is changed by this increment.

## Konteks dan sumber

ADR-0034 memberikan `RequestTracker` untuk metadata lifecycle, stable `random_id`, status, dan bounded retry authorization. Tracker tersebut sengaja tidak menyimpan body, socket, encryption key, response, atau retransmission queue. `SessionStore` yang sudah ada hanya menyimpan opaque encrypted session bytes melalui `load_session`, `save_session`, dan `delete_session`; ia tidak mendefinisikan pending-request/body storage.

Referensi konseptual tetap gotd pin `fa000d40b71cadc554e5129ba2612ab11d46d9ea` untuk pending-request reconciliation pada boundary session/connection. Increment ini hanya menetapkan boundary storage yang dapat digunakan oleh caller. Ia tidak mengimplementasikan lookup server, encryption, serialization, socket I/O, automatic resend, atau exactly-once delivery.

## Keputusan API

1. `PendingRequestId` membungkus request ID nonzero `u64`, sesuai dengan identitas request yang sudah dipakai `RequestTracker`. `PendingRequestKey` menambahkan `session_id` nonzero `i64`; storage key adalah kombinasi lengkap `AccountScope + session_id + request_id`. Session ID pada key mencegah request sesi lama menimpa request sesi baru setelah penggantian sesi yang eksplisit.
2. `PendingRequestRecord` menyimpan owned encrypted bytes dan optimistic `version`. Version nol, body kosong, dan body melebihi `MAX_PENDING_REQUEST_BYTES = 1 MiB` ditolak. `Debug` hanya menampilkan version dan jumlah byte; isi encrypted bytes tidak dicetak.
3. `PendingRequestStore` menambahkan operasi `list_pending_requests`, `load_pending_request`, `create_pending_request`, `compare_and_swap_pending_request`, dan `delete_pending_request`. Listing memakai urutan deterministic `(session_id, request_id)` dalam satu scope, cursor `after` eksklusif, dan `limit` 1–256. `PendingRequestPage::next_after` adalah key terakhir yang dikembalikan hanya ketika halaman berikutnya ada; caller meneruskannya sebagai `after` tanpa duplikat/omisi. Create mengembalikan version 1 dan menolak key yang sudah ada dengan `Conflict`. CAS dan delete mensyaratkan version yang cocok; versi stale menghasilkan `Conflict`, sedangkan key yang tidak ada menghasilkan `NotFound`.
4. Kontrak menetapkan `MAX_PENDING_REQUESTS = 1.024` sebagai batas protokol tertinggi dan `MAX_PENDING_REQUEST_PAGE = 256` sebagai batas satu halaman. Adapter dapat memilih kapasitas lebih kecil secara eksplisit. Semua nilai yang melewati boundary harus sudah diserialisasi dan dienkripsi oleh caller; trait ini tidak memberikan jaminan bahwa bytes tersebut benar-benar terenkripsi.
5. `LabPendingRequestStore` mengimplementasikan kontrak dengan `Mutex<Vec<_>>` process-memory, kapasitas 64 record, owned copies, dan zeroization buffer yang disimpan melalui `Zeroizing`. Create/CAS/delete dilindungi oleh lock yang sama sehingga stale writer tidak dapat overwrite atau delete record yang lebih baru. Load mengembalikan owned `Vec` yang zeroization lifecycle-nya menjadi tanggung jawab caller, sama seperti adapter `LabSessionStore` yang sudah ada.
6. Tidak ada migrasi request lintas session yang implisit. Setelah `SessionOwner::replace_with_new_session`, caller harus merekonsiliasi request lama, membuat key baru bila diperlukan, dan hanya melakukan resend setelah authorization/budget policy yang sudah ada terpenuhi.

## Kegagalan dan batas bukti

- Validasi key, version, ukuran, duplicate, kapasitas, poisoned mutex, dan allocation failure gagal tertutup. Perubahan pada record hanya terjadi setelah validasi berhasil; overflow version ditolak sebelum buffer diganti.
- Lab adapter **bukan durable store**. Restart proses, crash consistency, encryption at rest, key management, atomic database transaction, dan recovery production masih harus diimplementasikan oleh adapter production yang terpisah. Kontrak ini tidak menutup acceptance gate durable pending-request/body storage Issue #9.
- Tidak ada serialization atau encryption codec baru yang diklaim. Body dapat berisi request, response, password, auth material, atau data sensitif lainnya; caller wajib mengenkripsi dan mengzeroize sesuai lifecycle masing-masing.
- Browser/socket/DNS, auth-key/PFS/SRP, constructor-specific seq_no/ACK/bad-message end-to-end, integrasi `SessionOwner`/`RequestTracker`, `stg-net`, Lab/probe/core/FFI, deterministic mock-server end-to-end, physical-device/release gates, dan live Test DC tetap terbuka. Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval.

## Opsi, trade-off, dan pemicu tinjau ulang

- Key tanpa session ID ditolak karena request ID hanya unik dalam tracker satu sesi; key tersebut dapat collision setelah session replacement.
- Create yang idempotent secara diam-diam ditolak karena dapat menyembunyikan duplicate request atau overwrite body. `Conflict` memaksa caller memutuskan load/reconciliation/retry secara eksplisit.
- CAS dipilih daripada last-write-wins agar stale retry/reconciliation tidak menghapus state yang lebih baru. Kapasitas Lab sengaja kecil untuk deterministic tests; batas production harus diaudit terpisah.
- Keputusan ditinjau ulang jika request identity berubah, jika session replacement memerlukan namespace tambahan, atau jika adapter durable production ditambahkan.

## Verifikasi deterministik yang ditulis

Test mencakup owned-copy behavior, isolasi account/scope dan session, duplicate create, stale CAS/delete, missing key, invalid zero key/version, empty/oversized values, capacity, replacement pada capacity, clear, redaction `Debug`, serta pagination deterministic, cursor eksklusif/akhir, isolasi scope, dan validasi limit/page. Formatter WASM telah mem-parsing/memformat source dan `git diff --check` adalah static check. Tidak ada local Cargo/Rustc build, test, Clippy, Android cross-build, physical-device test, atau live probe yang dijalankan.

Source head `92a88d0dd43d1be2b18008f229d0a88b1d78533e` memiliki exact-head remote CI **SUCCESS**:

- `ci-core` run `53031520941`: host `164208867345`, no_std `164208866698`, deny/audit `164208867163`.
- `ci-android-ffi` run `53031519107`: Android job `164208858869`.
- `ci-android-apk` run `53031519155`: Android job `164208993436`; annotation `CI-EVIDENCE run=53031519155 test=success lint=success asmDebug=success asmRelease=success` serta warning UI/Node.js tetap dicatat meskipun agregat job sukses.

Head dokumentasi-only berikutnya diverifikasi secara terpisah di PR #47/Status Board #2. Tidak ada hasil CI yang diwariskan lintas head. Tidak ada live Test DC, physical-device, release, G1 completion, merge, tag, atau `core-wave1-ready` claim pada checkpoint ini.
