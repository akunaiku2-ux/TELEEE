# ADR-0005: TLS, rusqlite, dan kebijakan dependensi

- Status: **G0 REVIEW — policy/pin aktual ditinjau; exact-head evidence: Status Board #2**.
- Tanggal: 2026-12-30 UTC.

## Keputusan

TLS inti memakai `rustls 0.23.47` (sesuai `Cargo.toml` dan `Cargo.lock`) dengan provider **ring** dan
`webpki-roots 1.0.12` yang dibangun eksplisit di `stg-net`. Untuk spike downloader,
reqwest **0.12.24** memakai feature `rustls-tls-webpki-roots`; client diagnostic
mematikan root bawaan dan proxy lalu memakai `use_preconfigured_tls` dengan config
yang sama. Tidak ada OpenSSL, `native-tls`, `rustls-platform-verifier`, atau
`crypto-hash` yang diizinkan pada graph G0.

`rusqlite` dikunci pada `0.43.0` dengan `bundled`; SQLCipher dilarang. Tokio
dikunci pada `1.53.5` karena RUSTSEC-2026-0386; spike rqbit memakai commit Git
`4e5f94c…` agar reqwest tetap 0.12 dan quick-xml dapat dinaikkan ke 0.41.
Semua dependensi harus melewati `cargo-deny` dan `cargo-audit`, termasuk lisensi
dan advisory transitif. AWS-LC yang muncul hanya melalui backend SHA-1 rqbit
harus diaudit secara terpisah; ia tidak boleh menggantikan provider ring pada TLS.

## Bukti dan keterbatasan

Inspeksi source reqwest 0.12.24 menunjukkan `rustls-tls-webpki-roots` mengaktifkan
`__rustls-ring` dan roots webpki tanpa platform verifier. `use_preconfigured_tls`
menerima `rustls::ClientConfig` dan memakai branch `BuiltRustls`. Ini adalah bukti
source, bukan bukti runtime atau perangkat fisik. Hasil lockfile, host/Android build,
diagnostic tanpa network, `cargo-deny`, dan `cargo-audit` pada exact head dicatat di
Status Board #2; hasil historis tidak dipakai sebagai bukti head berikutnya. Audit
independen seluruh transitive dependency dan status unmaintained tetap memerlukan
review sumber, bukan diasumsikan dari job hijau.

Detail versi/feature/MSRV/lisensi/C-toolchain dicatat pada
`docs/dependency-audit.md`; nilai yang belum diketahui ditandai eksplisit rather
than diasumsikan.
