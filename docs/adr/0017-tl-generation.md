# ADR-0017: Generate TL

- Status: **G1 parser/registry increment ditulis; generated constructors belum dipakai oleh runtime**.
- Tanggal: 2026-12-29 UTC.

## Keputusan

Generator dijalankan sebagai host CLI dan menghasilkan registry teks secara on-demand.
Untuk increment ini tidak ada generated constructor yang di-commit atau dipakai oleh
`stg-tl`; integrasi build-time serta typed serializer tetap pekerjaan G1 berikutnya.
Output deterministik tanpa timestamp, path mesin, atau iterasi map acak, dengan pin
schema yang sama.

## Gerbang

Parser, CRC32, closure transitif lintas API/MTProto, tiga profil, dan uji golden harus
lulus sebelum generated constructors dipakai. Closure menyertakan seluruh varian
constructor untuk tipe yang direferensikan dan menolak unknown root/type. Unknown
constructor dan layer mismatch gagal tertutup. Hasil exact-head CI dicatat pada
Status Board #2 dan PR #3.
