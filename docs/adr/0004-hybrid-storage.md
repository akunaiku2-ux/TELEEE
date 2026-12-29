# ADR-0004: Hybrid Storage SQLite + SurrealKV

- Status: **DRAFT G0 — spike ditulis; kompatibilitas Android belum diverifikasi**.
- Tanggal: 2026-12-29 UTC.

## Keputusan

`stg-store` menggunakan `rusqlite 0.43.0` dengan `bundled` untuk metadata
non-secret, schema versioning, katalog, dan FTS5 trigram. `surrealkv 1.4.0`
digunakan sebagai standalone KV dengan `default-features = false` untuk state
transfer terbatas dan pembacaan versi. Full SurrealDB/BSL dan SQLCipher dilarang.

Secret sesi/kunci tidak boleh disimpan plaintext pada salah satu backend. Adapter
enkripsi at-rest belum diimplementasikan pada G0; diagnostic hanya memakai data
non-secret.

## Alasan dan cadangan

Pemisahan relasional dan KV versioned menjaga kontrak `stg-store-api` tetap
backend-agnostic. Jika SurrealKV gagal cross-compile atau link untuk Android,
cadangan yang disetujui adalah SQLite terpisah `runtime.db` dengan envelope
XChaCha20-Poly1305 di balik trait yang sama. Cadangan itu **belum diimplementasikan**
dan memerlukan dependensi kripto teraudit sebelum dapat dipakai.

## Gerbang verifikasi

CI host dan Android harus menjalankan tulis/baca/baca-versi SurrealKV, SQLite
bundled + trigram, dan pemeriksaan semua `.so` untuk `aarch64-linux-android` API
26 dengan setiap LOAD segment minimal `0x4000`. Metadata registry saja tidak
cukup sebagai bukti kompatibilitas.
