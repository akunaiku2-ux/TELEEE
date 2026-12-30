# Changelog core

## [0.3.0] — G0 contract

Status dan bukti exact-head/tag dikendalikan di Status Board #2; dokumen ini tidak
mengarang Run ID atau menyatakan GitHub Release. Kontrak ini membedakan primitive,
scaffold, dan operasi future dengan target gelombang.

### Ditambahkan

- Workspace 19 crate dengan target Android `arm64-v8a`, Rust 1.89.0, dan batas
  resource awal.
- Input TL layer 237 sebagai pin lokal, daftar simbol, dan provenance RSA produksi/Test DC.
- Primitive TL/wire, diagnostic PQC/TLS/storage, lifecycle core, dan UniFFI scaffold.
- ADR 0001–0023, kontrak, dokumen arsitektur/keamanan, matriks riset BAB 29, handoff
  UI eksplisit, dan tiga workflow core. Workflow `ci-android-apk.yml`/`release.yml`
  diakui sebagai milik AGENT-UI, bukan bagian dari inventaris tiga workflow core.
- Spike isolated resmi `librqbit` dengan reqwest 0.12, rustls/webpki/ring, serta
  pemeriksaan Android untuk storage, PQC, TLS, downloader, binding, ELF, dan checksum.

### Perubahan kontrak

- `NotImplemented` membawa `operation` dan `target_wave`; pada UniFFI field tersebut
  menjadi property Kotlin `targetWave`. Metadata `code`, `retry`, `action`, dan
  `RateLimit.seconds` tetap dipertahankan.
- Katalog operasi BAB 32 dan inventori API internal diperbarui agar status tersedia,
  scaffold, dan future tidak saling disamarkan; 124 baris target mempunyai `NI-`.
- Auth target memakai `LoginChallenge`/`LoginResult` untuk phone/code/2FA/QR, dan
  `inject_master_key` dinyatakan sebagai `NI-G2`; `ui-handoff-map.md` mencatat migrasi
  scaffold UI tanpa mengarang konfirmasi AGENT-UI.
- Tag `core-contract-v0.1.0` pada `7fcc9eb` tetap **PUBLISHED BUT NON-COMPLIANT —
  DO NOT USE** dan tidak boleh dipindahkan. Tag `core-contract-v0.2.0` pada `193bf8b`
  adalah kandidat sebelumnya, bukan baseline untuk migrasi 0.3.0.

### Batasan

Tidak ada klaim MTProto handshake, login, PQC produksi, cloud drive, chat, Ghost Chat,
live Test DC, perangkat fisik, GitHub Release, atau status `READY`/`RELEASED`.
Operasi future tetap memakai error bertipe beserta target gelombangnya.

## [0.2.0] — kandidat historis

Kandidat pada `193bf8b27321a03990d103ef9fd550e00e4e7f50` menambahkan rich error
metadata dan review kontrak. Ia tidak menggantikan kebutuhan audit 0.3.0 dan bukan
bukti GitHub Release, live Test DC, atau perangkat fisik.

## [0.1.0] — tag historis non-compliant

Tag `core-contract-v0.1.0` diterbitkan terlalu cepat pada
`7fcc9ebe13be9ac728d7a5a51df70c87b3a873c6`; commit target juga memiliki trailer AI
co-author terlarang. Tag tersebut tetap tersimpan untuk audit, **tidak boleh dipakai
atau dipindahkan**, dan CI yang pernah hijau tidak mengubah status non-compliant-nya.
