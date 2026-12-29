# ADR-0018: Anggaran sumber daya

- Status: **DRAFT G0 — angka desain, benchmark perangkat belum ada**.
- Tanggal: 2026-12-29 UTC.

## Keputusan

Default desain: transfer buffer global 64 MiB, cache chunk streaming 32 MiB per file
dengan batas total, read-ahead maksimal 1 MiB, dan tidak ada channel async tak
terbatas. Paralelisme disesuaikan dengan profil perangkat dan battery saver; startup
tidak menunggu jaringan.

## Gerbang

Benchmark RAM 4 GB, temperatur, foreground service, process death, dan penggunaan
baterai harus dilakukan pada perangkat fisik. Angka CI hanya untuk mock/deterministik,
bukan klaim performa perangkat.
