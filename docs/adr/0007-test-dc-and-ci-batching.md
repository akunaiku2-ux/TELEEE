# ADR-0007: Protocol Lab, Test DC, dan batching CI

- Status: **G0 REVIEW — live Test DC/perangkat fisik tetap tidak dijalankan**.
- Tanggal: 2026-12-30 UTC.

## Keputusan

`ci-testdc-manual.yml` hanya dapat dijalankan manual dengan persetujuan eksplisit.
Probe live mensyaratkan `STG_TEST_DC_ONLY=1`, profil Test DC terpisah, dan saat ini
mengembalikan `NotImplemented { operation, target_wave = G1 }` karena implementasi
handshake/login belum ada. Self-check dan PQC diagnostic tidak boleh dilaporkan
sebagai live exchange.

Checkpoint ditulis dengan `[skip ci]`; verifikasi final dijalankan sebagai satu batch
`workflow_dispatch` pada SHA exact-head. `--no-verify` hanya digunakan bila diperlukan
untuk mencegah hook mengubah histori commit, bukan sebagai pengganti CI. Job bootstrap
sementara adalah riwayat dan telah dihapus. Merge dan tag tidak dilakukan sebelum
gerbang yang disyaratkan hijau dan binding Kotlin terverifikasi pada exact head.
Konfirmasi AGENT-UI untuk Issue #4 adalah gerbang G4 sesuai ADR-0023, bukan bukti yang
boleh diarang oleh core. Test DC dan perangkat fisik tetap gerbang terpisah.

## Gerbang terpisah

Test DC nyata, login akun test yang telah didaftarkan, dan perangkat fisik Android
tidak diverifikasi pada gelombang ini. Setiap run harus mencatat run ID, hasil,
dan keterbatasan; kegagalan tidak boleh disamarkan sebagai sukses.
