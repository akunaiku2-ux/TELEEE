# Changelog — AGENT-UI

Format: dated entries per wave. A wave entry is only claimed after its
consolidated CI batch is green; local edits are never release evidence.

## G0 — Audit, design system, scaffold (2026-12-30, in progress)

- Master prompt disimpan verbatim ke `docs/prompts/PROMPT-AGENT-UI.md`
  (sha256 di `docs/ui-progress.md`).
- Scaffold `app-android/` lengkap: Gradle/AGP 9.4.1 + Kotlin built-in 2.2.10,
  Compose BOM 2026.11.01 (Material 3 Expressive 1.5.0), compileSdk 37.1,
  `arm64-v8a` saja, Manifest, `network_security_config`, ProGuard/R8, i18n
  EN/ID, tema Light/Dark/AMOLED/Dynamic.
- `SovereignGateway` + `UniFFIGateway` atas binding UniFFI hasil generate CI;
  `PreviewSovereignGateway` khusus source set `debug/`.
- Layar G0 nyata: Onboarding, Auth Wizard (telepon/kode/2FA/QR),
  Protocol Lab (self-check engine nyata), shell 5 tab
  (Chats/Drive/Gallery/Transfers/Settings), sub-layar Settings,
  Storage & Cache nyata, Account Switch (restart engine + auto-clear cache),
  Keystore Manager, Permissions Center.
- Workflow `ci-android-apk.yml` (gerbang statis + test + lint + APK 16 KiB)
  dan `release.yml` (gagal tertutup tanpa tag kesiapan core/UI dan tanpa
  keystore rilis).
- Belum diklaim: login jaringan nyata, chat/drive/transfer engine, viewer
  Media3/PDF, `DocumentsProvider`, rilis `v1.0.0`, dan semua pengujian
  perangkat fisik. Lihat `docs/ui-progress.md` dan `docs/ui-inventory.md`.
