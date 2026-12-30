# ADR-0004: Hybrid Storage SQLite + SurrealKV

- Status: **G0 REVIEW — spike ditinjau; exact-head Android evidence: Status Board #2**.
- Tanggal: 2026-12-30 UTC.

## Keputusan

`stg-store` menggunakan `rusqlite 0.43.0` dengan `bundled` untuk metadata
non-secret, schema versioning, katalog, dan FTS5 trigram. `surrealkv 1.4.0`
digunakan sebagai standalone KV dengan `default-features = false` untuk state
transfer terbatas dan pembacaan versi. Full SurrealDB/BSL dan SQLCipher dilarang.

SurrealKV di-vendor dari tag resmi `v1.4.0` (`b0e974d…`) karena graph upstream
memasukkan `xxhash-rust 0.8.21` (`BSL-1.0`) yang ditolak policy. Patch lokal
mengganti pemakaian hash dengan `twox-hash 2.1.5` (MIT), tanpa exception
allowlist. Provenance dan pemetaan API terdapat pada
`rust/vendor/surrealkv/PATCH.md`; kompatibilitas format dan Android diverifikasi pada
exact-head CI dan dicatat di Status Board #2. Hasil build/diagnostic tidak merupakan
uji durability pada perangkat fisik.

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

CI host dan Android menjalankan tulis/baca/baca-versi SurrealKV, SQLite
bundled + trigram, dan pemeriksaan semua `.so` untuk `aarch64-linux-android` API
26 dengan setiap LOAD segment minimal `0x4000`; hasil exact-head dicatat di Status
Board #2. Metadata registry saja tidak cukup sebagai bukti kompatibilitas, dan hasil
CI bukan uji perangkat fisik.
