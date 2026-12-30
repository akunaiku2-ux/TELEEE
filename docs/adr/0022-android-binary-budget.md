# ADR-0022: Anggaran ukuran binary Android G0

- Status: **G0 REVIEW — batas CI scaffold; bukan benchmark perangkat atau release gate G5**.
- Tanggal: 2026-12-29 UTC.

## Keputusan

CI Android menolak `libstg_ffi.so` arm64-v8a yang lebih besar dari **64 MiB**
(`67.108.864` byte) pada build release scaffold yang diperiksa. CI mencatat ukuran byte,
memeriksa ELF `AArch64`, simbol ekspor UniFFI/core, dan setiap LOAD segment minimal
`0x4000`. Angka ini adalah batas awal yang dipilih untuk mencegah regresi ukuran
tak terkendali; BAB 20.2 mensyaratkan perbandingan dengan ambang tetapi tidak
memberi angka, sehingga keputusan ini dicatat secara eksplisit.

## Alasan dan batas

Batas ini hanya untuk artifact scaffold exact-head. Ia bukan klaim ukuran rilis,
performa RAM, atau hasil pada perangkat fisik. Profil release, kontribusi dependensi
besar, dan anggaran akhir harus diukur pada G5 tanpa mengubah `panic = "unwind"`.
Tidak ada dependensi baru atau perubahan graph untuk keputusan ini.

## Gerbang

Run Android exact-head harus lulus pemeriksaan ukuran/arsitektur/simbol/alignment
serta binding dan checksum. Kegagalan ukuran harus diperbaiki melalui perubahan
graph atau profil yang ditinjau, bukan dengan menaikkan batas diam-diam.
