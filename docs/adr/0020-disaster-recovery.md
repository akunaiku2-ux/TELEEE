# ADR-0020: Pemulihan bencana

- Status: **DESAIN G2/G5 — belum diimplementasikan**.
- Tanggal: 2026-12-29 UTC.

## Keputusan yang direncanakan

Dengan sync aktif, akun Telegram + cadangan PQKB harus cukup untuk membangun ulang
katalog dan membuka file. Tanpa sync, metadata minimum terenkripsi pada tiap part harus
memungkinkan scanner menyusun file/folder/versi. Jika kunci hilang, data dinyatakan
tidak dapat dipulihkan.

## Gerbang

Skenario kehilangan semua perangkat, restore PQKB, scanner metadata, dan uji kunci
hilang harus menjadi acceptance test, bukan sekadar dokumentasi.
