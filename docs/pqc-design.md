# Desain PQC hybrid — status G0

Status: **diagnostic primitif deterministik saja**. Tidak ada envelope PQC produksi,
key backup, folder sharing zero-knowledge, atau Ghost Chat yang diklaim selesai.

## Konstruksi yang direncanakan

Hybrid direncanakan menggabungkan X25519 dan ML-KEM-768 dengan domain separation,
KDF yang mengikat ciphertext/konteks, dan AEAD frame. Konstruksi ini belum
diimplementasikan; jangan menyamakan diagnostic round-trip dengan X-Wing/RFC 9180.
ML-DSA-65 dipilih untuk tanda tangan delta/sync setelah audit; ML-KEM-768 untuk KEM.

## Crate dan bukti

- `ml-kem 0.3.8`: source FIPS 203/API diperiksa; fitur `alloc`,`zeroize`, tanpa
  getrandom pada spike. Audit independen dan constant-time `aarch64` belum diketahui.
- `ml-dsa 0.1.3`: source FIPS 204/API diperiksa; fitur `alloc`,`zeroize`, tanpa
  getrandom. ML-DSA-65 source mencatat signing key 4032 byte, verifying key 1952
  byte, signature 3309 byte.
- `x25519-dalek 2.0.1`: source API diperiksa; `static_secrets` untuk diagnostic.
- `subtle 2.6.1` dan `zeroize 1.8.1`: dipakai untuk perbandingan/zeroization; tidak
  ada implementasi primitif manual.

Semua crate harus melewati `cargo-audit`/`cargo-deny`. Status “teraudit” tidak boleh
diinfer dari nama RustCrypto; audit independen, CVE/errata, dan dukungan target harus
dicatat dari evidence aktual. Spreadsheet primer NIST telah diperiksa pada
**2026-12-30 UTC**: FIPS 203 mempunyai **2 potential updates** (Appendix A zeta
note dan komentar Algorithm 15), sedangkan FIPS 204 mempunyai **12 potential-update
rows**, terakhir diperbarui **2026-07-31** (termasuk notasi/link, NTT, variabel M',
batas Algorithm 40, dan angka repetisi/loop signing). NIST menyebut koreksi tersebut
sebagai **potential corrections**, bukan perubahan resmi yang memperkenalkan
persyaratan teknis baru. Sumber: `https://csrc.nist.gov/files/pubs/fips/203/final/docs/fips-203-potential-updates.xlsx`
dan `https://csrc.nist.gov/files/pubs/fips/204/final/docs/fips-204-potential-updates.xlsx`.
Pemeriksaan daftar errata pada G0 tidak berarti implementasi crate telah diaudit atau
memenuhi revisi masa depan; klaim kepatuhan implementasi tetap **belum diketahui** dan
PQC produksi tetap ditahan sampai tinjauan sumber primer selesai.

## Format dan keamanan

Format `PQF1`/`PQKB`, AAD per frame, nonce uniqueness, zeroization, dan vektor emas
belum diimplementasikan. Setiap verifikasi/tag/hash/signature invalid harus gagal
tertutup. Tidak boleh ada nonce reuse untuk plaintext berbeda dan tidak boleh ada
fallback unauthenticated.

Parameter Argon2id untuk ponsel RAM 4 GB **belum diketahui**. G2 harus menambahkan
benchmark satu operasi berat pada satu waktu, header parameter, batas memori, dan
uji perangkat. CSPRNG produksi harus dapat gagal; seed tetap hanya untuk test.

## Model ancaman dan hierarki kunci

Ancaman utama adalah pencurian master key, nonce reuse, ciphertext tamper, perangkat
revoked, dan downgrade ke classical-only. Hierarki yang direncanakan adalah master
key → turunan domain untuk drive/sync/Ghost Chat → kunci frame/envelope. Setiap
turunan mempunyai domain separator dan epoch; master key tidak pernah diekspor
plaintext. Keystore/backup dan rotasi mengikuti ADR-0009.

## Format byte yang direncanakan

- `PQF1`: magic/version, scope, epoch, nonce, AAD, frame length, ciphertext, tag.
- `PQKB`: magic/version, wrapped master key, KDF parameters, salt, nonce, tag.
- Amplop sync/Ghost Chat: versi, device/epoch, sequence, recipients, ciphertext, tag,
  dan signature ML-DSA setelah key management tersedia.

Layout final, canonicalization, dan vektor emas belum dibekukan pada G0. Versi tak
kenal harus ditolak. Tidak ada nonce reuse untuk plaintext berbeda, termasuk retry,
resume, crash recovery, backup, dan dua perangkat.

## Ghost Chat state machine dan batas jaminan

Sesi direncanakan `New -> Handshake -> Active -> Rotating -> Closed`, dengan
`Revoked` sebagai terminal. Ratchet/epoch dan analisisnya mengikuti ADR-0016; belum
ada implementasi. Jaminan G0 hanya diagnostic primitif deterministik, bukan
zero-knowledge sharing, Ghost Chat, atau proteksi terhadap key compromise.

## Audit dan bukti

Source FIPS 203/204 dan API diperiksa pada pin yang tercantum. Status audit
independen, constant-time pada `aarch64`, CVE/errata, dan ukuran pada target masih
memerlukan evidence remote/perangkat. Jangan menyamakan label RustCrypto dengan
audit independen.
