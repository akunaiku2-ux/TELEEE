# ADR-0001: Nama brand dan applicationId

- Status: **G0 REVIEW — keputusan scaffold ditinjau; exact-head evidence pending di Status Board #2**.
- Tanggal: 2026-12-30 UTC.

## Keputusan

Brand scaffold adalah **TELEEE** dengan Android `applicationId`
`io.github.akunaiku2ux.teleee`. Toolchain dikunci pada Rust **1.89.0**, dan
`TL_LAYER` input lokal dikunci pada **237**.

## Alasan

Reverse-domain diturunkan dari pemilik repositori GitHub agar tidak memakai
namespace generik yang belum tentu dimiliki. Identitas ini hanya untuk scaffold
core; `app-android/**` dan area AGENT-UI tidak disentuh.

## Konsekuensi dan gerbang

Ketersediaan `applicationId` di Play Console, kepemilikan namespace, dan
konsistensi dengan branding AGENT-UI harus diverifikasi sebelum build rilis.
Tidak ada klaim bahwa aplikasi sudah diterbitkan atau bahwa layer 237 adalah
layer resmi terbaru. Perubahan identitas setelah kontrak dibekukan memerlukan
ADR baru dan migrasi eksplisit.
