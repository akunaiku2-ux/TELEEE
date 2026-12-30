# ADR-0007: Protocol Lab, Test DC, dan batching CI

- Status: **G0 REVIEW COMPLETE — live Test DC/perangkat fisik tetap tidak dijalankan**.
- Tanggal: 2026-12-30 UTC.

## Keputusan

`ci-testdc-manual.yml` hanya dapat dijalankan manual. Probe live mensyaratkan
`STG_TEST_DC_ONLY=1`, profil Test DC terpisah, dan saat ini mengembalikan
`NotImplemented` karena implementasi handshake/login belum ada. Self-check dan
PQC diagnostic tidak boleh dilaporkan sebagai live exchange.

Seluruh kode, test, manifest, dan dokumen ditulis lebih dulu, lalu self-review
BAB 28 dilakukan. Checkpoint menggunakan `[skip ci]`; setelah lengkap hanya satu
batch verifikasi remote yang dipicu. Lockfile perdana diperoleh melalui job
bootstrap remote tanpa kompilasi lokal. Merge dan tag tidak dilakukan sebelum
gerbang hijau dan ditinjau; sesi berhenti tepat sebelum merge dan menunggu
pengguna memilih **Continue**.

## Gerbang terpisah

Test DC nyata, login akun test yang telah didaftarkan, dan perangkat fisik Android
tidak diverifikasi pada gelombang ini. Setiap run harus mencatat run ID, hasil,
dan keterbatasan; kegagalan tidak boleh disamarkan sebagai sukses.
