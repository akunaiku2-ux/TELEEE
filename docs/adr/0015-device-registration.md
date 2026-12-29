# ADR-0015: Pendaftaran dan pencabutan perangkat

- Status: **DESAIN G2 — state machine awal ada di stg-sync**.
- Tanggal: 2026-12-29 UTC.

## Keputusan yang direncanakan

Perangkat baru melalui `Unknown -> VerificationRequested -> WaitingVerification ->
Trusted` atau `Revoked`. Verifikasi menggunakan tanda tangan PQC dan kanal yang
terpisah; perangkat revoked tidak boleh kembali trusted. Recovery memerlukan
persetujuan eksplisit dan tidak boleh melewati verifikasi.

## Gerbang

Uji dua perangkat offline, pencabutan, anti-replay, dan pemulihan setelah restart
wajib sebelum delta diterima.
