# Core → Android UI handoff map — contract `0.3.0`

Status: **core handoff source; not an AGENT-UI acknowledgment**. Tanggal:
2026-12-30 UTC. Dokumen ini berada di area core dan tidak mengubah
`app-android/**`. PR #6 adalah bukti bahwa scaffold UI telah dijalankan, tetapi
bukan bukti bahwa pemilik UI telah menyetujui pemetaan ini. Issue #4 tetap terbuka
sampai ada PR/UI SHA, hasil test, dan konfirmasi eksplisit dari pemilik UI.

Head UI yang diaudit pada checkpoint ini adalah
`3a58ce8b7940bd558b0730d51231415a9f7c901b` dengan test merge
`a0b7928b3bbc1bc6047f73190c8601bb23855b19`. Pengamatan source di bawah adalah bukti
statis pada tree tersebut; hasil CI exact-head dicatat terpisah dan tidak merupakan
persetujuan UI untuk head lain.

## 1. Actual UniFFI surface

Saat kontrak ini ditulis, permukaan production yang diekspos hanya:

| Kotlin/core operation | Status | Wajib diperhatikan UI |
| :--- | :--- | :--- |
| `StgEngine.new()` / `initialize()` / `shutdown()` / `state()` | tersedia | `initialize` lokal; jangan dijadwalkan sebagai login atau network probe |
| `version_info()` | tersedia | `FfiVersionInfo` berisi `coreVersion`, `pinnedTlLayer`, `androidTarget`, `rustToolchain` |
| `connection_status()` | tersedia sebagai snapshot | mappingkan `dc_id` → `EngineSnapshot.dcId`, `clock_skew_ms` → `clockSkewMs`, dan enum `substate`; `None` tetap unreported, jangan dijadikan 0/ready |
| `self_check()` | tersedia, blocking | jalankan di worker/coroutine; report hanya `storage`, `pqc`, `tls`; bukan live Test DC |

Tidak ada production method login, drive, chat, stream, raw FD, listener, atau live
Test DC pada permukaan aktual ini. `PreviewSovereignGateway` hanya boleh berada di
source set debug; ia tidak boleh dipakai sebagai bukti implementasi production.

## 2. Error mapping yang wajib

Setiap `StgError` membawa `FfiErrorInfo` dengan field Kotlin `code`, `retry`, dan
`action`. Varian `RateLimit` mempertahankan `seconds`; varian `NotImplemented`
mempertahankan `operation` dan `target_wave`, sehingga Kotlin harus membaca
`targetWave`. **`operation` bukan target wave.** UI dilarang mengganti keduanya dengan
`null`, menebak gelombang dari nama layar, atau menganggap `NotImplemented` sebagai
sukses.

| Core error | UI behavior |
| :--- | :--- |
| `Network`, `RateLimit { seconds }` | tampilkan kode asli dan tindakan pemulihan; gunakan `seconds` untuk countdown |
| `Authentication`, `Permission`, `ReadOnly` | arahkan ke relogin, izin, atau perubahan mode eksplisit |
| `NotImplemented { operation, targetWave }` | debug-only: "belum tersedia pada build ini" beserta operation/wave; release final tidak boleh memuat stub |
| `Internal` dari panic boundary | jangan log stack/cause yang berisi secret; catat diagnostic ter-redact |

## 3. Auth mapping dari scaffold UI

Nama di kolom kiri adalah nama scaffold yang pernah diaudit pada PR #6; pemilik UI
wajib mencocokkannya dengan head UI aktual. Nama di kolom kanan adalah kontrak core
target, bukan klaim method tersebut sudah terimplementasi.

| Scaffold UI | Core target | Target wave / perubahan wajib |
| :--- | :--- | :--- |
| `requestLoginCode(phone)` | `start_phone_login(phone_e164: String) -> LoginChallenge` | `G1`; kirim `phone.e164`; simpan native `LoginChallenge.id` sebagai opaque, jangan menyimpan nomor telepon sebagai challenge |
| `verifyLoginCode(phone, code)` | `verify_login_code(challenge: String, code: String) -> LoginOutcome` | `G1`; kirim `challenge.id` dan `code.code` apa adanya; map `LoginOutcome` ke `LoginResultUi`; kode tidak dicatat |
| `submitTwoFactorPassword(password)` | `submit_login_password(challenge: String, password: String) -> Authenticated` | `G1`; kirim challenge id yang sama dan `password.reveal()`; map `account_ref` ke `LoginResultUi.Authenticated`; password di-zeroize |
| `requestQrToken()` | `start_qr_login() -> QrChallenge` | `G1`; map `login_url` dan `expires_in_seconds` ke UI `QrChallenge`; UI merender URL, countdown, refresh, dan cancel |
| `initialize()` / `versionInfo()` / `selfCheck()` | method aktual bagian 1 | bukan stub; self-check blocking di worker |
| `restartEngine()` | tidak ada operasi core terpisah | UI boleh membuat engine baru setelah `shutdown`; jangan menambahkan method core palsu |

Native `LoginOutcome.PasswordRequired` berarti lanjutkan ke 2FA dengan challenge yang
sama; native `LoginOutcome.Authenticated { account_ref }` berarti login berhasil.
Hasil `submit_login_password` adalah record `Authenticated { account_ref }`, yang UI
map ke varian terautentikasi tersebut. `QrChallenge` tidak boleh direpresentasikan
sebagai string token tanpa konteks challenge; gunakan `login_url` dan lifetime relatif
`expires_in_seconds`.

## 4. Domain mapping

| Scaffold UI / kebutuhan | Core target atau aturan |
| :--- | :--- |
| `dialogs()` | `list_dialogs(account, cursor)` — `NI-G3` |
| `jobs()` | `list_jobs(account)` — `NI-G2` |
| `drive_summary` | tidak ada operasi core satu-ke-satu; UI harus menyusun dari `list_folder`, `get_item`, dan/atau `search`, atau mengajukan `handoff:ui-to-core` |
| `gallery_items` | tidak ada operasi core satu-ke-satu; gunakan katalog drive + filter + `open_stream`/`download_to_fd` sesuai kebutuhan, atau ajukan handoff; jangan mengarang endpoint |
| `check_download_url` | validasi UI/SSRF policy sebelum `add_http_url`; bukan endpoint core terpisah |
| `clearCache()` pada cache scanner lokal | `clear_cache(category)` untuk cache core — `NI-G2`; scanner lokal UI tidak boleh mengklaim membersihkan cache core |
| master-key creation pada onboarding | `inject_master_key(account, key)` — `NI-G2`; keystore UI boleh menyimpan wrap key, tetapi bukan implementasi core key injection |

Operasi drive, transfer, chat, dan lab lainnya mengikuti nama persis pada
`core-api-spec.md` BAB 4. Setiap `NI-Gx` berarti target `NotImplemented` dengan wave
`Gx`; bukan implementasi dan bukan alasan untuk menampilkan data palsu.

## 4.1 Observasi head yang diaudit PR #6 (bukan acknowledgment)

Audit statis pada **2026-12-30 UTC** memakai PR #6 head
`3a58ce8b7940bd558b0730d51231415a9f7c901b` dan test merge
`a0b7928b3bbc1bc6047f73190c8601bb23855b19`. Head dan merge ref sebelumnya
(`0a8537f…`, `1ef2a531…`, dan run-nya) hanya histori; hasilnya tidak dipindahkan
ke head ini. Pada tree yang diaudit:

- `app-android/app/src/main/java/io/github/akunaiku2ux/teleee/core/UniFFIGateway.kt:158`
  masih memetakan native `StgException.NotImplemented` menjadi
  `UiError.NotImplemented(..., targetWave = null)`.
- `Gateway.kt` masih memakai `requestLoginCode(phoneE164)` dan
  `verifyLoginCode(phoneE164, code)` dengan `GatewayResult<Unit>`; tidak ada
  `LoginChallenge`/`LoginResult` pada signature aktual.
- `submitTwoFactorPassword(password)` tidak menerima challenge yang sama;
  `requestQrToken()` mengembalikan `String`, bukan `QrChallenge`.
- `Gateway.kt` juga membuat `targetWave` nullable dan `ErrorLocalizer.kt` mempunyai
  fallback `NOT_IMPLEMENTED_NO_WAVE`. Model error UI belum menyimpan metadata native
  `FfiErrorInfo` (`code`, `retry`, `action`); mapping harus mempertahankannya melalui
  property binding yang aktual, bukan menghapusnya.
- Hasil CI exact-head UI pada head yang sama: `ci-core` `52744651496` **FAILURE**
  (inventori workflow lama), `ci-android-ffi` `52744651420` **SUCCESS**, dan
  `ci-android-apk` `52744651403` **FAILURE** karena Gradle 9.4.1 di bawah minimum
  9.6.0. Hasil ini tidak memverifikasi CORE head mana pun.
- Scan source `app-android/app/src` tidak menemukan implementasi ownership FD,
  listener/`Weak`, atau raw stream. `EngineStore.kt` hanya menyebut listener sebagai
  rencana; `restartEngine()` memanggil `AutoCloseable.close()` tetapi tidak menyediakan
  bukti ownership resource kontrak. Ini bukan klaim bahwa seluruh UI bebas resource;
  ini berarti bukti yang diminta Issue #4 belum tersedia.
- `python3 app-android/tools/check_gates.py app-android --self-test` lulus pada tree
  tersebut, dan audit statis `verify_g0_contract.py` juga lulus. Kedua hasil itu hanya
  membuktikan gerbang statis; keduanya tidak menutup gap pemetaan di atas.

Karena itu observasi ini **mempertahankan Issue #4 sebagai OPEN-G4**, bukan menutupnya.
Pemilik UI harus menyediakan perbaikan dan test exact-head; core tidak mengedit file UI.

### Tindakan penerimaan yang wajib dari AGENT-UI

1. Ubah pemetaan native error agar `operation` dan Kotlin `targetWave` dibaca dari
   binding, tanpa `null`; pertahankan `code`, `retry`, `action`, dan `seconds`.
   Tambahkan regresi untuk varian `NotImplemented` dan `RateLimit`.
2. Ganti alur phone/code/2FA/QR dengan challenge opaque yang konsisten sesuai bagian
   3, atau pertahankan typed `NotImplemented` tanpa mengklaim implementasi. Jangan
   menyimpan atau mencatat password, kode, token, atau secret lain.
3. Sediakan bukti ownership untuk FD/listener/stream dan `AutoCloseable.close()`;
   pastikan `PreviewSovereignGateway` hanya berada di source set debug.
4. Sesuai keputusan **UI first**, AGENT-UI tidak perlu menunggu merge PR #7 untuk
   memperbaiki terhadap kontrak `0.3.0` / `a725dc8`. Selaraskan Gradle/AGP pada area
   milik UI (run APK mensyaratkan Gradle minimal 9.6.0). Setelah bukti UI lengkap dan
   keputusan PR #7, rebase branch UI ke `main` yang benar lalu jalankan batch exact-head
   `ci-core`, `ci-android-ffi`, dan `ci-android-apk`. Sertakan tautan PR, full UI SHA,
   informasi rebase/base, Run ID, hasil setiap job, dan konfirmasi eksplisit pemetaan
   serta ownership.

## 5. Bukti yang diperlukan untuk menutup Issue #4

Pemilik AGENT-UI wajib menyediakan tautan PR, full UI commit SHA, dan hasil test yang
membuktikan:

1. `UniFFIGateway`/gateway production tidak lagi memetakan error native
   `NotImplemented` dengan `targetWave = null`;
2. property Kotlin `targetWave` digunakan bersama `operation`, dan metadata
   `code`/`retry`/`action`/`seconds` dipertahankan;
3. alur phone/code/2FA/QR memakai challenge yang konsisten dan tidak mencatat secret;
4. alias tanpa padanan satu-ke-satu di atas sudah diselesaikan atau memiliki issue
   handoff yang eksplisit;
5. Preview hanya ada di debug dan tidak dipakai oleh release.

Tanpa bukti itu, dokumen ini tetap merupakan handoff core yang lengkap, bukan
persetujuan UI. CI core/Android tidak dapat menggantikan konfirmasi tersebut.
