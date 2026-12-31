# Inventory dependensi G0

Tanggal metadata: 2026-12-30 UTC. Tabel ini mencatat dependensi langsung dan
beberapa transitif kunci. “Belum diketahui” berarti belum ada bukti; metadata registry
bukan bukti kompilasi.

**Status CI tidak di-cache di dokumen ini.** Exact-head SHA, Run ID, dan hasil
`cargo-deny`/`cargo-audit`/host/Android harus dibaca dari Status Board #2. Kolom catatan
pada tabel di bawah adalah **snapshot historis code head `877c3d1b42ed1afeff54e74a3311bbcaa2d3fb58`**:
core run `52722135756` dan Android run `52722135748` telah berhasil pada head tersebut.
Istilah `snapshot` tidak berarti CI masih tertunda; hasil historis tidak memverifikasi
head berikutnya, dan build Android bukan uji perangkat fisik.

| Crate | Versi/pin | Feature yang diaktifkan | MSRV | Lisensi | C/C++/assembly | Catatan snapshot historis (bukan status exact-head) |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `thiserror` | 2.0.18 | default | 1.68 | MIT OR Apache-2.0 | tidak | snapshot historis |
| `tokio` | 1.53.5 | fs, io-util, macros, rt, rt-multi-thread, sync, time | 1.71 | MIT | transitif native | snapshot: pin 1.53.5; RUSTSEC-2026-0386 dicatat |
| `rustls` | 0.23.47 | default-features=false; ring, std, tls12 | 1.71 | Apache-2.0 OR ISC OR MIT | ring: C/assembly | snapshot: provider ring |
| `webpki-roots` | 1.0.12 | default | 1.71 | CDLA-Permissive-2.0 | tidak | snapshot: roots eksplisit |
| `rusqlite` | 0.43.0 | default-features=false; bundled | 1.89.0 | MIT | SQLite C bundled | snapshot: FTS5/Android cross-link |
| `surrealkv` | 1.4.0, vendor tag `v1.4.0` (`b0e974d…`) | default-features=false; patch hash lokal | 1.86 | Apache-2.0 | transitif native | snapshot: tulis/baca/baca-versi Android |
| `twox-hash` (patch transitif SurrealKV) | 2.1.5 | default-features=false; alloc, xxhash32, xxhash64, xxhash3_64 | 1.81 | MIT | murni Rust | snapshot: pengganti `xxhash-rust` BSL-1.0 |
| `ml-kem` | 0.3.8 | default-features=false; alloc, zeroize | 1.89 | Apache-2.0 OR MIT | murni Rust | snapshot: diagnostic/no_std |
| `ml-dsa` | 0.1.3 | default-features=false; alloc, zeroize | 1.87 | Apache-2.0 OR MIT | murni Rust | snapshot: diagnostic/no_std |
| `x25519-dalek` | 2.0.1 | default-features=false; alloc, precomputed-tables, static_secrets, zeroize | 1.60 | BSD-3-Clause | murni Rust | snapshot: diagnostic/no_std |
| `zeroize` | 1.8.1 | default-features=false; alloc | 1.60 | Apache-2.0 OR MIT | tidak | snapshot: target |
| `subtle` | 2.6.1 | default-features=false | tidak dinyatakan | BSD-3-Clause | tidak | snapshot: target |
| `uniffi` | 0.32.2 | default-features=false; runtime; generator menambah cli | tidak dinyatakan | MPL-2.0 | transitif | snapshot: binding/Android; kewajiban NOTICE |
| `librqbit` | git package 9.0.0-rc.0, commit `4e5f94cbcf1d57ec500885c77cf1e24d70232d89` | default-features=false; rust-tls | tidak dinyatakan | Apache-2.0 | native transitif | snapshot: isolated Git diagnostic |
| `reqwest` | 0.12.24 | default-features=false; rustls-tls-webpki-roots | 1.64.0 | MIT OR Apache-2.0 | rustls/ring transitif | snapshot: preconfigured diagnostic |
| `leaky-bucket` (spike transitif) | 1.1.2 | default | 1.63 | MIT OR Apache-2.0 | murni Rust | snapshot: pin MSRV |
| `quick-xml` (rqbit UPnP transitif) | 0.41.0 | serialize melalui rqbit | 1.79 | MIT | murni Rust | snapshot: RUSTSEC-2026-0194/0195 dicatat |
| `ring` (transitif TLS) | 0.17.14 pada lockfile G0 | ring | 1.66.0 | Apache-2.0 AND ISC | C/assembly | kewajiban: cross-compile API 26 |
| `aws-lc-rs` (transitif SHA-1 rqbit) | 1.20.0 pada lockfile G0; rqbit meminta 1.12+ | default melalui sha1-ring | 1.71.0 | ISC AND (Apache-2.0 OR ISC) | C/assembly | kewajiban: audit/cross-compile; bukan provider TLS |

## MTProxy parser dan HMAC primitive

`stg-wire` menambahkan direct dependency `base64 =0.22.1` tanpa default features
(`alloc`) dan `hmac =0.13.0` tanpa default features (`zeroize`). Kedua paket sudah
ada dalam `rust/Cargo.lock`; karena graph juga memuat `base64 0.23.1`, lock entry
`stg-wire` menggunakan `base64 0.22.1`. Lock entry HMAC tetap memiliki dependency
`digest` saja. Source tag `hmac-v0.13.0` commit `0236c8eb50098dd7f277a71ab89caaeb1e7314df`
menunjukkan `zeroize = ["digest/zeroize"]`; fitur tersebut tidak menambah paket
lock baru dan tidak menjamin temporary stack/register/compiler. `sha2/zeroize`
sudah aktif dalam graph. Kedua dependency dipilih dengan default features dimatikan
sesuai kebutuhan `alloc`/`no_std`; kompatibilitas build host, no_std, dan Android
tetap harus dibuktikan melalui exact-head CI, bukan diasumsikan dari metadata.
Parser dan HMAC vector bersifat deterministic dan bukan bukti live Test DC.

## Larangan dan pemeriksaan

Graph harus menolak `openssl-sys`, `native-tls`, `rustls-platform-verifier`,
`crypto-hash`, `pqcrypto-*` yang tidak terawat, wrapper Telegram, SQLCipher, dan
full SurrealDB/BSL. `crypto-hash 0.3.4` telah diperiksa dan memakai OpenSSL pada
target non-macOS/Windows; karena itu tidak boleh menjadi backend SHA-1 G0.

Run historis `52612810347` menemukan MSRV `leaky-bucket 1.1.5`/parking_lot 0.13,
`quick-xml 0.37.5` (RUSTSEC-2026-0194/0195), Tokio 1.48.0
(RUSTSEC-2026-0386), dan konfigurasi `deny.toml` yang usang. Kandidat perbaikan pada
checkpoint tersebut adalah Tokio 1.53.5, leaky-bucket 1.1.2, rqbit commit `4e5f94c…`,
dan migrasi konfigurasi cargo-deny; hasil exact-head sekarang hanya dibaca dari
Status Board #2. Warning unmaintained seperti `backoff`, `bincode`, `chrono`, `instant`,
dan `basic-toml` harus ditinjau dari graph aktual, bukan dihapus secara diam-diam.
Jika AWS-LC/ring tidak mendukung Android, feature `torrent-rqbit` harus dinonaktifkan
melalui ADR yang ditinjau; jangan mengganti ke OpenSSL atau platform verifier.
