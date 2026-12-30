# Inventory dependensi G0

Tanggal metadata: 2026-12-30 UTC. Tabel ini mencatat dependensi langsung dan
beberapa transitif kunci. “Belum diketahui” berarti belum ada bukti; CI lockfile,
`cargo-deny`, `cargo-audit`, dan build Android harus melengkapi/validasi bidang itu.
Metadata registry bukan bukti kompilasi.

Bukti code head `877c3d1b42ed1afeff54e74a3311bbcaa2d3fb58`: core run
`52722135756` (host/no_std/supply-chain) dan Android run `52722135748` berhasil.
Status per baris yang bertuliskan `menunggu CI` adalah snapshot sebelum run
tersebut. Hasil ini historis dan tidak memverifikasi head 0.3.0; exact-head CI dan
status tag baru akan dicatat di Status Board #2 setelah run tersedia.

| Crate | Versi/pin | Feature yang diaktifkan | MSRV | Lisensi | C/C++/assembly | Status Android/advisory |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `thiserror` | 2.0.18 | default | 1.68 | MIT OR Apache-2.0 | tidak | host/Android belum diuji; audit menunggu |
| `tokio` | 1.53.5 | fs, io-util, macros, rt, rt-multi-thread, sync, time | 1.71 | MIT | transitif native | RUSTSEC-2026-0386 diperbaiki; build target menunggu CI |
| `rustls` | 0.23.47 | default-features=false; ring, std, tls12 | 1.71 | Apache-2.0 OR ISC OR MIT | ring: C/assembly | provider ring; build target menunggu |
| `webpki-roots` | 1.0.12 | default | 1.71 | CDLA-Permissive-2.0 | tidak | roots eksplisit; audit lisensi menunggu |
| `rusqlite` | 0.43.0 | default-features=false; bundled | 1.89.0 | MIT | SQLite C bundled | FTS5/Android cross-link menunggu CI |
| `surrealkv` | 1.4.0, vendor tag `v1.4.0` (`b0e974d…`) | default-features=false; patch hash lokal | 1.86 | Apache-2.0 | transitif native | tulis/baca/baca-versi Android menunggu CI |
| `twox-hash` (patch transitif SurrealKV) | 2.1.5 | default-features=false; alloc, xxhash32, xxhash64, xxhash3_64 | 1.81 | MIT | murni Rust | menggantikan `xxhash-rust` BSL-1.0; verifikasi CI menunggu |
| `ml-kem` | 0.3.8 | default-features=false; alloc, zeroize | 1.89 | Apache-2.0 OR MIT | murni Rust | diagnostic/no_std menunggu CI |
| `ml-dsa` | 0.1.3 | default-features=false; alloc, zeroize | 1.87 | Apache-2.0 OR MIT | murni Rust | diagnostic/no_std menunggu CI |
| `x25519-dalek` | 2.0.1 | default-features=false; alloc, precomputed-tables, static_secrets, zeroize | 1.60 | BSD-3-Clause | murni Rust | diagnostic/no_std menunggu CI |
| `zeroize` | 1.8.1 | default-features=false; alloc | 1.60 | Apache-2.0 OR MIT | tidak | target menunggu CI |
| `subtle` | 2.6.1 | default-features=false | tidak dinyatakan | BSD-3-Clause | tidak | target menunggu CI |
| `uniffi` | 0.32.2 | default-features=false; runtime; generator menambah cli | tidak dinyatakan | MPL-2.0 | transitif | binding/Android menunggu CI; kewajiban NOTICE |
| `librqbit` | git package 9.0.0-rc.0, commit `4e5f94cbcf1d57ec500885c77cf1e24d70232d89` | default-features=false; rust-tls | tidak dinyatakan | Apache-2.0 | native transitif | isolated Git diagnostic; host/Android/audit menunggu CI |
| `reqwest` | 0.12.24 | default-features=false; rustls-tls-webpki-roots | 1.64.0 | MIT OR Apache-2.0 | rustls/ring transitif | preconfigured diagnostic menunggu CI |
| `leaky-bucket` (spike transitif) | 1.1.2 | default | 1.63 | MIT OR Apache-2.0 | murni Rust | pin MSRV; host/Android menunggu CI |
| `quick-xml` (rqbit UPnP transitif) | 0.41.0 | serialize melalui rqbit | 1.79 | MIT | murni Rust | RUSTSEC-2026-0194/0195 diperbaiki; graph menunggu CI |
| `ring` (transitif TLS) | 0.17.14 pada lockfile G0 | ring | 1.66.0 | Apache-2.0 AND ISC | C/assembly | harus cross-compile API 26 |
| `aws-lc-rs` (transitif SHA-1 rqbit) | 1.20.0 pada lockfile G0; rqbit meminta 1.12+ | default melalui sha1-ring | 1.71.0 | ISC AND (Apache-2.0 OR ISC) | C/assembly | wajib diaudit dan cross-compile; bukan provider TLS |

## Larangan dan pemeriksaan

Graph harus menolak `openssl-sys`, `native-tls`, `rustls-platform-verifier`,
`crypto-hash`, `pqcrypto-*` yang tidak terawat, wrapper Telegram, SQLCipher, dan
full SurrealDB/BSL. `crypto-hash 0.3.4` telah diperiksa dan memakai OpenSSL pada
target non-macOS/Windows; karena itu tidak boleh menjadi backend SHA-1 G0.

Run `52612810347` menemukan MSRV `leaky-bucket 1.1.5`/parking_lot 0.13,
`quick-xml 0.37.5` (RUSTSEC-2026-0194/0195), Tokio 1.48.0
(RUSTSEC-2026-0386), dan konfigurasi `deny.toml` yang usang. Perbaikan kandidat
pada checkpoint ini adalah Tokio 1.53.5, leaky-bucket 1.1.2, rqbit commit
`4e5f94c…`, dan migrasi konfigurasi cargo-deny; hasilnya belum dapat diklaim
sebelum run baru selesai. Warning unmaintained seperti `backoff`, `bincode`,
`chrono`, `instant`, dan `basic-toml` harus ditinjau dari graph aktual, bukan
dihapus secara diam-diam. Jika AWS-LC/ring tidak mendukung Android, feature
`torrent-rqbit` harus dinonaktifkan melalui ADR yang ditinjau; jangan mengganti
ke OpenSSL atau platform verifier.
