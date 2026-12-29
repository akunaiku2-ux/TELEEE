# Inventory dependensi G0

Tanggal metadata: 2026-12-29 UTC. Tabel ini mencatat dependensi langsung dan
beberapa transitif kunci. “Belum diketahui” berarti belum ada bukti; CI lockfile,
`cargo-deny`, `cargo-audit`, dan build Android harus melengkapi/validasi bidang itu.
Metadata registry bukan bukti kompilasi.

| Crate | Versi/pin | Feature yang diaktifkan | MSRV | Lisensi | C/C++/assembly | Status Android/advisory |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `thiserror` | 2.0.18 | default | 1.68 | MIT OR Apache-2.0 | tidak | host/Android belum diuji; audit menunggu |
| `tokio` | 1.48.0 | fs, io-util, macros, rt, rt-multi-thread, sync, time | 1.71 | MIT | transitif native | target belum diuji |
| `rustls` | 0.23.49 | default-features=false; ring, std, tls12 | 1.71 | Apache-2.0 OR ISC OR MIT | ring: C/assembly | provider ring; build target menunggu |
| `webpki-roots` | 1.0.12 | default | 1.71 | CDLA-Permissive-2.0 | tidak | roots eksplisit; audit lisensi menunggu |
| `rusqlite` | 0.43.0 | default-features=false; bundled | 1.89.0 | MIT | SQLite C bundled | FTS5/Android cross-link menunggu CI |
| `surrealkv` | 1.4.0 | default-features=false | 1.86 | Apache-2.0 | transitif native | tulis/baca/baca-versi Android menunggu CI |
| `ml-kem` | 0.3.8 | default-features=false; alloc, zeroize | 1.89 | Apache-2.0 OR MIT | murni Rust | diagnostic/no_std menunggu CI |
| `ml-dsa` | 0.1.3 | default-features=false; alloc, zeroize | 1.87 | Apache-2.0 OR MIT | murni Rust | diagnostic/no_std menunggu CI |
| `x25519-dalek` | 2.0.1 | default-features=false; alloc, precomputed-tables, static_secrets, zeroize | 1.60 | BSD-3-Clause | murni Rust | diagnostic/no_std menunggu CI |
| `zeroize` | 1.8.1 | default-features=false; alloc | 1.60 | Apache-2.0 OR MIT | tidak | target menunggu CI |
| `subtle` | 2.6.1 | default-features=false | tidak dinyatakan | BSD-3-Clause | tidak | target menunggu CI |
| `uniffi` | 0.32.2 | default-features=false; runtime; generator menambah cli | tidak dinyatakan | MPL-2.0 | transitif | binding/Android menunggu CI; kewajiban NOTICE |
| `librqbit` | git 8.1.1, commit `00b97485160ff5b5aa2b379ea0815d568ec665f0` | default-features=false; rust-tls | tidak dinyatakan | Apache-2.0 | native transitif | isolated host/Android spike menunggu CI |
| `reqwest` | 0.12.24 | default-features=false; rustls-tls-webpki-roots | 1.64.0 | MIT OR Apache-2.0 | rustls/ring transitif | preconfigured diagnostic menunggu CI |
| `ring` (transitif TLS) | lockfile menentukan; metadata 0.17.14 | ring | 1.66.0 untuk metadata tersebut | Apache-2.0 AND ISC | C/assembly | harus cross-compile API 26 |
| `aws-lc-rs` (transitif SHA-1 rqbit) | lockfile menentukan; rqbit meminta 1.12+ | default melalui sha1-ring | metadata terbaru 1.71 | ISC AND (Apache-2.0 OR ISC) | C/assembly | wajib diaudit dan cross-compile; bukan provider TLS |

## Larangan dan pemeriksaan

Graph harus menolak `openssl-sys`, `native-tls`, `rustls-platform-verifier`,
`crypto-hash`, `pqcrypto-*` yang tidak terawat, wrapper Telegram, SQLCipher, dan
full SurrealDB/BSL. `crypto-hash 0.3.4` telah diperiksa dan memakai OpenSSL pada
target non-macOS/Windows; karena itu tidak boleh menjadi backend SHA-1 G0.

Belum ada hasil `cargo-audit` atau `cargo-deny` yang dapat diklaim. Semua advisory
terbuka, crate unmaintained, lisensi transitif, dan kebutuhan compiler C harus
ditinjau dari lockfile serta log CI. Jika AWS-LC/ring tidak mendukung Android,
feature `torrent-rqbit` harus dinonaktifkan dan cadangan ADR-0006 dipakai; jangan
mengganti ke OpenSSL atau platform verifier.
