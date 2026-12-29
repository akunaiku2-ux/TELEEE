# ADR-0019: Penamaan part Telegram

- Status: **DESAIN G2 — belum diimplementasikan**.
- Tanggal: 2026-12-29 UTC.

## Keputusan yang direncanakan

Nama part harus dapat dipulihkan jika database hilang, mempertahankan urutan, dan
menghindari collision antar akun/channel. Randomisasi nama dibatasi oleh metadata
terenkripsi; tidak ada penghapusan pesan sebagai bagian dari penamaan.

## Gerbang

Skema nama, metadata minimum, recovery scanner, dan uji database hilang harus disepakati
sebelum upload drive diaktifkan.
