# Kontrak `stg-core` — G0 0.3.0

Status: **G0 contract `0.3.0` — source/contract review; exact-head CI and tag
evidence are recorded separately in Status Board #2. This is not a GitHub Release or
a claim of live/device verification.** AGENT-UI has started; the explicit core-to-UI
handoff map is in `ui-handoff-map.md`, while UI acknowledgment remains an Issue #4/G4
item rather than being invented here. `core-contract-v0.3.0` is published at `a725dc8`;
later non-contract coordination commits do not move it.
Tanggal: 2026-12-30 UTC. Versi kontrak: `0.3.0`; brand: `TELEEE`;
applicationId: `io.github.akunaiku2ux.teleee`; Rust: `1.89.0`; TL pin: `237`;
target: `aarch64-linux-android`, API minimum 26.

Dokumen ini mendokumentasikan permukaan Android kontrak `0.3.0` yang dapat dijelaskan
tanpa membaca kode Rust; pembekuan kontrak tercatat pada tag `core-contract-v0.3.0`.
Permukaan internal 19 crate diinventaris di bagian akhir; internal API bukan API Android
yang sudah tersedia.
Operasi yang belum diekspos ditandai `NotImplemented { operation, target_wave }`
dengan target `Gx` dan tidak boleh dilaporkan sebagai sukses.

## 1. Notasi dan aturan bersama

- `Result<T, E>` berarti operasi dapat gagal dengan `CoreError`/`StgError`;
  kategori dan metadata-nya mengikuti `events-and-errors.md`.
- **Local**: sinkron, dapat dipanggil dari thread pemanggil; tidak membuka socket;
  tidak memiliki pembatalan asynchronous. Idempotensi hanya dinyatakan per operasi.
- **Blocking**: sinkron dan memblokir; Kotlin wajib memanggilnya pada worker thread,
  bukan UI thread. Pembatalan belum tersedia pada G0; retry adalah retry manual.
- **Future**: tanda tangan target, belum diekspos. Operasi panjang menggunakan job
  dan cancellation token; panggilan Kotlin berada pada coroutine/worker. Handle,
  FD, buffer, dan listener dimiliki sesuai baris operasi. `NI-Gx` berarti
  `NotImplemented { operation, target_wave }` dengan target gelombang `Gx`, bukan implementasi.
- Secara default future operasi tidak idempoten kecuali baris menyatakan
  `idempotent`; retry hanya aman setelah identitas operasi dan state persisten
  direkonsiliasi. Event yang tidak disebut berarti tidak ada event saat ini.
- Tidak ada operasi yang mengembalikan data palsu, membuka jaringan secara diam-diam,
  atau memindahkan rahasia ke log/event/error.

## 2. Permukaan aktual `stg-core`

### 2.1 Engine, versi, dan diagnostic

| Operasi dan parameter | Tujuan / kembalian | Error | Thread; pembatalan; idempotensi | Event dan kepemilikan |
| :--- | :--- | :--- | :--- | :--- |
| `Engine::new()` | Membuat engine `New`; tidak membuka resource | Tidak ada error | Local; tidak dapat dibatalkan; konstruksi baru | Tidak ada event; engine dimiliki pemanggil |
| `initialize()` | `New -> Ready`; lokal saja, tanpa jaringan | `InvalidState` pada `Stopped` | Local; non-cancelable; idempotent pada `Ready` | `EngineStateChanged` direncanakan, belum dipancarkan; tidak ada resource baru |
| `shutdown()` | Semua state menjadi `Stopped`; tidak menghapus akun/data | Tidak ada error pada core | Local; non-cancelable; idempotent, termasuk dua kali | `EngineStateChanged` direncanakan, belum dipancarkan; data tetap dimiliki storage |
| `state()` | Mengembalikan `EngineState::{New, Ready, Stopped}` | Tidak ada error | Local; non-cancelable; aman diulang | Tidak ada event; tidak ada resource |
| `version_info()` | `VersionInfo { core_version, pinned_tl_layer, android_target, rust_toolchain }` | Tidak ada error | Local; non-cancelable; idempotent | Tidak ada event; record owned di FFI |
| `connection_status()` | `ConnectionStatus { dc_id, clock_skew_ms, substate }`; awal `NotConnected` dengan field opsional `None` | Snapshot tidak valid: `InvalidArgument`; snapshot non-disconnected pada engine yang bukan `Ready`: `InvalidState` | Local; non-cancelable; snapshot dibaca tanpa membuka socket | Tidak ada event; producer transport/session wajib menyediakan nilai terverifikasi |
| `self_check()` | Menjalankan diagnostic storage, PQC, TLS; `SelfCheckReport { storage, pqc, tls }` | `InvalidState` jika bukan `Ready`; `Backend`, `Crypto`, atau `Network` sesuai cause | **Blocking**; worker saja; non-cancelable G0; retry manual | `SelfCheckCompleted` direncanakan, belum dipancarkan; temporary storage dihapus pada sukses, dipertahankan untuk diagnosis pada kegagalan |

`initialize()` tidak menyuntikkan master key, tidak melakukan login, dan tidak
mengubah snapshot koneksi dari `NotConnected`. `connection_status()` adalah
snapshot diagnostik terpisah: `dc_id` adalah logical DC 1..=5, `clock_skew_ms`
alah server-minus-SNTP/local-reference dalam milidetik atau `None`, dan `substate` adalah
`NotConnected`, `Handshaking`, `Initializing`, atau `Ready`. Snapshot hanya
dapat diisi oleh producer transport/session yang terverifikasi; metode ini tidak
membuka socket atau membuktikan koneksi live. Shutdown membersihkan snapshot.
API `inject_master_key` serta notifikasi latar depan/jaringan/daya adalah future
operasi pada bagian 4. `self_check()` tidak menjalankan live Test DC dan tidak
memeriksa perangkat fisik.

### 2.2 Lifecycle dan proses Android

| Situasi | Perilaku wajib | Status |
| :--- | :--- | :--- |
| Engine baru / proses baru | State `New`; initialize diperlukan sebelum self-check | Tersedia untuk lifecycle lokal |
| Aplikasi ke latar belakang | Core tidak mengelola service/izin/notifikasi; state tetap sampai shutdown | Notifikasi future `NI-G3` |
| WorkManager/foreground service membangunkan proses | Tidak ada recovery job yang diklaim; proses baru dimulai dari state persisten setelah implementasi | Recovery `NI-G2` |
| Proses dimatikan sistem | Tidak mengandalkan callback shutdown; job non-terminal harus direkonsiliasi saat startup | Recovery `NI-G2` |
| Jaringan berubah | Core tidak memiliki socket saat ini; notifikasi future akan menutup socket basi | `NI-G1/G2` |
| Master key disuntikkan | Belum ada API suntik key; key tidak boleh masuk record/error/event | `NI-G2` |
| `shutdown()` dua kali | Idempoten; state `Stopped`; initialize sesudahnya `InvalidState` | Tersedia dan diuji unit |

### 2.3 Error dan metadata

`CoreError::info()` mengembalikan `ErrorInfo { code, retry, action }`. Kode stabil:
`NETWORK`, `RATE_LIMIT`, `AUTHENTICATION`, `PERMISSION`, `NOT_FOUND`, `CONFLICT`,
`INTEGRITY`, `CRYPTO`, `STORAGE_FULL`, `DATABASE`, `READ_ONLY`, `CANCELLED`,
`INVALID_ARGUMENT`, `UNSUPPORTED`, `NOT_IMPLEMENTED`, `INVALID_STATE`, `INTERNAL`.
`retry` bernilai `yes`, `no`, `conditional`, atau `after_delay`; `action` adalah token
pemulihan stabil. Teks UI dilokalkan oleh AGENT-UI. `CoreError::RateLimit` mempertahankan
`seconds`; `CoreError::NotImplemented { operation, target_wave }` mempertahankan operation
serta gelombang target. Konversi ke FFI tidak boleh membuang field tersebut.

Cause aktual dipertahankan pada `CoreError::Network(NetError)`,
`CoreError::Crypto(PqcError)`, `CoreError::Storage(ApiStoreError)`, dan
`CoreError::Backend(BackendStoreError)`. Kategori storage diturunkan dari cause;
tidak semua storage error lagi menjadi `Database`. FFI hanya mengekspor metadata
stabil, bukan string backend mentah.

## 3. Batas resource dan kepemilikan aktual

| Area | Batas / aturan | Status dan bukti |
| :--- | :--- | :--- |
| TL | Maksimum 16 MiB per nilai, kedalaman 64, vector 1.000.000 elemen; checked arithmetic dan `try_reserve` | Primitive/test statis; typed field serializer G1 |
| Transport | Packet maksimum 16 MiB dan aggregate decoder 16 MiB; Abridged/Intermediate/Padded Intermediate framing saja | Sans-I/O dan test; encryption/socket/live transport G1 |
| Store API | Cursor/item ID 16 byte; halaman katalog 1.000; session/vault value 1 MiB; delta 1.000 entry/16 MiB | Trait dan batas; backend penuh G2 |
| Stream | Read-ahead maksimum 1 MiB; offset+length checked | Aritmetika/budget; socket/handle G2 |
| Downloader | Segment count 1–16; range checked; torrent umum `NotImplemented` | Primitive/spike; transfer G2 |
| Transfer global | Sasaran 64 MiB untuk buffer/frame/antrian/reorder; cache chunk 32 MiB per file dengan batas total | Desain, bukan benchmark perangkat |
| Argon2id | Tidak lebih dari satu operasi berat bersamaan; parameter sesuai RAM dan disimpan di header | Belum diimplementasikan G2 |
| FD/ByteBuffer/stream/listener | Tidak diekspos pada permukaan aktual G0 | Future harus menggunakan ownership eksplisit pada bagian 4 |

## 4. Katalog operasi masa depan BAB 32

Semua baris berikut adalah **target kontrak**, bukan simbol yang sudah tersedia.
`NI-Gx` wajib menjadi `NotImplemented { operation, target_wave }` ketika stub diekspos; setelah
implementasi, error yang mungkin adalah subset dari tabel error stabil ditambah
error khusus yang ditulis pada baris. Kecuali dinyatakan lain, future operasi
menggunakan worker/coroutine, cancellation token/job, ownership handle/job, dan
tidak idempoten. Event di bawah adalah event yang wajib dirancang; delivery-nya
masih mengikuti status event bus pada `events-and-errors.md`.

### 4.1 Engine dan akun — target G1–G3

**Rekonsiliasi G1 FFI (komentar UI `8238641814`, ADR-0027):** empat method FFI aktual menggunakan bentuk berikut pada permukaan native. Bentuk target-only lama di bawahnya tetap
menjadi catatan histori untuk core, tetapi tidak dipakai untuk signature FFI saat ini.
Implementasi protokol login masih `NI-G1`; yang diekspos sekarang hanyalah stub bertipe.

| Operasi; parameter → kembalian | Error khusus | Event; cancel/idempotensi/ownership; status |
| :--- | :--- | :--- |
| `list_accounts() -> Vec<AccountRef>` | `Database` | `DialogsChanged` tidak berlaku; baca lokal, idempotent; `NI-G2` |
| `add_account(AccountInput) -> AccountRef` | `Authentication`, `Conflict` | `AccountChanged`; token/job; tidak idempoten; `NI-G2` |
| `switch_account(AccountRef) -> ()` | `NotFound`, `InvalidState` | `AccountChanged`; lokal; idempotent jika akun sama; `NI-G2` |
| `logout_account(AccountRef) -> ()` | `Authentication`, `Network` | `AuthStateChanged`; job cancelable; tidak idempoten; `NI-G1/G2` |
| `delete_account_data(AccountRef) -> ()` | `ReadOnly`, `Database` | `AccountChanged`; memerlukan konfirmasi; tidak idempoten; `NI-G2` |
| `set_safe_read_only(AccountRef, bool) -> ()` | `ReadOnly`, `InvalidArgument` | `AccountChanged`; lokal; idempotent; `NI-G2` |
| `start_phone_login(phone_e164: String) -> LoginChallenge` | `Authentication`, `Network`, `RateLimit` | `AuthStateChanged`; job cancelable; tidak idempoten; `NI-G1` (FFI stub aktual) |
| `verify_login_code(challenge: String, code: String) -> LoginOutcome` | `Authentication`, `InvalidArgument`, `RateLimit` | `AuthStateChanged`; code secret tidak disimpan/log; challenge id tetap owned caller; `NI-G1` (FFI stub aktual) |
| `resend_login_code(challenge: LoginChallenge) -> ()` | `Authentication`, `RateLimit` | `AuthStateChanged`; cancelable; tidak idempoten; `NI-G1` |
| `submit_login_password(challenge: String, password: String) -> Authenticated` | `Authentication` | `AuthStateChanged`; secret tidak disimpan/log; `NI-G1` (FFI stub aktual) |
| `start_qr_login() -> QrChallenge` | `Network`, `Authentication` | `AuthStateChanged`; cancelable; `NI-G1` (FFI stub aktual) |
| `refresh_qr_login(challenge: QrChallenge) -> QrChallenge` | `Authentication`, `RateLimit` | `AuthStateChanged`; cancelable; tidak idempoten; `NI-G1` |
| `cancel_qr_login(challenge: QrChallenge) -> ()` | `InvalidState` | `AuthStateChanged`; idempotent; `NI-G1` |
| `login_bot(token: BotTokenInput) -> AccountRef` | `Authentication`, `RateLimit` | `AuthStateChanged`; token tidak dicatat; `NI-G1` |
| `network_changed(NetworkProfile) -> ()` | `Network` | `ConnectionStateChanged`; lokal; idempotent untuk profil sama; `NI-G1/G2` |
| `inject_master_key(account: AccountRef, key: SecretInput) -> ()` | `Crypto`, `InvalidArgument`, `InvalidState` | Tidak ada event berisi key; key di-zeroize setelah digunakan; tidak idempoten; `NI-G2` |
| `foreground_changed(is_foreground: bool) -> ()` | `InvalidState` | `ConnectionStateChanged`; lokal; idempotent; `NI-G3` |
| `memory_pressure(level: MemoryPressure) -> ()` | `InvalidArgument` | `StorageLow`; lokal; idempotent; cache ownership core; `NI-G2` |
| `power_status_changed(status: PowerStatus) -> ()` | `InvalidArgument` | Tidak ada event wajib; lokal; idempotent; `NI-G3` |

Untuk permukaan FFI G1, `LoginChallenge` adalah record opaque `{ id: String }` yang
owned caller; continuation method menerima `id` sebagai `String` apa adanya. `CodeInput`
dan `SecretInput` pada catatan target lama tidak dipakai untuk signature FFI verify/
password saat ini, tetapi OTP/password tetap hanya boleh hidup di memori yang diperlukan
dan tidak boleh masuk log, event, atau error. `LoginOutcome` mempunyai varian
`PasswordRequired` dan `Authenticated { account_ref: String }`; password login
mengembalikan record `Authenticated` yang UI map ke varian tersebut. QR memakai
`QrChallenge` dengan `login_url` dan `expires_in_seconds: u32`; core tidak menganggap
token QR sebagai nama operasi atau target wave.

Tipe auth G1 berikut membedakan permukaan FFI aktual dari catatan target-only histori:

| Tipe | Bentuk dan status |
| :--- | :--- |
| `LoginChallenge` | FFI record aktual `{ id: String }`; opaque, owned caller |
| `LoginOutcome` | FFI enum aktual: `PasswordRequired` atau `Authenticated { account_ref: String }` |
| `Authenticated` | FFI record aktual `{ account_ref: String }`; UI map ke varian terautentikasi |
| `QrChallenge` | FFI record aktual `{ login_url: String, expires_in_seconds: u32 }` |
| `PhoneInput` (histori target) | `phone: String`, `environment: Environment`; tidak dipakai untuk signature FFI `start_phone_login` saat ini |
| `CodeInput` (histori target) | `code: String`; tidak dipakai untuk signature FFI verify saat ini; secret tetap di-zeroize |
| `SecretInput` (histori target) | `value: String`; tidak dipakai untuk signature FFI password saat ini; secret tetap di-zeroize |
| `LoginResult` (histori target) | Nama lama untuk `LoginOutcome`; tidak pernah mengembalikan sesi palsu |

### 4.2 Drive — target G2–G3

Semua operasi drive memakai `AccountRef` dan item ID 16 byte; hasil daftar ber-halaman
mempunyai `next_cursor`. Operasi tulis memerlukan mode akun yang tidak read-only.

| Operasi; parameter → kembalian | Error khusus | Event; cancel/idempotensi/ownership; status |
| :--- | :--- | :--- |
| `list_folder(folder: ItemRef, filter: FolderFilter, cursor: Option<Cursor>, limit: usize) -> CatalogPage` | `NotFound`, `InvalidArgument`, `Database` | `DriveChanged` boleh digabung; baca idempotent; `NI-G2` |
| `get_item(item: ItemRef) -> DriveItem` | `NotFound`, `Database` | Tidak ada event; baca idempotent; `NI-G2` |
| `breadcrumb(item: ItemRef) -> Vec<DriveItem>` | `NotFound`, `Integrity` | Tidak ada event; baca idempotent; `NI-G2` |
| `search(query: SearchQuery, cursor: Option<Cursor>) -> CatalogPage` | `InvalidArgument`, `Database` | `DriveChanged` boleh digabung; baca idempotent; `NI-G2` |
| `create_folder(parent: ItemRef, title: String) -> ItemRef` | `ReadOnly`, `Conflict` | `DriveChanged`; job; tidak idempoten; `NI-G2` |
| `rename_item(item: ItemRef, title: String) -> ()` | `ReadOnly`, `Conflict` | `DriveChanged`; job; tidak idempoten; `NI-G2` |
| `move_item(item: ItemRef, destination: ItemRef) -> ()` | `ReadOnly`, `Conflict`, `Integrity` | `DriveChanged`; job; tidak idempoten; `NI-G2` |
| `copy_item(item: ItemRef, destination: ItemRef) -> ItemRef` | `ReadOnly`, `StorageFull` | `DriveChanged`; job; tidak idempoten; `NI-G2` |
| `bookmark_item(item: ItemRef, pinned: bool) -> ()` | `ReadOnly` | `DriveChanged`; lokal; idempotent; `NI-G2` |
| `pin_offline(item: ItemRef, enabled: bool) -> ()` | `ReadOnly`, `StorageFull` | `DriveChanged`; job; idempotent untuk nilai sama; `NI-G2` |
| `trash_item(item: ItemRef) -> TrashReceipt` | `ReadOnly`, `Conflict` | `DriveChanged`; job; tidak idempoten; `NI-G2/G3` |
| `restore_item(receipt: TrashReceipt) -> ()` | `ReadOnly`, `Conflict` | `DriveChanged`; job; tidak idempoten; `NI-G2/G3` |
| `purge_item(item: ItemRef) -> PurgeReceipt` | `ReadOnly`, `Conflict` | `DriveChanged`; job cancelable sampai remote delete; `NI-G3` |
| `cancel_purge(receipt: PurgeReceipt) -> ()` | `InvalidState`, `ReadOnly` | `DriveChanged`; idempotent sebelum remote delete; `NI-G3` |
| `upload_from_fd(account: AccountRef, uri: UriInput, parent: ItemRef) -> JobRef` | `Permission`, `StorageFull`, `Network` | `JobStateChanged`, `TransferProgress`; FD dimiliki caller sampai job selesai; `NI-G2` |
| `download_to_fd(job: JobRef, uri: UriInput) -> ()` | `Permission`, `Integrity`, `Network` | `JobStateChanged`, `TransferProgress`; FD dimiliki caller; `NI-G2` |
| `verify_transfer(job: JobRef) -> VerificationReport` | `Integrity`, `InvalidState` | `IntegrityAlert` pada kerusakan; idempotent baca; `NI-G2` |
| `list_versions(item: ItemRef, cursor: Option<Cursor>) -> VersionPage` | `NotFound`, `Database` | Baca idempotent; `NI-G2` |
| `rollback_version(item: ItemRef, version: u64) -> ()` | `ReadOnly`, `Conflict`, `Integrity` | `DriveChanged`; job; tidak idempoten; `NI-G2` |
| `set_retention(item: ItemRef, policy: RetentionPolicy) -> ()` | `ReadOnly`, `InvalidArgument` | `DriveChanged`; lokal; idempotent; `NI-G2` |
| `enable_drive_encryption(account: AccountRef, enabled: bool) -> ()` | `Crypto`, `ReadOnly` | `PqcAlert`; memerlukan master key; `NI-G2` |
| `share_folder(folder: ItemRef, recipient: RecipientRef) -> EnvelopeRef` | `Crypto`, `Permission` | `PqcAlert`; envelope owned caller; `NI-G2/G3` |
| `receive_envelope(envelope: EnvelopeInput) -> FolderRef` | `Crypto`, `Integrity` | `PqcAlert`; tidak idempoten; `NI-G3` |
| `rotate_keys(scope: KeyScope) -> RotationReceipt` | `Crypto`, `Conflict` | `PqcAlert`; job; tidak idempoten; `NI-G2/G3` |
| `export_pqkb(scope: KeyScope) -> EncryptedBytes` | `Crypto`, `Permission` | Tidak ada event; byte buffer owned caller; `NI-G2` |
| `import_pqkb(bytes: EncryptedBytes) -> KeyScope` | `Crypto`, `Integrity` | `PqcAlert`; direct ByteBuffer future; `NI-G2` |
| `manage_channel(channel: ChannelRef, action: ChannelAction) -> ()` | `Permission`, `Conflict` | `ChannelRolledOver` bila relevan; job; `NI-G2/G3` |
| `rollover_channel(channel: ChannelRef) -> ChannelRef` | `Permission`, `Conflict`, `Network` | `ChannelRolledOver`; job; tidak idempoten; `NI-G2/G3` |
| `start_scanner(scope: ScanScope) -> JobRef` | `ReadOnly`, `StorageFull` | `JobStateChanged`; job; `NI-G2` |
| `pause_scanner(job: JobRef) -> ()` | `InvalidState` | `JobStateChanged`; idempotent; `NI-G2` |
| `review_scan_candidate(candidate: CandidateRef, decision: ScanDecision) -> ()` | `NotFound`, `Conflict` | `DriveChanged`; tidak idempoten; `NI-G2` |
| `confirm_scan_candidate(candidate: CandidateRef) -> ()` | `ReadOnly`, `Conflict` | `DriveChanged`; job; `NI-G2` |
| `set_backup_rule(rule: BackupRule) -> ()` | `InvalidArgument`, `ReadOnly` | `DriveChanged`; lokal; idempotent; `NI-G2` |
| `add_backup_exclusion(rule: BackupRule, glob: String) -> ()` | `InvalidArgument` | `DriveChanged`; lokal; tidak idempoten; `NI-G2` |
| `preview_backup_count(rule: BackupRule) -> u64` | `InvalidArgument`, `Database` | Baca idempotent; `NI-G2` |
| `evaluate_backup_candidates(rule: BackupRule) -> CandidatePage` | `InvalidArgument`, `Database` | Baca idempotent; `NI-G2` |
| `create_note(account: AccountRef, parent: ItemRef, markdown: String) -> NoteRef` | `ReadOnly`, `StorageFull` | `DriveChanged`; job; tidak idempoten; `NI-G2` |
| `read_note(note: NoteRef, revision: Option<u64>) -> NoteData` | `NotFound`, `Integrity` | Baca idempotent; `NI-G2` |
| `save_note(note: NoteRef, markdown: String, base_revision: u64) -> u64` | `Conflict`, `ReadOnly` | `DriveChanged`; CAS; tidak idempoten; `NI-G2` |
| `list_note_revisions(note: NoteRef) -> RevisionPage` | `NotFound`, `Database` | Baca idempotent; `NI-G2` |

### 4.3 Transfer dan downloader — target G2

| Operasi; parameter → kembalian | Error khusus | Event; cancel/idempotensi/ownership; status |
| :--- | :--- | :--- |
| `list_jobs(account: AccountRef) -> JobPage` | `Database` | Baca idempotent; `NI-G2` |
| `pause_job(job: JobRef) -> ()` | `InvalidState` | `JobStateChanged`; idempotent; `NI-G2` |
| `resume_job(job: JobRef) -> ()` | `InvalidState`, `Network` | `JobStateChanged`; idempotent; `NI-G2` |
| `cancel_job(job: JobRef) -> ()` | `InvalidState` | `JobStateChanged`; cancelable; bukan kegagalan data; `NI-G2` |
| `retry_job(job: JobRef) -> JobRef` | `InvalidState`, `Conflict` | `JobStateChanged`; tidak idempoten; `NI-G2` |
| `set_job_priority(job: JobRef, priority: u8) -> ()` | `InvalidArgument` | `JobStateChanged`; idempotent; `NI-G2` |
| `set_rate_limit(job: JobRef, bytes_per_second: u64) -> ()` | `InvalidArgument` | `JobStateChanged`; idempotent; `NI-G2` |
| `add_http_url(account: AccountRef, url: UrlInput, destination: ItemRef) -> JobRef` | `InvalidArgument`, `Network`, `StorageFull` | `JobStateChanged`; SSRF guard; tidak idempoten; `NI-G2` |
| `add_magnet(account: AccountRef, magnet: MagnetInput) -> JobRef` | `InvalidArgument`, `Unsupported` | `JobStateChanged`; tidak idempoten; `NI-G2` |
| `select_torrent_file(job: JobRef, file_indices: &[usize]) -> ()` | `InvalidArgument`, `InvalidState` | `JobStateChanged`; idempotent untuk set sama; `NI-G2` |
| `set_sequential_mode(job: JobRef, enabled: bool) -> ()` | `InvalidState` | `JobStateChanged`; idempotent; `NI-G2` |
| `set_seeding_mode(job: JobRef, enabled: bool) -> ()` | `InvalidState` | `JobStateChanged`; idempotent; `NI-G2` |

### 4.4 Bot — target G2–G3

| Operasi; parameter → kembalian | Error khusus | Event; cancel/idempotensi/ownership; status |
| :--- | :--- | :--- |
| `add_bot(account: AccountRef, token: BotTokenInput) -> BotRef` | `Authentication`, `RateLimit` | `BotHealthChanged`; token tidak dicatat; `NI-G2` |
| `test_bot(bot: BotRef) -> BotHealth` | `Network`, `Authentication` | `BotHealthChanged`; job; `NI-G2` |
| `bind_bot_channel(bot: BotRef, channel: ChannelRef) -> ()` | `Permission` | `BotHealthChanged`; job; `NI-G2/G3` |
| `release_bot(bot: BotRef) -> ()` | `Permission`, `InvalidState` | `BotHealthChanged`; job hingga hak admin terproses; `NI-G3` |
| `delete_bot(bot: BotRef) -> ()` | `ReadOnly`, `Conflict` | `BotHealthChanged`; tidak idempoten; `NI-G2` |
| `set_bot_preset(bot: BotRef, preset: BotPreset) -> ()` | `InvalidArgument`, `ReadOnly` | `BotHealthChanged`; lokal; idempotent; `NI-G2` |
| `bot_stats(bot: BotRef) -> BotStats` | `NotFound`, `Database` | Baca idempotent; `NI-G2` |
| `process_pending_revokes(account: AccountRef) -> RevokeReport` | `Network`, `Permission` | `BotHealthChanged`; job ber-batas retry; `NI-G3` |

### 4.5 Stream dan cache — target G2–G3

| Operasi; parameter → kembalian | Error khusus | Event; cancel/idempotensi/ownership; status |
| :--- | :--- | :--- |
| `create_stream_url(item: ItemRef, ttl: Duration) -> StreamUrl` | `ReadOnly`, `Crypto` | Token tidak dicatat; handle owned caller; `NI-G2` |
| `revoke_stream_url(url: StreamUrl) -> ()` | `NotFound`, `InvalidState` | Tidak ada event; idempotent; `NI-G2` |
| `open_stream(url: StreamUrl) -> StreamHandle` | `Permission`, `Integrity`, `Network` | Handle/FD owned caller; `NI-G2` |
| `read_stream(handle: StreamHandle, offset: u64, length: usize) -> ByteBuffer` | `InvalidArgument`, `Integrity`, `Cancelled` | Direct ByteBuffer dimiliki caller; cancel-on-seek; `NI-G2` |
| `close_stream(handle: StreamHandle) -> ()` | `InvalidState` | Idempotent; FD ditutup sekali; `NI-G2` |
| `cache_usage(category: CacheCategory) -> u64` | `InvalidArgument` | Baca idempotent; `NI-G2` |
| `clear_cache(category: CacheCategory) -> u64` | `ReadOnly`, `StorageFull` | `StorageLow`; job; mengembalikan byte dibebaskan; `NI-G2` |

### 4.6 Chat dan Ghost Chat — target G3

| Operasi; parameter → kembalian | Error khusus | Event; cancel/idempotensi/ownership; status |
| :--- | :--- | :--- |
| `list_dialogs(account: AccountRef, cursor: Option<Cursor>) -> DialogPage` | `Database`, `Network` | `DialogsChanged`; baca idempotent; `NI-G3` |
| `list_chat_folders(account: AccountRef) -> FolderPage` | `Database` | `DialogsChanged`; baca idempotent; `NI-G3` |
| `chat_history(dialog: DialogRef, cursor: Option<Cursor>) -> MessagePage` | `NotFound`, `Network` | `ChatMessagesChanged`; baca idempotent; `NI-G3` |
| `send_message(dialog: DialogRef, input: MessageInput) -> MessageRef` | `ReadOnly`, `Network`, `RateLimit` | `ChatMessagesChanged`; `random_id` persisten; tidak idempoten; `NI-G3` |
| `reply_message(dialog: DialogRef, reply_to: MessageRef, input: MessageInput) -> MessageRef` | `ReadOnly`, `Network` | `ChatMessagesChanged`; tidak idempoten; `NI-G3` |
| `edit_message(message: MessageRef, input: MessageInput) -> ()` | `ReadOnly`, `Conflict`, `Network` | `ChatMessagesChanged`; tidak idempoten; `NI-G3` |
| `delete_message(message: MessageRef) -> ()` | `ReadOnly`, `Conflict`, `Network` | `ChatMessagesChanged`; pending delete wajib; `NI-G3` |
| `forward_message(message: MessageRef, dialog: DialogRef) -> MessageRef` | `ReadOnly`, `Network` | `ChatMessagesChanged`; tidak idempoten; `NI-G3` |
| `pin_message(message: MessageRef, pinned: bool) -> ()` | `ReadOnly`, `Permission` | `ChatMessagesChanged`; idempotent; `NI-G3` |
| `react_message(message: MessageRef, reaction: ReactionInput) -> ()` | `ReadOnly`, `Network` | `ChatMessagesChanged`; idempotent untuk reaksi sama; `NI-G3` |
| `save_draft(dialog: DialogRef, draft: DraftInput) -> ()` | `ReadOnly`, `Database` | `DialogsChanged`; lokal; idempotent; `NI-G3` |
| `mark_read(dialog: DialogRef, up_to: MessageRef) -> ()` | `ReadOnly`, `Network` | `DialogsChanged`; idempotent untuk cursor sama; `NI-G3` |
| `search_messages(dialog: DialogRef, query: SearchQuery, cursor: Option<Cursor>) -> MessagePage` | `InvalidArgument`, `Database` | Baca idempotent; `NI-G3` |
| `chat_member_info(dialog: DialogRef, member: MemberRef) -> MemberInfo` | `NotFound`, `Permission` | Baca idempotent; `NI-G3` |
| `invite_ghost(account: AccountRef, recipient: RecipientRef) -> GhostSessionRef` | `Crypto`, `Network` | `PqcAlert`; tidak idempoten; `NI-G3` |
| `accept_ghost(invitation: GhostInvitation) -> GhostSessionRef` | `Crypto`, `Integrity` | `PqcAlert`; tidak idempoten; `NI-G3` |
| `send_ghost_message(session: GhostSessionRef, input: MessageInput) -> MessageRef` | `ReadOnly`, `Crypto`, `Network` | `ChatMessagesChanged`, `PqcAlert`; tidak idempoten; `NI-G3` |
| `verify_safety_number(session: GhostSessionRef, fingerprint: Fingerprint) -> ()` | `Integrity`, `InvalidState` | `DeviceTrustRequested`; idempotent untuk fingerprint sama; `NI-G3` |
| `close_ghost_session(session: GhostSessionRef) -> ()` | `InvalidState` | `PqcAlert`; idempotent; `NI-G3` |
| `bridge_chat_drive(message: MessageRef, item: ItemRef) -> BridgeReceipt` | `ReadOnly`, `Integrity` | `DriveChanged`, `ChatMessagesChanged`; tidak idempoten; `NI-G3` |
| `shared_clipboard(session: GhostSessionRef, value: ClipboardInput) -> ()` | `Crypto`, `Permission` | Tidak ada isi clipboard pada event/log; `NI-G3` |
| `remote_command(session: GhostSessionRef, command: CommandInput) -> CommandResult` | `Crypto`, `Permission`, `InvalidArgument` | Audit ter-redact; tidak idempoten; `NI-G3` |

### 4.7 Sync, proxy, konfigurasi, dan Lab — target G1–G3

| Operasi; parameter → kembalian | Error khusus | Event; cancel/idempotensi/ownership; status |
| :--- | :--- | :--- |
| `enable_sync(account: AccountRef, enabled: bool) -> ()` | `ReadOnly`, `Crypto` | `SyncStatusChanged`; lokal; idempotent; `NI-G2` |
| `select_index_channel(channel: ChannelRef) -> ()` | `Permission` | `SyncStatusChanged`; job; `NI-G3` |
| `sync_now(account: AccountRef) -> SyncReport` | `Network`, `Conflict`, `Integrity` | `SyncStatusChanged`; job cancelable; tidak idempoten; `NI-G2` |
| `create_snapshot(account: AccountRef) -> SnapshotRef` | `StorageFull`, `Integrity` | `SyncStatusChanged`; snapshot owned caller; `NI-G2` |
| `export_snapshot(snapshot: SnapshotRef) -> EncryptedBytes` | `Crypto`, `Permission` | Direct ByteBuffer; tidak ada secret pada event; `NI-G2` |
| `import_snapshot(bytes: EncryptedBytes) -> SnapshotRef` | `Crypto`, `Integrity` | `SyncStatusChanged`; tidak idempoten; `NI-G2` |
| `manage_trusted_device(device: DeviceRef, action: TrustAction) -> ()` | `InvalidState`, `Integrity` | `DeviceTrustRequested`; transition terbatas; `NI-G2` |
| `add_proxy(account: AccountRef, proxy: ProxyInput) -> ProxyRef` | `InvalidArgument`, `Network` | Tidak ada secret/header pada event; `NI-G1/G2` |
| `test_proxy(proxy: ProxyRef) -> ProxyReport` | `Network`, `Authentication` | `LabStepCompleted`; job; `NI-G1/G2` |
| `activate_proxy(proxy: ProxyRef) -> ()` | `InvalidState`, `Network` | `ConnectionStateChanged`; idempotent; `NI-G1/G2` |
| `delete_proxy(proxy: ProxyRef) -> ()` | `ReadOnly`, `InvalidState` | `ConnectionStateChanged`; tidak idempoten; `NI-G1/G2` |
| `export_config(scope: ConfigScope) -> EncryptedBytes` | `Crypto`, `Permission` | Direct ByteBuffer; `NI-G2` |
| `import_config(bytes: EncryptedBytes) -> ConfigScope` | `Crypto`, `Integrity` | Tidak idempoten; `NI-G2` |
| `export_log(filter: LogFilter) -> LogExport` | `Permission`, `InvalidArgument` | Pratinjau dan konfirmasi eksplisit wajib; `NI-G3/G5` |
| `run_lab_test(test: LabTest, options: LabOptions) -> LabJob` | `InvalidArgument`, `Unsupported` | `LabStepCompleted`; job cancelable; `NI-G1` |
| `lab_report(job: LabJob) -> LabReport` | `NotFound`, `InvalidState` | Baca idempotent setelah selesai; `NI-G1` |

## 5. Inventaris API internal dan parity kode

Tabel berikut mencatat fungsi publik internal yang ada pada source; bukan permukaan
UniFFI. Setiap perubahan yang nantinya diekspos ke Android memerlukan handoff dan
pembaruan tabel operasi di atas.

| Crate | API publik aktual / batas | Status |
| :--- | :--- | :--- |
| `stg-tl-gen` | Parser/registry/metadata: `parse_schema`, `canonicalize_definition`, `crc32_ieee`, `validate_layer`, `profile_closure`, `transitive_closure`, `generate_registry`, `generate_constructor_metadata`, `generate_typed_metadata`, `diff_schemas`, `diff_schemas_with_required_symbols`, lookup constructor | Parser/registry/metadata tersedia; typed field constructors G1 |
| `stg-tl` | `TlType`, `TlString`, `TlReader`, `TlWriter`, `TlObject`, `TlField`, `TlGenerics`; read/write primitive, vector, object, generics, flags | Codec tersedia; I/O dan handshake tidak |
| `stg-wire` | `Decoder::{new,with_limit,with_limits,push,next_frame,buffered_len}`, `encode_abridged`, `encode_intermediate`, `encode_padded_intermediate` | Sans-I/O framing tersedia; encryption/PFS/socket G1 |
| `stg-pqc` | `diagnostic_self_check() -> PqcReport`; deterministic ML-KEM/ML-DSA/X25519 test only | Diagnostic tersedia; key management/CSPRNG/AEAD G2 |
| `stg-store-api` | `AccountScope`, `SessionStore`, `PeerAccessStore`, `UpdateStateStore`, `CatalogStore`, `KvVaultStore`, `VersionStore`, `SyncLogStore`, resource constants | Trait tersedia; concrete encrypted adapters G2 |
| `stg-store` | `open_sqlite`, `open_kv`, `diagnostic_self_check` | SQLite/FTS5 dan SurrealKV diagnostic; encrypted vault G2 |
| `stg-net` | `DcId::{production,test,get,is_test,key_exchange_id,obfuscated_handshake_id}`, `client_config`, `diagnostic_self_check` | DC identity/TLS config; socket/login G1 |
| `stg-updates` | `UpdateCursor`, `UpdatePolicy::difference_needed` | Cursor/gap policy; difference engine G2/G3 |
| `stg-botpool` | `WorkerBudget::{new,acquire,refill,available}`, `BotHealth` | Bounded budget; orchestration G2/G3 |
| `stg-drive` | `ResumeSet::{new,mark,is_complete,completed_count,is_complete_file,scope}`, `ScopedFileId` | Bounded resume primitive; drive features G2 |
| `stg-sync` | `LamportClock::{tick,observe,get}`, `DeviceTrust::{can_transition,transition}` | Lamport/trust primitive; signed sync G2 |
| `stg-stream` | `RangeSpec`, `ReadAheadBudget`, `RangeReader`, `stream_not_implemented` dengan operation/`target_wave = G2` | Range/budget primitive; loopback server G2 |
| `stg-downloader` | `SegmentCount`, `SegmentRange`, `torrent_not_implemented` dengan operation/`target_wave = G2`, isolated `diagnostic_torrent_version`/`diagnostic_tls_client` | Range/TLS spike; real transfer G2 |
| `stg-chat` | `ChatScope`, `GhostEnvelopeHeader`, `ChatOperation`, `not_implemented` dengan operation/`target_wave = G3` | Identity/envelope bounds; messaging G3 |
| `stg-lab` | `Experiment`, `diagnostic_self_check`, `pqc_self_check`, `tls_self_check`, `live_test_dc_probe` dengan operation/`target_wave = G1` | Local diagnostics; live probe typed future |
| `stg-probe` | CLI `self-check`, `pqc-bench`, Test DC operations guarded by `STG_TEST_DC_ONLY=1`; live errors membawa operation/`target_wave = G1` | Local CLI; live operations typed future |
| `stg-core` | Engine lifecycle/version/self-check dan `ErrorInfo` | Aktual pada bagian 2 |
| `stg-ffi` | `StgEngine` constructor/lifecycle/state/version/self-check | Aktual pada `uniffi-contract.md` |
| `stg-uniffi-bindgen` | `uniffi::uniffi_bindgen_main()` host CLI | Generator tersedia; binding CI harus diverifikasi |

## 6. Compatibility dan migrasi kontrak 0.3.0

Kontrak `0.3.0` menambahkan `target_wave` pada `NotImplemented` dan melengkapi
katalog operasi BAB 32. Ini adalah perubahan breaking terhadap kandidat `0.2.0`;
Issue #4 memuat diff, alasan, dan migrasi untuk handoff; `ui-handoff-map.md` adalah
peta core yang wajib disetujui pemilik UI sebelum Issue #4 ditutup. Tag
`core-contract-v0.1.0` pada `7fcc9eb` tetap **non-compliant dan tidak boleh dipakai**,
dan tag `core-contract-v0.2.0` adalah kandidat sebelumnya. Keputusan nama dan batas G0
dicatat pada ADR-0023. Tag `core-contract-v0.3.0` telah diterbitkan pada target
`a725dc8` dan tidak dipindahkan oleh commit koordinasi berikutnya. Perubahan
signature/record/enum/error/event berikutnya wajib didahului issue
`handoff:core-to-ui` + `contract-change`, diff, alasan, migrasi, dan kenaikan versi
kontrak. Run exact-head dicatat di Status Board #2; dokumen ini tidak membuat tag atau
klaim GitHub Release.
