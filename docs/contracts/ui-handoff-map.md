# Core → Android UI handoff map — contract `0.3.0`

Status: **core handoff source; not an AGENT-UI acknowledgment**. Tanggal:
2026-12-29 UTC. Dokumen ini berada di area core dan tidak mengubah
`app-android/**`. PR #6 adalah bukti bahwa scaffold UI telah dijalankan, tetapi
bukan bukti bahwa pemilik UI telah menyetujui pemetaan ini. Issue #4 tetap terbuka
sampai ada PR/UI SHA, hasil test, dan konfirmasi eksplisit dari pemilik UI.

## 1. Actual UniFFI surface

Saat kontrak ini ditulis, permukaan production yang diekspos hanya:

| Kotlin/core operation | Status | Wajib diperhatikan UI |
| :--- | :--- | :--- |
| `StgEngine.new()` / `initialize()` / `shutdown()` / `state()` | tersedia | `initialize` lokal; jangan dijadwalkan sebagai login atau network probe |
| `version_info()` | tersedia | `FfiVersionInfo` berisi `coreVersion`, `pinnedTlLayer`, `androidTarget`, `rustToolchain` |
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
| `requestLoginCode(phone)` | `start_phone_login(phone: PhoneInput) -> LoginChallenge` | `G1`; simpan challenge opaque, jangan hanya menyimpan nomor telepon |
| `verifyLoginCode(phone, code)` | `verify_login_code(challenge: LoginChallenge, code: CodeInput) -> LoginResult` | `G1`; ubah signature UI agar memakai challenge; kode tidak dicatat |
| `submitTwoFactorPassword(password)` | `submit_login_password(challenge: LoginChallenge, password: SecretInput) -> AccountRef` | `G1`; challenge harus sama dengan alur verifikasi; password di-zeroize |
| `requestQrToken()` | `start_qr_login() -> QrChallenge` | `G1`; UI merender `login_url`, countdown, refresh, dan cancel dari challenge |
| `initialize()` / `versionInfo()` / `selfCheck()` | method aktual bagian 1 | bukan stub; self-check blocking di worker |
| `restartEngine()` | tidak ada operasi core terpisah | UI boleh membuat engine baru setelah `shutdown`; jangan menambahkan method core palsu |

`LoginResult.PasswordRequired` berarti lanjutkan ke 2FA dengan challenge yang sama;
`LoginResult.Authenticated(AccountRef)` berarti login berhasil. `QrChallenge` tidak
boleh direpresentasikan sebagai string token tanpa konteks challenge.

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

## 4.1 Observasi head aktual PR #6 (bukan acknowledgment)

Audit statis pada **2026-12-30 UTC** memakai PR #6 head
`0a8537f08e091d28703b3a623093ae9b92bcee94` dan merge ref CI
`0ef29cd4937edacba2904965cfe4218ae7e9ca9d` (parents `912e3b49…` dan head UI
tersebut). Temuan pada tree tersebut:

- `UniFFIGateway.kt` masih memetakan native
  `StgException.NotImplemented` menjadi `UiError.NotImplemented(..., targetWave = null)`.
- `requestLoginCode(phoneE164)` dan `verifyLoginCode(phoneE164, code)` mengembalikan
  `GatewayResult<Unit>`; tidak ada `LoginChallenge`/`LoginResult` pada signature aktual.
- `submitTwoFactorPassword(password)` tidak menerima challenge yang sama;
  `requestQrToken()` mengembalikan `String`, bukan `QrChallenge`.
- Scan source `app-android/app/src` tidak menemukan implementasi ownership FD,
  listener/`Weak`, atau raw stream. `EngineStore.kt` hanya menyebut listener sebagai
  rencana; `restartEngine()` memanggil `AutoCloseable.close()` tetapi tidak menyediakan
  bukti ownership resource kontrak. Ini bukan klaim bahwa seluruh UI bebas resource;
  ini berarti bukti yang diminta Issue #4 belum tersedia.

Karena itu observasi ini **mempertahankan Issue #4 sebagai OPEN-G4**, bukan menutupnya.
Pemilik UI harus menyediakan perbaikan dan test exact-head; core tidak mengedit file UI.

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
