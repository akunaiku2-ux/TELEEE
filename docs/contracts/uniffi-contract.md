# Kontrak UniFFI `stg-ffi` — G0 0.3.0

Status: **G0 contract `0.3.0` + G1 FFI auth source checkpoint — source/static review;
binding/Android exact-head CI and tag evidence are recorded separately in Status Board
#2.** AGENT-UI telah menjalankan
scaffold; handoff map ada di `ui-handoff-map.md`, sedangkan konfirmasi UI tetap Issue
#4/G4. Ini bukan GitHub Release atau klaim live/device verification. Tag
`core-contract-v0.3.0` menunjuk `a725dc8` dan tidak dipindahkan oleh koordinasi berikutnya.
Tanggal: 2026-12-30 UTC. UniFFI dikunci pada `0.32.2` untuk runtime `stg-ffi` dan
generator `stg-uniffi-bindgen`. Target hanya `arm64-v8a` /
`aarch64-linux-android`, API 26.

## 1. Object dan method aktual

`StgEngine` diekspos sebagai UniFFI object dengan constructor `new()`. Method lifecycle
dan diagnostics berikut tetap aktual. Empat method auth G1 ditambahkan sebagai stub
bertipe sesuai ADR-0027; method drive, chat, stream, raw FD, event listener, dan live
Test DC lainnya belum diekspos.

| Method | Parameter / kembalian | Error yang mungkin | Thread, pembatalan, idempotensi | Event dan ownership |
| :--- | :--- | :--- | :--- | :--- |
| `new()` | Tidak ada parameter; mengembalikan `Arc<StgEngine>` / object Kotlin | Alokasi object dapat gagal pada boundary runtime; tidak ada error domain | Konstruksi lokal; object dimiliki caller melalui handle UniFFI | Tidak ada event; engine dimiliki object |
| `initialize()` | `()` → `Result<(), StgError>` | `InvalidState` setelah `Stopped`; error internal boundary | Local; non-cancelable; idempotent pada `Ready` | `EngineStateChanged` direncanakan, belum dipancarkan |
| `shutdown()` | `()` → `Result<(), StgError>` | Error internal boundary | Local; non-cancelable; idempotent, termasuk dua kali | `EngineStateChanged` direncanakan, belum dipancarkan; data tidak dihapus |
| `state()` | `()` → `Result<String, StgError>` dengan nilai `new`, `ready`, `stopped` | Error internal boundary | Local; non-cancelable; aman diulang | Tidak ada event; string owned |
| `version_info()` | `()` → `FfiVersionInfo` | Tidak ada error domain | Local; non-cancelable; idempotent | Record owned `String`/`u32`; tidak ada event |
| `connection_status()` | `()` → `Result<FfiConnectionStatus, StgError>` | Error internal boundary / mutex poison | Local; non-cancelable; membaca snapshot tanpa socket | Record `dc_id: Option<i32>`, `clock_skew_ms: Option<i64>`, `substate` berupa enum; `None` berarti unreported |
| `self_check()` | `()` → `Result<FfiSelfCheckReport, StgError>` | `InvalidState`, `Database`/`Integrity`/`Unsupported` dari storage, `Crypto`, `Network`, `Internal` | **Blocking; worker thread wajib**; non-cancelable G0; retry manual | `SelfCheckCompleted` direncanakan, belum dipancarkan; temporary files dimiliki diagnostic |
| `start_phone_login(phone_e164)` | `String` → `Result<LoginChallenge, StgError>` | `NotImplemented(G1)` saat stub; error stabil lain setelah implementasi protokol | Worker/coroutine; tidak idempoten; phone tidak disimpan/log | `AuthStateChanged` direncanakan; challenge owned caller |
| `verify_login_code(challenge, code)` | `(String, String)` → `Result<LoginOutcome, StgError>` | `NotImplemented(G1)` saat stub; `Authentication`, `InvalidArgument`, `RateLimit` setelah implementasi | Worker/coroutine; OTP zeroized; challenge owned caller | `AuthStateChanged` direncanakan; kode tidak disimpan/log |
| `submit_login_password(challenge, password)` | `(String, String)` → `Result<Authenticated, StgError>` | `NotImplemented(G1)` saat stub; `Authentication` setelah implementasi | Worker/coroutine; password zeroized; challenge sama dengan verify | `AuthStateChanged` direncanakan; secret tidak disimpan/log |
| `start_qr_login()` | `()` → `Result<QrChallenge, StgError>` | `NotImplemented(G1)` saat stub; `Network`, `Authentication` setelah implementasi | Worker/coroutine; cancelable setelah implementasi | `AuthStateChanged` direncanakan; URL/token tidak dicatat native |

`FfiVersionInfo` berisi `core_version: String`, `pinned_tl_layer: u32`,
`android_target: String`, dan `rust_toolchain: String`.
`FfiConnectionStatus` berisi `dc_id: Option<i32>`, `clock_skew_ms: Option<i64>`,
dan `substate: FfiConnectionSubstate` (`NotConnected`, `Handshaking`,
`Initializing`, atau `Ready`). Skew memakai tanda server-minus-SNTP/local-reference.
Nilai `None` tetap `None`; tidak diubah menjadi
nol atau status ready palsu.
`FfiSelfCheckReport` hanya berisi boolean `storage`, `pqc`, dan `tls`; tidak ada
field yang menyiratkan live Test DC atau perangkat fisik telah diverifikasi.

## 2. Error dan metadata

Setiap varian `StgError` mempunyai field `info: FfiErrorInfo`:

```text
FfiErrorInfo {
    code: String,       // token stabil, contoh NETWORK, RATE_LIMIT
    retry: String,      // yes | no | conditional | after_delay
    action: String      // token tindakan pemulihan stabil
}
```

Varian: `Network`, `RateLimit { seconds }`, `Authentication`, `Permission`,
`NotFound`, `Conflict`, `Integrity`, `Crypto`, `StorageFull`, `Database`,
`ReadOnly`, `Cancelled`, `InvalidArgument`, `Unsupported`,
`NotImplemented { operation, target_wave }`, `InvalidState`, dan `Internal`; masing-masing juga
membawa `info`. `seconds`, `operation`, dan `target_wave` dipertahankan. `StgError::info()` pada
Rust mengembalikan record yang sama untuk pemeriksaan dan pengujian; field record
adalah permukaan data yang dihasilkan UniFFI.

Pemetaan dari `CoreError` memakai `ErrorInfo` sebagai sumber kategori. Cause
`Network`, `Crypto`, `Storage`, dan `Backend` tetap tersedia di core Rust, tetapi
tidak disalin sebagai string backend ke FFI. Panic pada method yang dibungkus
`boundary` ditangkap dengan `catch_unwind(AssertUnwindSafe(...))` dan dipetakan ke
`Internal`; mutex poison juga menjadi `Internal`. Profil release mempertahankan
`panic = "unwind"`.

Kotlin harus memetakan kode ke sumber daya lokalnya; core tidak mengirim kalimat
antarmuka. Error tidak boleh memuat nomor telepon, kode login, password, API hash,
token bot, auth key, salt, kunci PQC, token stream, header HTTP kustom, isi pesan,
atau nama file drive terenkripsi.

## 3. Tipe, byte buffer, listener, dan ownership

- Permukaan aktual tidak mempunyai parameter byte-slice. Karena itu belum ada
  `ByteBuffer` yang harus dialokasikan caller pada method aktual.
- Untuk operasi future yang memakai byte-slice, kontrak wajib mensyaratkan direct
  `ByteBuffer` sesuai UniFFI 0.32; buffer tetap dimiliki caller selama panggilan,
  tidak boleh dipakai setelah handle ditutup, dan tidak boleh disalin ke log/event.
- `StreamHandle`, FD, listener, dan job future mempunyai owner eksplisit pada
  `core-api-spec.md`. `close_stream` menutup FD tepat sekali; listener menggunakan
  `Weak` dan cleanup saat object dilepas; tidak ada listener aktual pada kandidat.
- `self_check` membuat temporary directory unik; sukses membersihkannya, kegagalan
  mempertahankannya untuk diagnosis. Panggilan blocking tidak boleh dijalankan di
  UI thread dan tidak boleh dianggap sebagai network probe.

### Tipe auth G1 aktual

- `LoginChallenge { id: String }`: wrapper opaque; UI meneruskan `id` apa adanya ke
  verify/password dan tidak menafsirkan/mencatat nilainya.
- `LoginOutcome`: `PasswordRequired` atau `Authenticated { account_ref: String }`.
- `Authenticated { account_ref: String }`: hasil password login; UI memetakannya ke
  varian terautentikasi `LoginOutcome`.
- `QrChallenge { login_url: String, expires_in_seconds: u32 }`: lifetime relatif untuk
  countdown UI, bukan `expires_at_unix` absolut.

Debug auth types diredaksi. Nilai challenge, OTP, password, account reference, dan URL
QR tidak boleh ditulis ke log/event/error native.

## 4. Operasi future dan status `NotImplemented`

Katalog lengkap operasi target BAB 32 terdapat pada `core-api-spec.md` bagian 4.
Baris target lainnya dengan `NI-Gx` belum diekspos dan belum diimplementasikan. Empat
method auth G1 di atas diekspos sebagai stub bertipe. Ketika stub diekspos, stub harus
mengembalikan `StgError::NotImplemented { operation, target_wave, info }` dengan
`info.code = NOT_IMPLEMENTED`; ia tidak boleh panic, mengembalikan data palsu, atau
membuka jaringan. Target gelombang terdapat pada setiap baris.

Event bus, persistent outbox, acknowledgement, listener registration, dan allowlist
redactor juga belum diimplementasikan. Kontraknya terdapat pada
`events-and-errors.md`; tidak ada klaim delivery saat ini.

## 5. Binding dan gerbang Android

Binding Kotlin harus dihasilkan dari library yang sama yang di-upload, non-kosong,
dan memuat simbol `StgEngine`, `FfiVersionInfo`, `FfiSelfCheckReport`,
`FfiErrorInfo`, `StgError`, tipe auth `LoginChallenge`/`LoginOutcome`/`Authenticated`/
`QrChallenge`, method auth G1, serta field `target_wave` (property Kotlin `targetWave`).
Workflow dirancang untuk menerbitkan `SHA256SUMS` untuk library dan file Kotlin;
artifact tersebut diverifikasi pada exact head melalui Status Board #2/PR #5; bukan
bukti perangkat fisik. Target build release adalah
arm64-v8a API 26 dengan flag linker `-Wl,-z,max-page-size=16384` dan
`-Wl,-z,common-page-size=16384`; setiap LOAD segment diperiksa minimal `0x4000`,
akhir GNU_RELRO diperiksa 16 KiB-aligned menggunakan `llvm-readelf`, bersama arsitektur
`AArch64`, simbol ekspor, checksum artifact, dan batas ukuran scaffold 64 MiB pada
ADR-0022. Pemetaan scaffold UI ke kontrak ini ada di `ui-handoff-map.md`.

CI host/Android harus membuktikan compile, test, binding generation, dan alignment
pada exact head. Binding Kotlin/JNA untuk rilis yang diperkecil serta perilaku pada
perangkat fisik belum diverifikasi dan memerlukan gate terpisah. Tidak ada klaim
live Test DC, perangkat fisik, GitHub Release, atau status `READY`/`RELEASED` dari
dokumen ini.

## 6. Compatibility dan migrasi

Penambahan empat method auth G1 dan tipenya mengikuti ADR-0027 serta komentar UI
`8238641814`; method tersebut sebelumnya tidak ada pada permukaan aktual `0.3.0`, sehingga
penambahan ini tidak mengubah signature method lifecycle yang sudah ada. Tag
`core-contract-v0.3.0` tetap tidak dipindahkan. Perubahan bentuk auth berikutnya wajib
melalui handoff/migrasi dan versi kontrak yang sesuai.

Kontrak `0.3.0` menambahkan `target_wave` pada varian `NotImplemented` dan merupakan
perubahan breaking terhadap kandidat `0.2.0`. Kotlin harus mematch field tersebut
(sebagai `targetWave`); Issue #4 memuat diff, alasan, dan migrasi, dengan peta eksplisit
pada `ui-handoff-map.md`. Tag `core-contract-v0.1.0` tetap **non-compliant, tidak boleh
dipakai, dan tidak boleh dipindahkan**. Tag `core-contract-v0.2.0` adalah kandidat
sebelumnya, bukan baseline untuk migrasi berikutnya. Nama dan batas G0 dicatat di
ADR-0023. Tag `core-contract-v0.3.0` telah diterbitkan pada target `a725dc8` dan tidak
dipindahkan oleh commit koordinasi berikutnya. Perubahan breaking berikutnya wajib
melalui issue `handoff:core-to-ui` + `contract-change` dengan diff, alasan, migrasi,
dan kenaikan versi.
