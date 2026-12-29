# TELEEE

Proyek scaffold core MTProto/PQC untuk Android `arm64-v8a`. Status saat ini adalah
**G0 DRAFT**: 19 crate, input skema publik, ADR, kontrak kandidat, dan workflow CI
diteliti/ditulis; belum ada klaim fitur protokol lengkap, live Test DC, atau
perangkat fisik.

- Aturan kerja: `AGENTS-CORE.md` dan indeks `AGENTS.md`.
- Progres/gerbang: `docs/core-progress.md`.
- Arsitektur: `docs/core-architecture.md`.
- Keputusan: `docs/adr/0001` sampai `0007`.
- Kontrak kandidat: `docs/contracts/`.
- Provenance skema/RSA: `schemas/PROVENANCE.md`.
- Audit dependensi: `docs/dependency-audit.md`.

Target: Rust 1.89.0, Android API 26+, `aarch64-linux-android`, alignment ELF
minimal `0x4000`. Kompilasi lokal dilarang; verifikasi berjalan di GitHub Actions.
Brand/applicationId scaffold: TELEEE / `io.github.akunaiku2ux.teleee`.

## Menjalankan verifikasi

Setelah lockfile tersedia, workflow `ci-core` dan `ci-android-ffi` dapat dipicu
secara manual atau melalui commit tanpa `[skip ci]`. Workflow Test DC hanya
`workflow_dispatch` dan memerlukan persetujuan eksplisit. Jangan membuat tag pada
commit `[skip ci]`; tag `core-contract-v0.1.0` menunggu kedua batch hijau dan review.

## Lisensi dan risiko akun

Lihat `NOTICE-CORE.md` untuk kewajiban dependensi dan `docs/security.md` untuk
model ancaman. Jangan memasukkan API hash, token, private key, atau kredensial akun
ke repositori. Test DC memerlukan akun test yang telah didaftarkan; jangan memakai
akun produksi untuk probe.
