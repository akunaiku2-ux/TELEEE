# TELEEE

Proyek scaffold core MTProto/PQC untuk Android `arm64-v8a`. Kontrak G0 saat ini adalah
**0.3.0 candidate**: 19 crate, input skema publik, ADR, kontrak, dan tiga workflow CI.
Exact-head CI dan binding Kotlin dicatat di Status Board #2; pengguna melaporkan AGENT-UI
telah dijalankan, tetapi konfirmasi pemetaan dan kepatuhan tag tetap terbuka. Tidak ada klaim fitur protokol lengkap,
live Test DC, GitHub Release, atau perangkat fisik.

- Aturan kerja: `AGENTS-CORE.md` dan indeks `AGENTS.md`.
- Progres/gerbang: `docs/core-progress.md`.
- Arsitektur: `docs/core-architecture.md`.
- Keputusan: `docs/adr/0001` sampai `0007`.
- Kontrak G0 0.3.0: `docs/contracts/`; checklist: `docs/g0-compliance-checklist.md`.
- Provenance skema/RSA: `schemas/PROVENANCE.md`.
- Audit dependensi: `docs/dependency-audit.md`.

Target: Rust 1.89.0, Android API 26+, `aarch64-linux-android`, alignment ELF
minimal `0x4000`. Kompilasi lokal dilarang; verifikasi berjalan di GitHub Actions.
Brand/applicationId scaffold: TELEEE / `io.github.akunaiku2ux.teleee`.

## Menjalankan verifikasi

Setelah lockfile tersedia, workflow `ci-core` dan `ci-android-ffi` dapat dipicu
secara manual melalui `workflow_dispatch`, atau melalui PR/push yang memenuhi filter
workflow. Push branch sesi hanya memicu push workflow bila targetnya `main`; verifikasi
branch sesi dapat memakai event PR atau `workflow_dispatch` pada SHA head lengkap.
Workflow Test DC hanya
`workflow_dispatch` dan memerlukan persetujuan eksplisit serta `STG_TEST_DC_ONLY=1`.
Jangan membuat tag pada commit `[skip ci]`; tag lama `core-contract-v0.1.0` tetap
**non-compliant dan tidak boleh dipakai atau dipindahkan**. Tag kontrak baru hanya
dibuat setelah seluruh gerbang G0 yang dapat diverifikasi lulus pada exact head.

## Lisensi dan risiko akun

Kode scaffold core dilisensikan di bawah **Apache-2.0**; kewajiban dependensi dan notice
tercatat di `NOTICE-CORE.md`. Lihat `docs/security.md` untuk model ancaman. Jangan
memasukkan API hash, token, private key, atau kredensial akun ke repositori. Test DC
memerlukan akun test yang telah didaftarkan; jangan memakai akun produksi untuk probe.
