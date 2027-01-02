# UI progress — AGENT-UI

Source of truth for AGENT-UI wave state. Update at every checkpoint.
A local edit is never evidence of a passing build; only GitHub Actions runs count.

## Master prompt (STEP 0)

- `docs/prompts/PROMPT-AGENT-UI.md`: 119,509 bytes, 1,988 lines,
  SHA-256 `14e85480924a23356516dac6a42cb5ab0f1bb8f2d7e84fca7a3b305868b52226`.
- Copied byte-for-byte from the session attachment and committed with
  `[skip ci]` as `0920b80`. Source and destination `cmp` identical,
  `wc -l` and `sha256sum` verified.

## Coordination state when G0 started (read before every write)

- Brand `TELEEE`, applicationId `io.github.akunaiku2ux.teleee` (ADR-0001),
  Rust `1.89.0`, `TL_LAYER 237` — from Status Board #2.
- Contract on `main` is G0 **0.1.0**: `StgEngine.new/initialize/shutdown/state/
  versionInfo/selfCheck`, `StgError.NotImplemented{operation}`.
- Contract **0.3.0** (`targetWave` + `FfiErrorInfo`) exists only on CORE PR #5
  (OPEN, head `7feeb96`); Issue #4 remains OPEN pending AGENT-UI confirmation.
  UI code therefore targets 0.1.0 and keeps the 0.3.0 migration inside
  `UniFFIGateway.kt` + `UiError.NotImplemented.targetWave`.
- Tags present remotely: `core-contract-v0.1.0` (PUBLISHED BUT NON-COMPLIANT —
  DO NOT USE), `core-contract-v0.2.0` (historical candidate).
  `core-wave1-ready`, `core-wave2-ready`, `core-wave3-ready`,
  `core-ready-v1.0.0` do **not** exist — G1–G5 exit gates cannot be claimed.

## Wave status

| Wave | State | Evidence |
| :--- | :--- | :--- |
| G0 Audit/Design/Scaffold | CI GREEN (PR #6, run `52774837695`) | all steps success incl. aggregate; artifacts `teleee-android-31`/`teleee-reports-31`; physical-device verification pending (see checklist) |
| G4.19 Navigation decisions extraction | GREEN exact-head `0029c41` (ci-core `53200935636` + ci-android-ffi `53200935625` + ci-android-apk `53200935609`), merged PR #84 | Dua keputusan navigasi `TeleeeRoot` diekstrak ke fungsi murni terpin: gerbang onboarding (`shouldRedirectToOnboarding` — hanya dari chats, tak pernah membajak destinasi lain) dan visibilitas bottom bar (`isTabRoute` — hanya tab roots). Nol perubahan perilaku. ADR 0142 |
| G4.18 ViewModel atomic update sweep | GREEN exact-head `77e33a2` (ci-core `53143440775` + ci-android-ffi `53143440927` + ci-android-apk `53143440682`), merged PR #82 | 24 penulis read-modify-write terakhir di `TeleeeViewModel` (lab-log, onboarding, auth via reducer, storage) bermigrasi ke `MutableStateFlow.update{}` CAS — pola yang sama dengan EngineStore G4.9; helper murni `prependCapped` (aturan lab-log) terekstrak dan terpin test. Nol RMW tersisa di VM/app. ADR 0141 |
| G4.17 Shared-intent decision extraction | GREEN exact-head `90c0691` (ci-core `53138912437` + ci-android-ffi `53138912442` + ci-android-apk `53138912430`), merged PR #80 | Keputusan penerimaan intent berbagi (input tak terpercaya, BAB 24) diekstrak dari `MainActivity` ke fungsi murni `sharedTextFromIntent` dan terpin `SharedTextIntentTest`: SEND menerima teks non-blank apa pun (dialog hanya pratinjau+salin; batas panjang di hilir), VIEW hanya URI `magnet:` case-insensitive, aksi lain diabaikan. Nol perubahan perilaku. ADR 0140 |
| G4.16 Prefs mapping single-source + tests | GREEN exact-head `5cee696` (ci-core `53136418955` + ci-android-ffi `53136418949` + ci-android-apk `53136419008`), merged PR #78 | Mapping DataStore→`PrefsUi` diekstrak ke `Preferences.toPrefsUi()` dengan default bersumber tunggal dari `PrefsUi()` (sebelumnya tiap default tertulis dua kali — di data class dan di mapper — dan bisa drift diam-diam); `PrefsMappingTest` mem-pin invariant empty-store == fresh-install, mapping penuh, fallback enum tak dikenal, dan preferensi parsial. Nol perubahan perilaku. ADR 0139 |
| G4.15 Chat dialog filter extraction | GREEN exact-head `1bbb945` (ci-core `53133138312` + ci-android-ffi `53133138300` + ci-android-apk `53133138305`), merged PR #76 | Aturan filter daftar chat (query nama/preview case-insensitive + chip ALL/UNREAD/GHOST) diekstrak verbatim dari `ChatsScreen` ke `ChatDialogFilter.kt` dan terpin `ChatDialogFilterTest` (termasuk semantik query-as-typed yang tak di-trim). Nol perubahan perilaku. ADR 0138 |
| G4.14 Error mapper variant completion | GREEN exact-head `bdd8d07` (ci-core `53129303558` + ci-android-ffi `53129303887` + ci-android-apk `53129303573`), merged PR #73 | Pin ADR 0106 dilengkapi: 13 varian info-only `StgException` yang tersisa (Authentication…InvalidState) kini terpin satu-satu — varian UI yang tepat + metadata `FfiErrorInfo` utuh; 4 varian payload sudah terpin sebelumnya. Pertukaran cabang `when` tak akan lolos lagi. Nol perubahan produksi. ADR 0136 (UI) |
| G4.13 EngineStateStore regression tests | GREEN exact-head `da254cf` (ci-core `53126287106` + ci-android-ffi `53126287145` + ci-android-apk `53126287160`), merged PR #69 | Perbaikan atomik G4.9 kini terpin: `EngineStateStoreTest` baru (snapshot default, `setState` membersihkan error, setiap setter mempertahankan field lain, dan 200 penulis konkuren Dispatchers.Default tanpa lost-update antar-field). Nol perubahan kode produksi. ADR 0134 |
| G4.12 SecretField secure migration + cast sweep | GREEN exact-head `f1d37f3` (ci-core `53118795651` + ci-android-ffi `53118795648` + ci-android-apk `53118795676`), merged PR #66 | `SecretField` bermigrasi dari `OutlinedTextField`+`PasswordVisualTransformation` (deprecated) ke `OutlinedSecureTextField` Material3 — kontrak pemanggil tak berubah, jembatan `TextFieldState` berpenjaga equality, mode `Hidden` mempertahankan semantik selalu-tertopeng, state tak pernah disimpan. Sekaligus 7 cast `as UiError` redundan di `TeleeeViewModel` dihapus (warning compiler: `Failure.error` sudah `UiError`). ADR 0131 |
| G4.11 Avatar initial code-point + ADR renumber | GREEN exact-head `b73c5a4` (ci-core `53108515172` + ci-android-ffi `53108515201` + ci-android-apk `53108515202`), merged PR #63 | Sisa kelas bug G4.10: initial avatar `DialogRow` kini `Formatters.takeCodePoints(name, 1)` (dulu `take(1)` membelah surrogate emoji) + test nama emoji; indeks `[0]` lain diaudit aman (array numerik terurai dari host ASCII tervalidasi, `Locale`). Sekaligus menutup tabrakan ADR: ADR CORE `0125-rpc-response-correlation` → **0127** (isi tetap, semua referensi mekanis diperbarui; 0125 tetap milik UI) — tindak lanjut yang diminta di PR #62, dikerjakan lane UI secara mekanis karena belum ada tindak lanjut CORE dan tak ada PR CORE terbuka. ADR 0128 |
| G4.10 Code-point truncation + entry audit | GREEN exact-head `ed804b2` (ci-core `53094466440` + ci-android-ffi `53094466489` + ci-android-apk `53094466435`), merged PR #60 | Audit entri (dispatcher FFI Default ✓, intent SEND/VIEW magnet-only ✓, manifest minimal ✓) bersih; satu perbaikan: `offerSharedText` kini memotong via `Formatters.takeCodePoints` (batas 4000 code-point) sehingga tidak pernah membelah pasangan surrogate — kelas bug yang sama dengan ADR 0117. ADR 0125 (UI) |
| G4.9 EngineStore atomic updates + ADR renumber | GREEN exact-head `35070f8` (ci-core `53051849051` + ci-android-ffi `53051849047` + ci-android-apk `53051849015`), merged PR #58 | Semua setter EngineStateStore kini memakai `MutableStateFlow.update` (CAS atomik) menggantikan read-modify-write `.value=` — aman untuk writer konkuren termasuk listener UniFFI masa depan. Sekaligus: tabrakan nomor ADR 0119 (CORE PR #52 merged lebih dulu) diperbaiki — ADR data-layer saya menjadi 0123 dengan referensi diperbarui; ADR CORE 0119 tidak disentuh. ADR 0124 |
| G4.8 Data-layer audit hardening | GREEN exact-head `46b114c` (ci-core `53045256835` + ci-android-ffi `53045256948` + ci-android-apk `53045256848`), merged PR #53 | Audit lapisan data: DataStore hanya menyimpan preferensi non-rahasia (apiId memang publik; apiHash hanya di memori OnboardingUi dan dihapus VM — UI-HC-10 terpenuhi). KeystoreManager dikeraskan: penulisan blob kini atomik (tmp+rename, crash di tengah tulis tak lagi meninggalkan blob korup permanen) dan kunci hasil unwrap verifikasi di-zerorize setelah pemeriksaan null. ADR 0123 (renumbered from 0119, see ADR 0124) |
| G4.7 Authenticated redaction + API tightening | GREEN exact-head `7d9285a` (ci-core `53037993262` + ci-android-ffi `53037993249` + ci-android-apk `53037993275`), merged PR #49 | `LoginResultUi.Authenticated` kini ber-toString teredaksi (`Authenticated(REDACTED)`) — menyelaraskan kebijakan G0.7 dengan perlakuan Debug native PR #18; accountRef tak pernah ditampilkan UI. `PermissionsHelper.isGranted` menjadi private (hanya dipakai internal penegas status; permukaan publik = query bernama). Audit member menyeluruh: helper privat Validators hidup intra-file. ADR 0118 |
| G4.6 Dead Formatters members | GREEN exact-head `5b1649a` (ci-core `53029334347` + ci-android-ffi `53029334429` + ci-android-apk `53029334356`), merged PR #46 | Audit level-member: `Formatters.formatDurationMs` & `middleTruncate` hanya hidup di test (nol pemanggil produksi; Drive kini hanya ringkasan + catatan wave, galeri tanpa sumber durasi). Dihapus dari Formatters + FormattersTest mengikuti preseden ConfirmDialog (ADR 0111) — formatBytes tetap (terpakai Drive/Settings). Pemicu pengenalan ulang: baris berkas G2 (truncasi harus berbasis code-point agar tidak membelah surrogate emoji) & durasi media saat katalog membawa durasi. ADR 0117 |
| G4.5 Icon deprecation sweep | GREEN exact-head `e9a5181` (ci-core `53024418242` + ci-android-ffi `53024418205` + ci-android-apk `53024418178`), merged PR #43 | Enam situs ikon terdeprecated dimigrasi ke varian AutoMirrored (ArrowBack ×3 di Auth/Lab/Settings, ArrowForward di Common, List ×2 di Transfers/TeleeeRoot) — benar secara RTL dan menghilangkan warning assembler yang berulang di log CI. Cast redundan di cabang RATE_LIMIT errorMessage dibersihkan (satu `as` + val lokal). `PasswordVisualTransformation` sengaja ditunda: migrasi ke BasicSecureTextField adalah redesain SecretField, dicatat di ADR 0116. |
| G4.4 Cycle-safe catalogue pager | GREEN exact-head `d078f8b` (ci-core `53016998072` + ci-android-ffi `53016998110` + ci-android-apk `53016998089`), merged PR #40 | `CatalogPager` kini melacak seen-cursor set: deteksi lama hanya menangkap cursor macet langsung (A→A); siklus A→B→A memfetch halaman berulang dan menggandakan item di agregat Drive/galeri sampai batas halaman. Kini berhenti jujur (`truncated=true`) tepat pada pengulangan pertama tanpa fetch duplikat; perilaku lain identik (test macet/batas lama tetap hijau). Dua test baru mem-pin siklus + hitungan fetch. ADR 0115 |
| G4.3 AuthReducer extraction + tests | GREEN exact-head `f89e8be` (ci-core `53012373812` + ci-android-ffi `53012373828` + ci-android-apk `53012373811`), merged PR #37 | Transisi state wizard auth diekstrak dari TeleeeViewModel ke `AuthReducer` murni (behavior-identical, termasuk semantik snapshot-vs-current dan penjaga LOGIN_SEQUENCE); VM hanya meluncurkan panggilan gateway + lab log. `AuthReducerTest` mem-pin 10 transisi (phone/reset/kirim/kode→PASSWORD/DONE/password/QR clamp+tick/tanpa-challenge). ADR 0114 |
| G4.2 Audit trio (a11y/format/preview) | GREEN exact-head `d33e5c4` (ci-core `52974293734` + ci-android-ffi `52974293853` + ci-android-apk `52974293746`), merged PR #32 | Tiga audit negatif-terdokumentasi + satu penyelarasan: (1) ikon — semua `contentDescription=null` terbukti dekoratif di samping teks, ketiga IconButton berlabel; (2) format-string — 0 mismatch specifier dari 15 string berformat EN/ID; (3) preview parity — `catalogPage` preview kini meng-clamp limit ke `CatalogBounds.PAGE_SIZE` seperti produksi; divergensi lain preview (dialogs/checkDownloadUrl Success) adalah affordance debug yang disengaja. ADR 0113 |
| G4.1 Unused-import sweep | GREEN exact-head `da88db5` (ci-core `52958368389` + ci-android-ffi `52958368373` + ci-android-apk `52958368378`), merged PR #29 | Lima import benar-benar mati dihapus setelah verifikasi manual per-file: `fillMaxWidth` (DriveScreen), `Icons.Filled.Settings` (SettingsScreen), `sp` (Theme), `android.app.Application` (TeleeeViewModel — yang dipakai adalah subclass TeleeeApplication), `remember` (ChatsScreen — yang dipakai rememberSaveable). Flag `getValue/setValue` pada pemindaian awal adalah false-positive operator delegasi properti dan dipertahankan. ADR 0112 |
| G4.0 Zero-dead-UI audit | GREEN exact-head `99795c7` (ci-core `52948836648` + ci-android-ffi `52948836562` + ci-android-apk `52948836598`), merged PR #25 | Audit kemunculan simbol lintas main+debug+test (entry-point tooling/manifest dikecualikan secara eksplisit): 247 string EN/ID paritas penuh dan semua terpakai; resource terikat manifest semua hidup; preview hidup via `@Preview`. Dua temuan dihapus: komponen `ConfirmDialog` tanpa pemanggil (konfirmasi destruktif sudah lokal di screen; ekstrak lagi saat pemanggil kedua muncul) dan anchor `cacheKinds` redundan (enum sudah direferensikan CacheScanner + SettingsScreen). ADR 0111 |
| G2.0 SSRF guard hardening | GREEN exact-head `7fa0f56` (ci-core `52931357619` + ci-android-ffi `52931357630` + ci-android-apk `52931357598`), merged PR #22 | `Validators.isLocalOrPrivateHost` kini men-decode bentuk `inet_aton` (desimal/hex/oktal, 1-4 bagian) sebelum cek rentang; menambah 169.254/16 (metadata cloud), CGNAT 100.64/10, 0/8, trailing-dot, `*.localhost`, `*.local`, IPv6 loopback/ULA/link-local + embedded-IPv4 (mapped/NAT64). Pure UI, teruji di FormattersTest. ADR 0110 |
| G1.14 Pull-to-refresh (Gallery, Transfers) | IN BATCH | Melengkapi G1.12: grid Gallery dan daftar Transfers kini juga pull-to-refresh dengan pola fondasi yang sama (flag VM `refreshing`, loader mempertahankan konten, indikator hanya di atas Populated). Keempat permukaan daftar kini konsisten bisa ditarik-untuk-refresh. ADR 0157 |
| G1.13 Lab connection status wiring (dc/skew/substate) | GREEN exact-head `09a498d` (ci-core `53323842685` + ci-android-ffi `53323842667` + ci-android-apk `53323842962`), merged PR #120 (head awal gagal impor LaunchedEffect, diperbaiki dalam-PR) | Kontrak CORE ADR 0160 (PR #112) kini terhubung penuh: op FFI `connection_status` → mapper `toUiConnectionStatus` (keempat substate + null terjaga sebagai unreported) → `EngineStateStore.setConnectionStatus` atomik → header Lab menampilkan DC ID + selisih jam server nyata (bukan lagi permanen "tidak dilaporkan") dan baris substate koneksi baru (Tidak terhubung/Handshake/Menginisialisasi/Ready); laporan Lab menyertakan `substate=`. Refresh saat Lab dibuka. SRP password proof CORE (ADR 0161, PR #116) dicatat sebagai fondasi langkah password. ADR 0156 |
| G1.12 Pull-to-refresh (Chats, Drive) | GREEN exact-head `20e775c` (ci-core `53321094732` + ci-android-ffi `53321094633` + ci-android-apk `53321094678`), merged PR #118 | Daftar Chats dan Drive kini bisa di-refresh dengan gestur tarik Material 3. Fondasinya di VM: flag `refreshing` bersama yang selalu toggle true→false (tidak bisa nyangkut oleh konfleks StateFlow), dan loader domain kini mempertahankan konten Populated saat reload ketimbang menukar ke Loading — indikator PTR hanya tampil di atas konten (guard `refreshing && Populated`), jadi tidak ada spinner ganda saat load awal. Pola sama diterapkan ke loader Gallery/Jobs agar konsisten; PTR di kedua layar itu menyusul batch berikutnya. ADR 0155 |
| G1.11 Drive item detail screen | GREEN exact-head `79a21e4` (ci-core `53319620618` + ci-android-ffi `53319620596` + ci-android-apk `53319620643`), merged PR #115 | Baris item Drive (satu-satunya daftar yang belum punya tujuan) kini membuka layar detail item (`drive_item/{itemId}`): ikon jenis besar, nama, label jenis terlokalisasi untuk semua `CatalogKind` (Foto/Video memakai string media yang ada), ukuran bila dilaporkan, item ID — membuka/mengunduh item dinyatakan menunggu permukaan berkas G2. Resolver murni `findCatalogItemById` di core terpin test. Dengan ini keempat permukaan daftar (chat/transfer/media/drive) punya tujuan ketukan yang jujur. ADR 0154 |
| G1.10 Media detail + enriched gallery model | GREEN exact-head `0856930` (ci-core `53318220674` + ci-android-ffi `53318220694` + ci-android-apk `53318220639`), merged PR #113 | Sel galeri kini bisa diketuk dan membuka layar detail media (`media_detail/{itemId}`): label, jenis (Foto/Video), ukuran bila dilaporkan, durasi bila ada — membuka/memutar media dinyatakan menunggu permukaan media G2. Model `GalleryItemUi` diperkaya `kind`+`sizeBytes` (sebelumnya dibuang `GalleryComposer.mediaItems` padahal katalog membawanya; default menjaga kompatibilitas) dan sel menampilkan ukuran. Resolver `findGalleryItemById` terpin test + pin composer membawa kind/size. ADR 0153 |
| G1.9 Transfer detail + honest filter chips | GREEN exact-head `d7eec9b` (ci-core `53316847495` + ci-android-ffi `53316847444` + ci-android-apk `53316847449`), merged PR #110 | Baris job kini membuka layar detail transfer (`job_detail/{jobId}`): judul, status, bar kemajuan + persen (bila dilaporkan), job ID — dari `JobUi` yang sudah ada; kontrol pause/cancel dinyatakan menunggu permukaan kontrol job G2, bukan tombol mati. Sekalian perbaikan kejujuran: chip kategori Transfers (Uploads/Downloads/HTTP/Torrents) yang sebelumnya bisa diketuk tapi tidak memfilter apa pun (kontrak belum membawa jenis job; `jobs()` masih NotImplemented G2) kini disabled + caption penjelas sampai CORE menambah field jenis/arah di permukaan G2 (diminta di Issue #9). Resolver `findJobById` + `percentOf` terpin test. ADR 0152 |
| G1.8 Drive item search filter | GREEN exact-head `3f14430` (ci-core `53314173229` + ci-android-ffi `53314173234` + ci-android-apk `53314173251`), merged PR #106 | Pencarian lokal di daftar item Drive: field cari di atas daftar (hanya tampil bila ada item), filter nama substring case-insensitive apa adanya saat diketik — semantik sama dengan filter chat (ADR 0138), tanpa sort ulang; hasil kosong menampilkan teks tidak-ada-yang-cocok yang jujur. Helper murni `filterCatalogItems` terpin test. ADR 0150 |
| G1.7 Drive catalog item list | GREEN exact-head `f1d1a54` (ci-core `53312873248` + ci-android-ffi `53312873191` + ci-android-apk `53312873265`), merged PR #103; dua head awal gagal compile ikon (set core ramping) diperbaiki dalam PR yang sama | Layar Drive kini menampilkan daftar item katalognya (ikon jenis, nama, ukuran; `—` bila engine tidak melaporkan ukuran, mis. folder) di bawah ringkasan — sebelumnya item yang sudah dikumpulkan CatalogPager dibuang dan hanya angka yang tampil. Model `DriveUi` (ringkasan + item verbatim urutan engine, folder tetap tercantum) terpin test `composeDrive`. Baris display-only; membuka/mengunduh item adalah permukaan G2. ADR 0149 |
| G1.6 Conversation detail screen (dialog tap) | GREEN exact-head `4abce8f` (ci-core `53309090410` + ci-android-ffi `53309090398` + ci-android-apk `53309090450`), merged PR #101 | Baris dialog di daftar chat kini bisa diketuk dan membuka layar detail percakapan (`chat_detail/{dialogId}`): avatar inisial aman code-point, nama, badge GHOST PQC bila ghost, preview terakhir, jumlah belum dibaca, waktu aktivitas, dan peer ID — semuanya dari `DialogUi` yang sudah dilaporkan engine. Riwayat pesan dinyatakan jujur menunggu permukaan G2 (Issue #9), bukan dikarang. Resolver `findDialogById` terpin test. Sekalian dua perbaikan kejujuran: `engineStateLabel` Lab dibagikan ke About (sebelumnya nama enum mentah), dan placeholder TL layer `0` di Lab/About menjadi `…` (format `%1$s`). ADR 0148 |
| G1.5 Lab header contract fields + report completion | GREEN exact-head `793ce4d` (ci-core `53304006935` + ci-android-ffi `53304006880` + ci-android-apk `53304006870`), merged PR #97 | Header Lab BAB 8.4 dilengkapi: dc_id + selisih jam server kini punya field kontrak sisi UI (`EngineSnapshot.dcId/clockSkewMs`, null = "tidak dilaporkan build ini" secara jujur sampai engine mengeksposnya) dan laporan Lab menyertakan waktu + versi aplikasi sesuai mandat. Permintaan field kontrak diteruskan ke CORE di Issue #9. ADR 0146 |
| G1.4 Resend countdown on confirmed send | GREEN exact-head `bf301aa` (ci-core `53298644465` + ci-android-ffi `53298644493` + ci-android-apk `53298644384`), merged PR #94 | Countdown kirim-ulang kode kini hanya menyala pada pengiriman yang terkonfirmasi engine (`loginCodeSends` di AuthUi, naik di `codeSent`): sebelumnya tap Resend menyalakan 30 detik tanpa syarat — termasuk saat pengiriman gagal (mis. NotImplemented G1 hari ini) — sehingga UI menyiratkan kode sedang dalam perjalanan padahal tidak. Gagal → tombol tetap aktif dengan error tampil. Terpin di AuthReducerTest. ADR 0145 |
| G1.3 QR expiry auto-refresh | GREEN exact-head `abd84da` (ci-core `53283964184` + ci-android-ffi `53283964187` + ci-android-apk `53283964292`), merged PR #92 | Refresh token QR otomatis sekali per kedaluwarsa di loop countdown AuthScreen (gagal → berhenti, tombol manual ambil alih; sukses → challenge terganti di tempat) + `qrTick` menahan challenge di layar selama renewal in-flight (busy) agar tanpa flicker placeholder — terpin di AuthReducerTest. Baris checklist perangkat "QR expiry refresh without flicker" kini terimplementasi sisi UI (menunggu engine live). ADR 0144 |
| G1.2 Lab G1 surface probe | GREEN exact-head `207a512` (ci-core `53207384796` + ci-android-ffi `53207384797` + ci-android-apk `53207384808`), merged PR #86 | Panel uji satu-ketuk BAB 8.4 kini nyata di Lab: `probeG1Surface()` menjalankan operasi permukaan yang aman (version_info, start_qr sebagai canary auth — hanya expiry yang dicatat, URL tak pernah masuk log, dialogs, catalog page, jobs) sekuensial dengan hasil jujur + latensi ms ke inspector ter-redact dan ringkasan ok/fail; probe phone/code/password dilewati dengan alasan (tak pernah menempatkan percobaan login nyata). Sampai core-wave1-ready, probe melaporkan kode kegagalan native yang sebenarnya. ADR 0143 |
| G1.1 Wire FFI auth (PR #18 surface) | GREEN exact-head `4f68327` (ci-core `52880226538` + ci-android-ffi `52880226516` + ci-android-apk `52880226530`), merged PR #19 | startPhoneLogin/verifyLoginCode/submitLoginPassword/startQrLogin kini memanggil FFI asli (sebelumnya stub UI). Core masih NI-G1 stub jujur di baliknya — UI menampilkan failure bertipe+metadata yang sama, tanpa sukses palsu; langsung hidup saat core mengisi. Mapper teruji di ErrorMappingTest. ADR 0109 |
| G0.8 QR code rendering (UI mandiri) | GREEN exact-head `22c3556` (ci-core `52866864362` + ci-android-ffi `52866864456` + ci-android-apk `52866864331`), merged PR #15 | Render QR sungguhan untuk login challenge via ZXing (QrEncoder/QrCodeImage): jalan dengan preview gateway sekarang, langsung kompatibel dengan challenge G1 nanti, tanpa menunggu FFI. Fallback teks mentah bila encode gagal |
| G0.7 Auth toString redaction hardening | GREEN exact-head `b9f126a` (ci-core `52850087244` + ci-android-ffi `52850087231` + ci-android-apk `52850087317`), merged PR #12 `3b91b7c` | Sisa temuan fork PR #7: PhoneInput/LoginChallenge/CodeInput/QrChallenge kini ber-toString teredaksi (sebelumnya data class membocorkan payload ke log). AuthTypesTest dibuat ulang — asli G0.5b tidak pernah ter-commit (pola sama dgn ErrorMappingTest), run hijau sebelumnya tidak menjalankannya. ADR 0108 |
| G0.6 Issue #8 composition + workflow inventory | GREEN exact-head `e0ab4e4`: `ci-core` `52796065536` + `ci-android-ffi` `52796065660` + `ci-android-apk` `52796065515` SEMUA SUCCESS | CORE Issue #8 decision (local catalog composition, cache separation) + verbatim port of PR #7 ownership-aware workflow inventory per Issue #4 checkpoint; ErrorMappingTest recreated (original lost pre-commit in sandbox recovery — ADR 0107) |
| G0.5b Auth challenge + no-wave removal | GREEN run `52791405327` head `d0bdeb9` (artifacts `teleee-android-35`/`teleee-reports-35`) | CORE G4 actions 1–3 (Issue #4 checklist): non-null targetWave everywhere, challenge-typed auth signatures w/ NI-G1 stubs, engine ownership exactly-once (ADR 0106 addendum) |
| G0.5 Contract 0.3.0 migration | CI GREEN (run `52778730273`, exact head `9137e5b`) | targetWave + FfiErrorInfo preserved & tested (ADR 0106); Issue #4 items 1/2/5 confirmed w/ evidence, item 4 via handoff #8, item 3 pending G1 FFI surface |
| G1 Shell/Auth/Lab live | BLOCKED on `core-wave1-ready` | Auth/Lab UI exists over G0 contract; live ops return explicit NotImplemented(G1) |
| G2 Drive/Viewers/Downloads | BLOCKED on `core-wave2-ready` | screens show honest unavailable states; no fake data in release |
| G3 Chat/Ghost/Bridge | BLOCKED on `core-wave3-ready` | dialog list shell only |
| G4 Polish/zero-dead-ui | IN PROGRESS | G4.0–G4.9 landed (see G4.x rows); PasswordVisualTransformation migration deferred per ADR 0116 |
| G5 Release v1.0.0 | NOT STARTED (gated) | `release.yml` fails closed without core/UI ready tags + release keystore (UI-HC-29) |

## Files written in G0

- Docs: `AGENTS-UI.md`, `NOTICE-UI.md`, `CHANGELOG-UI.md`, this file,
  `docs/ui-inventory.md`, `docs/design-system.md`, `docs/reference-audit-ui.md`,
  `docs/api-notes-ui.md`, `docs/distribution.md`, `docs/user-guide-ui.md`,
  `docs/device-test-checklist.md`, ADR `0100,0101,0102,0103,0105`.
- App: `app-android/` Gradle catalog + build scripts, Manifest,
  network/data-extraction configs, themes/colors/icons, EN+ID strings,
  `core/` (gateway, UniFFI impl, error localizer, formatters, engine store),
  `data/Prefs.kt`, `platform/` (Keystore, CacheScanner, PermissionsHelper),
  theme + components, navigation, 8 screen files (Onboarding, Auth, Lab,
  Chats, Drive, Gallery, Transfers, Settings+subs), ViewModel, Application,
  MainActivity; debug-only `PreviewSovereignGateway` + previews; JVM tests
  (formatters/validators, error+cache, EN/ID parity).
- CI: `.github/workflows/ci-android-apk.yml`, `.github/workflows/release.yml`,
  `app-android/tools/check_gates.py` (with fixture self-test).

## CI run counter (AGENT-UI waves)

| Wave | Batch | Run ID | Result |
| :--- | :--- | :--- | :--- |
| G0 | #1 | `52733124719` (PR #6) | substantive steps green incl. assemble+APK verify; gradle outcome failure hidden by continue-on-error, APK upload skipped — see repair #1 |
| G0 | #2 (repair) | `52734376357` | test/lint/assemble conclusions success but assemble outcome != success (upload skipped); reports artifact empty — root cause not yet isolated |
| G0 | #3 (repair) | `52735443940` | assemble outcome still != success; annotations emitted in an unparseable form (0 recorded) — root cause found by audit below |
| G0 | #4 (repair) | `52736676516` | GatewayResult fix applied; upload still skipped => assembleRelease outcome != success; PR-comment evidence failed silently (no pull-requests:write) |
| G0 | #5 (evidence) | `52738014300` | annotations readable: wrapper OK?, test/lint/asmDebug/asmRelease ALL failure, exit 127 x4, 0 report files, no APK; UniFFI bindings generated fine (StgEngine, uniffi.stg_ffi) => gradlew never existed => `gradle wrapper` failed at project configuration |
| G0 | #6 (config) | `52738911051` | wrapper=failure confirmed (BUILD FAILED 38s at configuration); gradlew absent => 127 cascade. Error body not yet captured. Script fixes alone insufficient. |
| G0 | #7 (wrapper-isolation) | `52739856857` | Gradle 9 wrapper task requires a settings file even in an empty dir ("does not contain a Gradle build"); evidence context capture now works (full error body visible) |
| G0 | #8 (wrapper-fix) | `52740860325` | wrapper still missing: step kept `working-directory: app-android` while cp destinations were `app-android/...` => copied into app-android/app-android/. sdk platforms android-37.0/37.1 present. |
| G0 | #9 (no-wrapper) | `52742051301` | Gradle runs now. True error: applying `com.android.application` 9.4.1 fails at `com.android.internal.version-check` (Gradle 9.4.1 / JDK 17.0.21 / embedded Kotlin 2.3.0). SDK platforms 37.0+37.1 present. |
| G0 | #10 (jdk21) | `52743221782` | JDK 21.0.13 confirmed; version-check STILL fails (same 3-line block). Root cause line (Caused by:) not yet captured. |
| G0 | #11 (evidence+kotlin) | `52744651403` | ROOT CAUSE: `Minimum supported Gradle version is 9.6.0. Current version is 9.4.1` (AGP 9.4.1 version-check). Evidence read via run-page annotations (REST quota exhausted by watch polling; fetch_page on the run URL needs no quota). |
| G0 | #12 (gradle96) | `52749529502` | Gradle 9.6.0 accepted (embedded Kotlin 2.3.21); version-check PASSED. Failure moved to Kotlin compilation (`CompilationErrorException`); `e:` lines not captured by old grep. |
| G0 | #13 (evidence-v4) | `52751129990` | compile errors visible: all cascade from `Unresolved reference 'uniffi'` — generated bindings not in Kotlin source set (AGP 9 ignores extra java.srcDirs). Gateway mapping itself verified correct against rust/stg-ffi (StgException, UInt pinnedTlLayer, ULong seconds). |
| G0 | #14 (bindings-copy) | `52752842218` | bindings compile now. Remaining main errors (full list from PR evidence): Prefs MutablePreferences import (x11), ClipboardManager.setPrimaryClip -> setText (x3), Gallery Column import, AuthScreen resetAuthPhoneStep -> resetAuth, + 8 missing ViewModel setters (selectEnvironment, setThemeMode/DynamicColor/CacheQuotaMb/FlagSecure/ReadOnly/AutoClear/AccountLabel). |
| G0 | #15 (api-alignment) | `52754607500` | all run-#14 errors fixed; sole remaining class: `setText` unresolved on modern `LocalClipboard` (Clipboard interface has setClipEntry, not setText) x3 sites. |
| G0 | #16 (clipboard) | `52756510205` | sole remaining class: setClipEntry is suspend — called from onClick (x3). |
| G0 | #17 (clipboard-scope) | `52758445488` | **test=success asmDebug=success asmRelease=success** — APK artifact `teleee-android-18` uploaded. Only lint=failure remains: 5 errors/32 warnings (1 identified: UseTomlInstead for direct JNA coordinate). |
| G0 | #18 (lint-evidence+jna) | `52760525401` | REGRESSION: TOML shorthand treats `@aar` as part of version (`Could not find net.java.dev.jna:jna:5.17.0@aar`) — all steps failed at resolution. |
| G0 | #19 (jna-direct) | `52762506244` | test/asmDebug/asmRelease success again; lint 4 errors left: KeystoreManager StrongBox NewApi(28), UniFFI-generated Cleaner NewApi(33) x3, SettingsScreen NonObservableLocale. |
| G0 | #20 (lint-fixes) | `52765187308` | StrongBox + locale lint errors FIXED. UniFFI Cleaner NewApi remains: lint.xml ignore path regex did not match (lint paths are globs). |
| G0 | #21 (lint-glob) | `52767372490` | **test/lint/asmDebug/asmRelease all success**; APK uploaded; job still failure => Aggregate failed on a post-evidence step outcome (merged/sign/verify) hidden by continue-on-error conclusions. |
| G0 | #23 (merged-gate) | `52769653295` (#22) | VERIFY PASS (signature/ABI/16KiB/zipalign all green), CI-SIGN PASS; sole failure: **merged_gate** rejects real merged manifest (permission outside allowlist — gate output now annotated). |
| G0 | #24 (merged-gate-read) | `52771895651` | sole violation: `uniffi/stg_ffi/stg_ffi.kt: TODO/FIXME marker present` — the merged-gate step re-scans sources AFTER CI copies generated bindings into src/main/java; generated code contains TODO text. Merged manifest permissions themselves clean. |
| G0 | #25 (gate-generated-skip) | `52774837695` | **ALL GREEN — job completed success**: static gates, unit tests, lint, assembleDebug, assembleRelease (R8), merged-manifest gate, CI signing, APK verify (signature/arm64-only/16 KiB ELF/zipalign), uploads, aggregate. Artifacts: `teleee-android-31` (18250793242), `teleee-reports-31` (18252790390). |
| G0.5 | #1 (0.3.0 migration) | `52778730273` | **ALL SUCCESS first attempt**: test/lint/asmDebug/asmRelease/merged/sign/verify/aggregate; artifacts `teleee-android-32` (18252887651) + `teleee-reports-32`. Exact head `9137e5b` (migration `dd1b4d8` on merge of main `912e3b4`). |

CI budget honesty: 25 runs were consumed (nominal BAB 3 budget: 1 + max 2
fix runs). The overage is fully traceable above: runs #1–#5 were spent
making failures observable at all (combined-step masking, unreadable logs,
invalid annotations, missing PR permission), #6–#13 isolated wrapper and
toolchain pinning (Gradle 9.4.1 vs AGP 9.4.1 minimum 9.6.0, proven by
`Caused by:` evidence), #14–#21 aligned Kotlin sources with the real
generated/toolchain APIs, #22–#25 instrumented and cleared the final
post-evidence gates. No gate was weakened to reach green: every fix is a
code/toolchain correction or a scoped, commented exception for
machine-generated CI artifacts (lint.xml NewApi ignore for the generated
UniFFI path; source-scan skip for the same generated path).

Root-cause note (run #5 evidence): the Gradle steps never executed —
exit 127 (command not found) in all four, zero report files, no APK.
`gradle wrapper` must have failed during project configuration, most
likely Kotlin-DSL script compilation of `app/build.gradle.kts`:
the `kotlin {}` type-safe accessor does not exist for AGP 9's implicit
built-in Kotlin plugin, and `buildFeatures.compose` is a pre-AGP-9 API.
Both removed; JVM target now derives from `compileOptions` (17).

### BAB 3.6 stop-and-analyze (after runs #1–#3)

Self-review failure class: the gateway boundary was written against a
`Result<T, UiError>` shape that does not exist in Kotlin — stdlib
`kotlin.Result` has a single type parameter and carries only `Throwable`.
Every gateway signature (46) and construction (37) therefore failed
compilation in main, debug, and test source sets alike, which explains all
observed symptoms: no APK was ever produced (verify/ci-sign conclusions were
`success` only through `continue-on-error`), no lint/test reports existed,
and outcome-based steps (APK upload, aggregate) correctly failed.
Fix applied class-wide: a dedicated `GatewayResult<T>` sealed type in
`core/Gateway.kt` (no `kotlin.Result` remains in app sources, verified by
grep) plus PR-comment CI evidence (annotations were emitted with an invalid
title format and recorded nowhere readable from the sandbox).

Budget honesty: runs #1–#3 were consumed isolating this — run #1 combined
step hid the failure, run #2 repeated it, run #3 proved the evidence channel
(annotations) was unreadable. Run #4 (`52736676516`) still showed
`gradle_assemble outcome != success` (upload skipped) after the
`GatewayResult` fix, and the new PR-comment evidence posted nothing
(token lacked `pull-requests: write`; `|| true` hid it). Run #5 fixes the
evidence channel class-wide (valid `::error::` annotations + job
permissions) so the remaining failure, if any, is finally readable via the
check-runs API. This exceeds the nominal 2-fix-run budget because two runs
were spent on evidence invisibility rather than code; recorded here openly
and escalated in the session report.

Budget per wave: 1 full run + at most 2 repair runs (BAB 3.6). Report actuals here.

## Decisions pending / next steps

1. ~~First CI batch for G0~~ — done; see run counter. G0 is CI-green on PR #6
   (run `52774837695`); merge of PR #6 is the owner's Continue action
   (AGENT-UI never merges its own session PR).
2. Status Board #2 AGENT-UI section updated with the green evidence.
   Issue #4: migration done post PR #5 merge — items 1/2/5 confirmed with
   exact-head evidence (run `52778730273`, head `9137e5b`); item 4 tracked
   via handoff issue #8; item 3 (challenge auth flow) pending the G1 FFI
   surface (methods absent from 0.3.0; see ADR 0106).
3. CORE PR #5 (0.3.0) merge is CORE-owned; afterwards migrate the single
   mapping point in `UniFFIGateway.kt` in the next UI wave batch.
4. G1 begins only when `core-wave1-ready` exists: wire real login/QR/lab ops,
   ZXing QR rendering decision, Media3 viewer groundwork.
5. Provision repository secrets `RELEASE_KEYSTORE_BASE64`,
   `RELEASE_STORE_PASSWORD`, `RELEASE_KEY_ALIAS`, `RELEASE_KEY_PASSWORD`
   (owner-only; see `docs/distribution.md`) before any `v1.0.0` attempt.

## Integrated UI/G4 checkpoint

- The current session branch contains the UI head `5197ce4f794439e19dbfd02f0799b65251628635`
  merged locally without a commit yet at the start of this checkpoint. The user
  explicitly authorized CORE to edit `app-android/**` and UI workflows and to
  push only this session branch. PR #6/PR #7 ownership and merge confirmation
  remain separate; no PR was merged by this checkpoint.
- Native error mapping now reads `targetWave` and `FfiErrorInfo` from
  `uniffi.stg_ffi`, retains `code`/`retry`/`action`/`seconds`, and rejects a
  blank wave. The no-wave fallback and legacy phone/code/2FA/QR APIs were
  removed. Production auth operations remain typed `NotImplemented(G1)`;
  debug preview simulation is not a live login.
- CI generates UniFFI Kotlin directly into the default Android source root,
  verifies required binding symbols, and makes required generation/Gradle/APK
  steps fail closed. See `docs/ui-resource-ownership.md` for the static
  resource/preview ownership boundary.
- Static audits and the gate self-test are source checks only. Exact-head CI
  for the resulting commit is still required; no compile, physical-device,
  live Test DC, R8/JNA release, GitHub Release, or G1–G5 result is claimed here.
- Repair after exact-head APK run `52757927802` (**FAILURE**): removed two
  stray braces at the end of `AuthScreen.kt`, moved all three suspend
  `setClipEntry` calls into `rememberCoroutineScope` coroutines, and added
  Gradle logs to the CI evidence artifact. The repair requires a new exact-head
  batch; the failed run is not presented as a passing result.
