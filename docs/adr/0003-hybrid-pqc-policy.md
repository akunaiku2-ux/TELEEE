# ADR-0003: Kebijakan PQC Hybrid

- Status: **G0 REVIEW — diagnostic deterministik; audit independen/uji target tetap gerbang terpisah**.
- Tanggal: 2026-12-30 UTC.

## Keputusan

Kandidat yang dipin adalah `ml-kem 0.3.8` (ML-KEM-768), `ml-dsa 0.1.3`
(ML-DSA-65), `x25519-dalek 2.0.1`, `subtle 2.6.1`, dan `zeroize 1.8.1`.
Tidak ada primitif kripto/CSPRNG/PQC yang ditulis manual. G0 hanya menjalankan
diagnostic deterministik dengan seed tetap; ia bukan implementasi key management,
envelope hybrid, atau CSPRNG produksi.

## Status audit dan ukuran

Source FIPS 203/204 dan API crate telah diperiksa secara statis. Spreadsheet primer
NIST juga telah dibaca pada 2026-12-30 UTC: FIPS 203 mempunyai 2 potential updates,
FIPS 204 mempunyai 12 potential-update rows (last updated 2026-07-31). NIST menyebut
koreksi tersebut potensial, bukan perubahan resmi; daftar errata tidak membuktikan
audit atau kepatuhan implementasi crate. Untuk ML-DSA-65, source mencatat signing key
4032 byte, verifying key 1952 byte, dan signature 3309 byte. Ukuran dan behavior pada
`aarch64`, constant-time, serta audit independen tiap crate belum dibuktikan oleh build
atau audit remote. Tidak ada klaim bahwa crate telah diaudit independen hanya karena
berasal dari RustCrypto.

## Konsekuensi dan gerbang

Produksi memerlukan CSPRNG yang dapat gagal, domain separation, KDF pengikat
ciphertext, zeroization, vektor emas, dan uji tamper. Jika audit gagal, operasi
PQC harus mengembalikan error bertipe; jangan menyembunyikan fallback classical
sebagai keberhasilan PQC. Parameter Argon2id untuk RAM 4 GB masih belum diketahui
 dan memerlukan benchmark perangkat.
