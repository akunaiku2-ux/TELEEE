# ADR-0017: Generate TL

- Status: **G1 parser/registry increment ditulis; generated constructors belum dipakai oleh runtime**.
- Tanggal: 2026-12-29 UTC.

## Konteks dan opsi

Generated constructor mempunyai dua pilihan utama: di-commit sebagai source atau
dibangkitkan saat build. Menyimpan source memudahkan review tetapi dapat drift dari
schema pin. Build-time generation menjaga satu sumber kebenaran, tetapi membutuhkan
verifikasi regenerasi dan integrasi build yang eksplisit.

## Keputusan

Untuk integrasi runtime berikutnya dipilih **build-time generation dari schema pin**;
generated constructor tidak di-commit. CLI `generate-registry` pada increment ini tetap
merupakan diagnostic output on-demand, bukan jalur runtime dan bukan bukti bahwa
build-time integration sudah ada. Output harus deterministik tanpa timestamp, path
mesin, atau iterasi map acak.

## Gerbang

Parser, CRC32, closure transitif lintas API/MTProto, tiga profil, diff dengan laporan
simbol wajib hilang, dan uji golden harus lulus sebelum generated constructors dipakai.
Closure menyertakan seluruh varian constructor untuk tipe yang direferensikan dan
menolak unknown root/type. Unknown constructor dan layer mismatch gagal tertutup.
Sebelum integrasi build-time, CI harus membuktikan regenerasi identik pada schema pin
yang sama. Hasil exact-head CI dicatat pada Status Board #2 dan PR #3.

## Verifikasi dan pemicu tinjau ulang

- Verifikasi berbasis remote CI untuk commit yang sama; tidak ada kompilasi lokal Rust
  yang diklaim. Live Test DC dan perangkat fisik tetap gerbang terpisah.
- Tinjau ulang keputusan jika schema pin, profil, kebijakan output, atau kebutuhan
  runtime berubah. Perubahan tersebut tidak boleh diam-diam mengubah source generated
  atau kontrak publik.
