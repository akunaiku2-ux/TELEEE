# Event, error, log, dan diagnostik — G0 0.3.0

Status: **G0 contract `0.3.0` — static review; exact-head CI/tag evidence is recorded
separately in Status Board #2; UI acknowledgment remains Issue #4/G4. Event bus dan
allowlist redactor `NotImplemented` (target G3/G5)**. Tag
`core-contract-v0.3.0` menunjuk `a725dc8` dan tidak dipindahkan oleh koordinasi berikutnya.
Tanggal: 2026-12-30 UTC.

Tidak ada event yang dipancarkan, tidak ada persistent outbox/acknowledgement, dan
tidak ada ring buffer/redaktor yang sudah berjalan pada scaffold aktual. Tabel di
bawah adalah kontrak yang harus dipenuhi sebelum fitur diekspos; keberadaan tabel
bukan bukti implementasi atau delivery.

## 1. Error stabil dan metadata

Setiap `CoreError` mempunyai `ErrorInfo { code, retry, action }`; setiap `StgError`
mempunyai `FfiErrorInfo` dengan field owned yang sama. `retry` bernilai `yes`, `no`,
`conditional`, atau `after_delay`. `action` adalah token stabil, bukan kalimat UI.

| Kode | Makna | Retry | Action stabil | Pemetaan cause aktual |
| :--- | :--- | :--- | :--- | :--- |
| `NETWORK` | Koneksi/transport/TLS gagal | `yes`, backoff terbatas | `check_network` | `CoreError::Network(NetError)` |
| `RATE_LIMIT` | Server meminta jeda | `after_delay` | `wait_seconds` | `CoreError::RateLimit { seconds }`; detik dipertahankan |
| `AUTHENTICATION` | Sesi/kredensial tidak valid | `no` sebelum login ulang | `relogin` | Kategori autentikasi |
| `PERMISSION` | Izin/operasi ditolak | `no` | `check_permission` | Kategori izin |
| `NOT_FOUND` | Record tidak ada | `no` untuk request sama | `check_identity` | `ApiStoreError::NotFound` |
| `CONFLICT` | Versi/state bertentangan | `yes` setelah reload | `reload_and_retry` | `ApiStoreError::Conflict` |
| `INTEGRITY` | Hash/tag/signature/version invalid | `no` | `recover_from_last_known_good` | `CoreError::Integrity`, storage integrity |
| `CRYPTO` | Operasi kripto gagal | `no` | `do_not_fallback_plaintext` | `CoreError::Crypto(PqcError)` |
| `STORAGE_FULL` | Ruang/anggaran habis | `conditional` setelah cleanup | `free_space` | Kategori kapasitas |
| `DATABASE` | Backend storage gagal | `conditional` | `inspect_redacted_cause` | `ApiStoreError::Backend`; `Sqlite`, `Kv`, `Io`, `Runtime` |
| `READ_ONLY` | Mode safe read-only | `no` untuk write | `explicit_mode_change` | `ApiStoreError::ReadOnly` |
| `CANCELLED` | Operasi dibatalkan | `yes` sebagai operasi baru | `start_new_operation` | `ApiStoreError::Cancelled`; bukan kegagalan data |
| `INVALID_ARGUMENT` | Masukan tidak valid | `no` | `fix_input` | `ApiStoreError::InvalidArgument` |
| `UNSUPPORTED` | Fitur/target/schema tidak didukung | `no` | `use_another_feature` | `BackendStoreError::UnsupportedSchemaVersion` |
| `NOT_IMPLEMENTED` | Operasi belum ada | `no` | `do_not_assume_success` | `CoreError::NotImplemented { operation, target_wave }` |
| `INVALID_STATE` | Transisi engine/objek ilegal | `no` | `check_lifecycle` | `CoreError::InvalidState` |
| `INTERNAL` | Kesalahan boundary internal | `conditional` | `report_redacted_diagnostic` | Panic boundary/mutex poison/internal |

`BackendStoreError::Integrity` memetakan ke `INTEGRITY`, bukan `DATABASE`.
`BackendStoreError::UnsupportedSchemaVersion` memetakan ke `UNSUPPORTED`.
Cause tetap tersedia pada varian wrapper core (`Network`, `Crypto`, `Storage`,
`Backend`), tetapi string backend mentah tidak diekspor ke FFI.

### Error internal crate

Error crate lain tetap mempunyai enum sendiri dan dikonversi ke kategori stabil saat
melintasi facade. Pemetaan minimum:

| Sumber | Contoh cause | Kategori |
| :--- | :--- | :--- |
| `stg-store-api::StoreError` | `NotFound`, `Conflict`, `Integrity`, `ReadOnly`, `Cancelled`, `InvalidArgument`, `Backend` | Sesuai tabel di atas |
| `stg-store::StoreError` | `Sqlite`, `Kv`, `Io`, `Runtime`, `Integrity`, `UnsupportedSchemaVersion` | `DATABASE`, `INTEGRITY`, atau `UNSUPPORTED` |
| `stg-net::NetError` | `Tls`, `EmptyRoots` | `NETWORK` |
| `stg-pqc::PqcError` | mismatch secret, non-contributory secret, sign/verify gagal | `CRYPTO` |
| `stg-tl::TlError` | EOF, panjang/depth/vector/konstruktor/type invalid | `INVALID_ARGUMENT` atau `INTEGRITY`, tergantung konteks |
| `stg-wire::WireError` | panjang/padding/packet/buffer/quick ACK tidak didukung | `INVALID_ARGUMENT`, `UNSUPPORTED`, atau `NETWORK` saat transport aktif |
| `stg-lab::LabError` | eksperimen/transisi/diagnostic/live probe | `INVALID_ARGUMENT`, `INVALID_STATE`, `NETWORK`, atau `NOT_IMPLEMENTED` dengan operation/`target_wave` |
| `stg-chat::ChatError` | messaging/Ghost Chat belum tersedia | `NOT_IMPLEMENTED` dengan operation/`target_wave = G3` |
| `stg-downloader::DownloadError` | torrent transfer belum tersedia | `NOT_IMPLEMENTED` dengan operation/`target_wave = G2` |
| `stg-stream::StreamError` | loopback range server belum tersedia | `NOT_IMPLEMENTED` dengan operation/`target_wave = G2` |
| `stg-probe::ProbeError` | live probe belum tersedia | `NOT_IMPLEMENTED` dengan operation/`target_wave = G1` |

Konversi harus ekshaustif dan tidak boleh membuang detail yang diperlukan untuk
retry (`RateLimit.seconds`, `NotImplemented.operation`, `NotImplemented.target_wave`).
Detail yang berpotensi berisi rahasia tidak boleh ditulis ke event/log.

Stub internal G0 mempunyai target eksplisit: chat `G3`, downloader/torrent `G2`,
stream/loopback `G2`, dan live Test DC pada lab/probe `G1`. Setiap stub mengembalikan
error bertipe dengan operation dan `target_wave`; tidak ada stub yang mengembalikan
hasil sukses atau membuka jaringan.

## 2. Katalog event

Semua payload menggunakan identifier/handle opaque dan metadata; tidak ada objek
besar atau secret. `Wajib sampai` berarti persistent outbox + acknowledgement +
at-least-once delivery dengan idempotensi efek bisnis. `Best effort` berarti boleh
dibuang saat proses/buffer penuh. Frekuensi maksimum adalah batas desain, bukan
bukti bahwa emitter sudah ada.

| Event | Payload minimum | Pemicu | Frekuensi / penggabungan | Delivery | Status implementasi |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `EngineStateChanged` | engine state lama/baru | lifecycle transition | 1 per transisi; tidak digabung | Wajib sampai | `NotImplemented G3`; event bus belum ada |
| `SelfCheckCompleted` | tiga boolean + run ID | self-check manual selesai | 1 per permintaan; tidak digabung | Wajib sampai | `NotImplemented G3` |
| `AccountChanged` | account scope hash + perubahan | akun ditambah/pindah/read-only berubah | 1 per perubahan; boleh digabung | Wajib sampai | `NotImplemented G2/G3` |
| `AuthStateChanged` | account scope hash, auth state, tindakan | login/logout/sesi berubah | 1 per transisi; tidak digabung | Wajib sampai | `NotImplemented G1/G2` |
| `ConnectionStateChanged` | DC logical ID, environment, state, reason code | koneksi/jaringan berubah | throttle 1/detik; boleh digabung | Best effort untuk progress; perubahan akhir wajib | `NotImplemented G1/G2` |
| `JobStateChanged` | job ID, state lama/baru, error code | job berubah | 1 per transisi; tidak digabung | Wajib sampai | `NotImplemented G2` |
| `TransferProgress` | job ID, byte selesai/total, laju | transfer berjalan | digabung 150–250 ms | Best effort | `NotImplemented G2` |
| `AllWorkersCooldown` | account scope hash, sisa detik | seluruh worker cooldown | 1 per cooldown; tidak digabung | Wajib sampai | `NotImplemented G2/G3` |
| `BotHealthChanged` | bot ID, health state | health berubah | sekali per perubahan; tidak digabung | Wajib sampai | `NotImplemented G2/G3` |
| `ChannelRolledOver` | channel lama/baru ID | rollover selesai | 1 per rollover | Wajib sampai | `NotImplemented G2/G3` |
| `DriveChanged` | folder/item scope hash terdampak | drive berubah | boleh digabung | Best effort untuk interim; commit akhir wajib | `NotImplemented G2` |
| `ChatMessagesChanged` | dialog ID + message ID | pesan berubah | digabung 16–33 ms | Best effort interim; commit akhir wajib | `NotImplemented G3` |
| `DialogsChanged` | dialog scope hash terdampak | dialog berubah | boleh digabung | Best effort | `NotImplemented G3` |
| `TypingChanged` | dialog ID + user ID | typing berubah | throttle; boleh dibuang | Best effort | `NotImplemented G3` |
| `SyncStatusChanged` | status, last success time, queue length | sync berubah | throttle; perubahan akhir wajib | Wajib sampai untuk status akhir | `NotImplemented G2` |
| `DeviceTrustRequested` | device ID + fingerprint | verifikasi perangkat diminta | 1 per permintaan | Wajib sampai | `NotImplemented G2` |
| `PqcAlert` | jenis + subjek opaque | alert kripto | 1 per alert | Wajib sampai | `NotImplemented G2/G3` |
| `IntegrityAlert` | item ID + jenis kerusakan | integritas gagal | 1 per kerusakan | Wajib sampai | `NotImplemented G2` |
| `StorageLow` | ruang tersisa + category | ruang rendah | digabung | Best effort | `NotImplemented G2` |
| `LabStepCompleted` | test ID, hasil, durasi | langkah lab selesai | 1 per langkah | Wajib sampai selama uji berjalan | `NotImplemented G1` |
| `RateLimit` | error code + detik | server rate limit | 1 per cooldown; tidak digabung | Wajib sampai | `NotImplemented G1/G2` |
| `Error` | kode stabil + retry/action | error boundary | throttle per kode; boleh digabung | Best effort | `NotImplemented G3` |

Urutan yang diwajibkan untuk operasi aktual: lifecycle transition menghasilkan
`EngineStateChanged` setelah state baru tersimpan di object; `self_check` menghasilkan
`SelfCheckCompleted` setelah report selesai. Pada scaffold aktual tidak ada emitter,
jadi urutan tersebut adalah kontrak future dan tidak diklaim sebagai perilaku runtime.
Event tidak boleh memicu operasi tulis secara diam-diam.

### Delivery, ordering, dan recovery

- Event wajib disimpan dalam persistent outbox sebelum acknowledgement awal; receiver
  lambat tidak boleh menyebabkan event hilang.
- Setiap event mempunyai `event_id` unik dan idempotency key efek bisnis. Restart,
  duplicate delivery, dan retry acknowledgement tidak boleh mengulang efek bisnis.
- Receiver lambat mempunyai buffer/channel terbatas; tidak ada channel async tak
  terbatas. Event progress boleh digabung, event wajib tidak boleh digabung sampai
  kehilangan transisi akhir.
- Uji wajib: receiver lambat, restart, duplicate, urutan, acknowledgement loss, dan
  process death. Uji tersebut belum dijalankan; target G3.
- Listener menggunakan ownership `Weak`/cleanup eksplisit; listener tidak boleh
  menahan engine atau account scope setelah dilepas.

## 3. Log dan allowlist redactor

Jalur target adalah `tracing -> allowlist redactor -> ring buffer terbatas`.
Field yang tidak ada dalam allowlist eksplisit **tidak ditulis**. Ring buffer memiliki
batas byte dan jumlah record; tidak ada buffer tak terbatas. Level rilis hemat.

Allowlist minimum untuk event/log operasional: `event_id`, `run_id`, `code`, `retry`,
`action`, state enum, logical DC ID, environment, job ID opaque, byte count, duration,
schema version, core version, TL layer, dan feature profile. Field lain memerlukan
review eksplisit.

Dilarang mencatat: nomor telepon penuh, kode login, password, `api_hash`, token bot,
`auth_key`, salt sesi, kunci PQC, token stream, header HTTP kustom, isi pesan, nama
file drive terenkripsi, isi clipboard, isi snapshot, atau pesan error backend mentah.
Ekspor log menampilkan pratinjau dan meminta aksi eksplisit pengguna.

**Status:** allowlist redactor, ring buffer, canary test, dan ekspor log adalah
`NotImplemented` (target G3/G5). Tidak ada klaim bahwa canary sudah lulus.

## 4. Diagnostik dan pengujian

`self_check()` aktual mengembalikan `SelfCheckReport { storage, pqc, tls }` dan hanya
valid saat engine `Ready`. Ia menjalankan diagnostic storage, deterministic PQC, dan
explicit TLS configuration secara blocking. Tidak ada live Test DC atau uji perangkat
fisik dalam report.

Summary lingkungan ter-redact untuk laporan bug adalah kontrak future: core version,
`TL_LAYER`, Android target, Rust toolchain, dan feature profile; tanpa secret, isi
database, atau payload jaringan.

| Pengujian | Status / bukti yang diperlukan |
| :--- | :--- |
| Lifecycle idempoten dan self-check hanya saat Ready | Unit test `stg-core` ada; eksekusi exact-head melalui CI |
| Metadata error dan preservation cause | Unit test `stg-core` dan `stg-ffi` ditambahkan; eksekusi exact-head melalui CI |
| RateLimit seconds, NotImplemented operation, dan target_wave dipertahankan | Unit test FFI; eksekusi exact-head melalui CI |
| Storage integrity tidak menjadi Database | Unit test core; eksekusi exact-head melalui CI |
| Receiver lambat/restart/duplicate/ordering/outbox | `NotImplemented G3`; tes integrasi wajib sebelum event diekspos |
| Secret canary di seluruh log/event/error | `NotImplemented G3/G5`; tes redaktor wajib sebelum ekspor |
| Android binding dan 16 KiB LOAD alignment | CI `ci-android-ffi` exact head; perangkat fisik tetap terpisah |
| Live Test DC | Belum dijalankan; `NotImplemented { operation, target_wave = G1 }` |

## 5. Aturan evolusi

Menambah varian enum/error/event dapat memecahkan `when` exhaustive Kotlin dan
diperlakukan sebagai perubahan breaking. Perubahan payload, ownership, delivery, atau
signature wajib didahului issue handoff, diff, alasan, migrasi, dan kenaikan versi
kontrak. Tag `core-contract-v0.1.0` tetap non-compliant dan tidak menjadi baseline
kompatibilitas yang sah.
