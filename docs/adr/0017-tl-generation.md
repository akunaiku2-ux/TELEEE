# ADR-0017: Generate TL

- Status: **G1 parser/registry dan build-time constructor metadata ditulis; Rust code checkpoint `59da125` lulus CI remote, sedangkan typed field serializer belum selesai**.
- Tanggal: 2026-12-29 UTC.

## Konteks dan opsi

Generated constructor mempunyai dua pilihan utama: di-commit sebagai source atau
dibangkitkan saat build. Menyimpan source memudahkan review tetapi dapat drift dari
schema pin. Build-time generation menjaga satu sumber kebenaran, tetapi membutuhkan
verifikasi regenerasi dan integrasi build yang eksplisit.

## Keputusan

Untuk integrasi runtime dipilih **build-time generation dari schema pin**;
generated source tidak di-commit. `stg-tl/build.rs` sekarang membangkitkan metadata
constructor ke `OUT_DIR`, dan fitur Cargo `bot-worker`, `drive-only`, serta
`chat-full` di-union secara aditif. CLI `generate-registry` tetap diagnostic
output on-demand; metadata build-time hanya memuat identitas constructor (kategori,
nama, ID, computed ID, explicit ID), bukan struct field atau serializer typed
lengkap. Output harus deterministik tanpa timestamp, path mesin, atau iterasi map
acak.

## Gerbang

Parser, CRC32, closure transitif lintas API/MTProto, tiga profil, diff dengan laporan
simbol wajib hilang, dan uji golden harus lulus sebelum generated constructors dipakai.
Closure menyertakan seluruh varian constructor untuk tipe yang direferensikan, termasuk
root tipe abstrak, dan menolak unknown root/type. Unknown constructor, constructor ID
ambigu, duplicate definisi dengan semantik berbeda, dan layer mismatch gagal tertutup.
CI harus membuktikan regenerasi identik pada schema pin yang sama, uji tiap profil,
feature union, dan build `no_std` tiap profil. Rust code checkpoint `59da125` telah
lulus core run `52697353406` dan Android run `52697353415`; hasil head PR berikutnya
dicatat pada Status Board #2 dan PR #3 setelah run selesai.

## Verifikasi dan pemicu tinjau ulang

- Verifikasi berbasis remote CI untuk commit yang sama; tidak ada kompilasi lokal Rust
  yang diklaim. Live Test DC dan perangkat fisik tetap gerbang terpisah.
- Tinjau ulang keputusan jika schema pin, profil, kebijakan output, atau kebutuhan
  runtime berubah. Perubahan tersebut tidak boleh diam-diam mengubah source generated
  atau kontrak publik.
