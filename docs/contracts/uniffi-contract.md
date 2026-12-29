# Kontrak UniFFI — kandidat G0 0.1.0

Status: **DRAFT sampai binding Kotlin dan Android CI hijau**. UniFFI dikunci pada
`0.32.2` untuk runtime `stg-ffi` dan generator `stg-uniffi-bindgen`.

## Object dan method

`StgEngine` diekspos sebagai UniFFI object dengan constructor `new()`.

- `initialize() -> Result<(), StgError>`: inisialisasi lokal, tanpa jaringan.
- `shutdown() -> Result<(), StgError>`: shutdown idempoten.
- `state() -> Result<String, StgError>`: `new`, `ready`, atau `stopped`.
- `version_info() -> FfiVersionInfo`: versi, layer, target, dan toolchain sebagai
  record owned `String`/`u32`.
- `self_check() -> Result<FfiSelfCheckReport, StgError>`: diagnostic blocking;
  Kotlin wajib memanggilnya dari worker thread.

`FfiSelfCheckReport` hanya memuat boolean `storage`, `pqc`, dan `tls`. Tidak ada
event bus, raw FD, login, chat, drive, atau live Test DC pada kontrak G0 ini.

## Error dan panic

`StgError` memetakan seluruh varian `CoreError` tanpa kehilangan `RateLimit`
atau `NotImplemented.operation`. Panic di boundary ditangkap dengan
`catch_unwind(AssertUnwindSafe(...))` dan dipetakan ke `Internal`; mutex poison
juga menjadi `Internal`. Profil release mempertahankan `panic = "unwind"`.

## Binding dan Android

Binding Kotlin harus dihasilkan dari library yang sama yang di-upload, non-kosong,
dan memuat simbol `StgEngine`. Target hanya `arm64-v8a`/`aarch64-linux-android`,
API 26, dengan alignment ELF minimal `0x4000` pada setiap LOAD segment. Binding
Kotlin/JNA untuk rilis yang diperkecil belum diverifikasi dan harus diuji pada
perangkat fisik sebelum rilis.

Tidak ada business rule di layer FFI. Secret types tidak boleh diekspos melalui
record/error/event, dan log tidak boleh memuat payload mentah.
