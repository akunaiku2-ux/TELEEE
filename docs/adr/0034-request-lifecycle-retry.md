# ADR-0034: Request lifecycle and bounded retry authorization

- Status: **G1 CODE CHECKPOINT — implementation and deterministic tests written. Code head `c57fa92164708732b86891aa25e9dcbe65075251` has remote CI SUCCESS (core/FFI/APK); see PR #41 for head-specific final documentation evidence. Not live-verified, not G1 complete, and not released.**
- Tanggal: 2026-12-29 UTC.
- Scope: `rust/stg-wire/src/request.rs`, the `request` export in `rust/stg-wire/src/lib.rs`, deterministic unit tests, this ADR, `docs/self-review-g1-request-lifecycle.md`, and CORE progress/specification notes. No dependency, lockfile, workflow, schema, `stg-net`, Lab/probe/core/FFI, or UI-owned path is changed.

## Konteks dan sumber

BAB 8.8 dari `docs/prompts/PROMPT-AGENT-CORE.md` mensyaratkan operasi tulis non-idempoten menyimpan `random_id` sebelum pengiriman dan memakainya kembali pada retry, serta setiap permintaan memiliki status antre, terkirim, di-ACK, dijawab, dibatalkan, atau gagal. Referensi gotd `mtproto/session.go` pada pin `fa000d40b71cadc554e5129ba2612ab11d46d9ea` menyatakan pending request dikirim ulang dengan `msg_id` dan `seqno` baru setelah boundary session reset; `failSession` memerlukan sesi/connection baru dan reconciliasi pending request.

Increment ini hanya menyediakan state machine dan authorization deterministik. Ia tidak mengimplementasikan lookup server, queue payload, socket, encryption, atau pengiriman ulang otomatis.

## Keputusan API

1. `RequestTracker` adalah tracker satu sesi dengan `max_attempts` yang disuplai caller dan batas `MAX_TRACKED_REQUESTS = 1.024` record, termasuk record terminal. Status yang didukung adalah `Queued`, `Sent`, `Acked`, `Answered`, `Cancelled`, dan `Failed`. `requests`/`pending_requests` memberi caller bounded view untuk reconciliasi disconnect; `purge_terminal` hanya menghapus record `Answered`/`Cancelled`/`Failed` secara eksplisit agar tracker tidak penuh permanen. Active records tidak dapat di-purge.
2. `enqueue` dipanggil sebelum pengiriman. `WriteOperation::SendMessage`, `SendMedia`, dan `ForwardMessages` memiliki varian `RequestKind::NonIdempotent` eksplisit; request non-idempoten wajib memiliki `random_id`, sedangkan request idempoten tidak boleh memilikinya. `enqueue_non_idempotent_with_random` dapat membuat delapan byte `random_id` melalui `RandomSource` yang disuntikkan, lalu menyimpannya sebelum metode kembali. Request ID dan random ID dideteksi duplikatnya; `Debug` meredact `random_id`.
3. `mark_sent` hanya mencatat pengiriman yang sudah dilakukan caller. Caller harus menyerahkan random ID yang sama untuk write non-idempoten dan `None` untuk idempoten. Ia memvalidasi session, bentuk client `msg_id`, dan `seq_no`; initial send mencatat satu attempt. Retry dari `Sent` atau `Acked` memerlukan authorization satu-use dan client `msg_id` yang lebih baru dalam sesi yang sama. Alokasi `seq_no` dan monotonicitas global tetap menjadi tanggung jawab `SessionOwner`/caller sesuai constructor policy; tracker tidak menerapkan global receipt monotonicity.
4. `authorize_retry` mengembalikan `Resend` atau `ReconcileRandomId`. Hanya satu authorization yang boleh pending. `confirm_random_id_reconciliation(request_id, observed_random_id, outcome)` memeriksa ID yang sama dan mencatat outcome `Found` atau `NotFound`. `Found` melarang blind retransmission; `NotFound` baru mengizinkan authorization berikutnya. Outcome `NotFound` dapat diperkuat menjadi `Found` (yang membatalkan authorization pending), tetapi `Found` tidak dapat dibalik menjadi `NotFound`. Outcome berlaku hanya untuk attempt saat itu dan direset setelah send retry, sehingga attempt berikutnya memerlukan lookup baru. Konfirmasi adalah asersi caller setelah lookup server, bukan bukti jaringan yang dibuat modul ini.
5. `mark_acked`, `mark_answered`, `mark_cancelled`, dan `mark_failed` menerapkan transisi status yang eksplisit. Transisi terminal membersihkan authorization yang masih pending sehingga retry tidak dapat dilakukan setelah request selesai/dibatalkan/gagal. Retry dari `Acked` mengembalikan status ke `Sent` sampai ACK attempt baru diterima.
6. Tracker tidak memigrasikan request lintas session. Setelah replacement session melalui `SessionOwner`, caller harus merekonsiliasi request lama dan membuat/re-enqueue request yang sesuai di tracker sesi baru dengan random ID yang sama bila diperlukan. Tidak ada reset, disconnect, salt update, atau resend implisit.

## Kegagalan dan batas bukti

- Validasi enqueue, header, status, budget, random ID, reconciliation, dan authorization gagal tertutup. Error tidak mengubah record tracker; RNG eksternal dapat sudah dikonsumsi sebelum enqueue gagal karena duplicate random ID.
- Header retry yang invalid tidak menghabuskan authorization, sehingga caller dapat memperbaiki header sebelum mencoba lagi. Authorization yang sah hanya dikonsumsi setelah `mark_sent` berhasil.
- Tracker menyimpan metadata, bukan body atau secret. Body dan persistensi pending request tetap milik caller/store; tidak ada recovery durable setelah proses mati pada increment ini. `random_id` tetap dapat diakses melalui getter yang sengaja untuk reconciliasi caller, tetapi tidak dicetak oleh `Debug`. Setelah caller sengaja `purge_terminal`, uniqueness request/random ID untuk record yang sudah dihapus menjadi tanggung jawab caller; active dan retained records tetap dilindungi duplicate check.
- Ini bukan reconciliasi server end-to-end, retransmission queue, transport migration, atau bukti live. Browser/socket/DNS, auth-key/PFS/SRP, Lab/probe/core/FFI integration, deterministic mock-server end-to-end, physical-device/release gates, dan live Test DC tetap terbuka sesuai Issue #9. Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus separate explicit approval.

## Opsi, trade-off, dan pemicu tinjau ulang

- Boolean reconciliasi ditolak karena tidak membedakan “sudah diterapkan” dari “tidak ditemukan”. Outcome eksplisit dan pemeriksaan observed random ID dipilih agar retry non-idempoten gagal tertutup.
- Antrean/queue otomatis ditolak untuk increment ini; permission satu-use dipilih agar caller tetap memegang body, fresh headers, dan keputusan jaringan. Konsekuensinya, persistence dan orkestrasi retry masih deliverable terpisah.
- Keputusan ditinjau ulang jika API operasi write berubah, jika server reconciliation membutuhkan evidence lain, jika kebijakan purge terminal berubah, atau jika durable pending-request store ditambahkan. Perubahan session/connection dan policy bad-message tetap harus diaudit bersama `SessionOwner`.

## Verifikasi deterministik yang ditulis

Test mencakup lifecycle idempoten, enumerasi pending, fresh `msg_id`, batas attempt, stable dan mismatch `random_id`, varian `SendMessage`/`SendMedia`/`ForwardMessages`, kewajiban reconciliasi non-idempoten, outcome `Found`/`NotFound` termasuk penguatan ke `Found`, retry dari `Acked`, duplicate request/random ID, invalid session/header/status/purge, cancellation yang membersihkan authorization, kegagalan RNG tanpa enqueue, batas kapasitas, dan purge terminal eksplisit. Formatter WASM telah mem-parsing/memformat source dan `git diff --check` adalah static check. Tidak ada local Cargo/Rustc build, test, Clippy, Android cross-build, atau live probe yang dijalankan.

Code head `c57fa92164708732b86891aa25e9dcbe65075251` memiliki:

- `ci-core` run `53017568000` **SUCCESS**: host job `164162443058`, supply-chain job `164162442828`, no_std job `164162443072`.
- `ci-android-ffi` run `53017567979` **SUCCESS**: job `164162442230`.
- `ci-android-apk` run `53017567938` **SUCCESS**: job `164162443524`; annotation `CI-EVIDENCE run=53017567938 test=success lint=success asmDebug=success asmRelease=success` tetap dicatat.

Head dokumentasi-only berikutnya diverifikasi secara terpisah dan hasilnya dicatat di PR #41/Status Board. Tidak ada hasil CI yang diwariskan lintas head. Tidak ada live Test DC, physical-device, release, G1 completion, atau `core-wave1-ready` claim.
