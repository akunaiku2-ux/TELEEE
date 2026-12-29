# ADR-0013: Penghapusan dan referensi

- Status: **DESAIN G2/G3 — purge belum diimplementasikan**.
- Tanggal: 2026-12-29 UTC.

## Keputusan yang direncanakan

Penghapusan permanen hanya setelah perintah eksplisit `purge`, retensi yang diaktifkan
pengguna, dan pemeriksaan referensi blok/file/versi/share/perangkat yang belum
sinkron. Scanner, cache cleaner, dan sync tidak boleh menghapus pesan Telegram.
Mode `safe_read_only` menolak semua mutasi.

## Gerbang

Model referensi, tombstone, retensi versi, dan uji referensi silang harus didokumentasikan
serta diuji sebelum purge tersedia.
