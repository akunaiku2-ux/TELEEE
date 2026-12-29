# ADR-0017: Generate TL

- Status: **G0: profil/layer primitives; G1: generator penuh**.
- Tanggal: 2026-12-29 UTC.

## Keputusan

Generator dijalankan sebagai host CLI/build-time dan output generated harus
deterministik. Pada G0 belum ada output yang diklaim lengkap; G1 akan menentukan
apakah generated source di-commit atau dibangkitkan saat build dengan checksum dan
pin schema yang sama.

## Gerbang

Parser, CRC32, closure transitif, tiga profil, dan uji golden harus lulus sebelum
generated constructors dipakai. Unknown constructor dan layer mismatch gagal tertutup.
