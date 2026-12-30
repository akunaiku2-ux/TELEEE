# TELEEE

Proyek scaffold core MTProto/PQC untuk Android `arm64-v8a`. Kontrak G0 saat ini adalah
**0.3.0**: 19 crate, input skema publik, ADR, kontrak, dan tiga workflow core CI.
Exact-head CI, binding Kotlin, dan tag dicatat di Status Board #2. Tag
`core-contract-v0.3.0` menunjuk `a725dc8`; commit koordinasi berikutnya tidak memindahkan
tag tersebut. AGENT-UI telah
menjalankan scaffold; peta core→UI ada di `docs/contracts/ui-handoff-map.md`, sedangkan
konfirmasi UI tetap Issue #4/G4. Tidak ada klaim fitur protokol lengkap, live Test DC,
GitHub Release, atau perangkat fisik.

- Aturan kerja: `AGENTS-CORE.md` dan indeks `AGENTS.md`.
- Progres/gerbang: `docs/core-progress.md`.
- Arsitektur: `docs/core-architecture.md`.
- Keputusan: `docs/adr/0001` sampai `0023`.
- Kontrak G0 0.3.0: `docs/contracts/`; handoff UI: `docs/contracts/ui-handoff-map.md`;
  checklist: `docs/g0-compliance-checklist.md`; riset BAB 29: `docs/g0-research-matrix.md`.
- Provenance skema/RSA: `schemas/PROVENANCE.md`.
- Audit dependensi: `docs/dependency-audit.md`.

Target: Rust 1.89.0, Android API 26+, `aarch64-linux-android`, LOAD alignment ELF
minimal `0x4000` dan GNU_RELRO end 16 KiB-aligned. Kompilasi lokal dilarang; verifikasi
berjalan di GitHub Actions.
Brand/applicationId scaffold: TELEEE / `io.github.akunaiku2ux.teleee`.

## Menjalankan verifikasi

Setelah lockfile tersedia, workflow `ci-core` dan `ci-android-ffi` dapat dipicu
secara manual melalui `workflow_dispatch`, atau melalui PR/push yang memenuhi filter
workflow. Push branch sesi hanya memicu push workflow bila targetnya `main`; verifikasi
branch sesi dapat memakai event PR atau `workflow_dispatch` pada SHA head lengkap.
Workflow Test DC hanya
`workflow_dispatch` dan memerlukan persetujuan eksplisit serta `STG_TEST_DC_ONLY=1`.
Jangan membuat tag pada commit `[skip ci]`; tag lama `core-contract-v0.1.0` tetap
**non-compliant dan tidak boleh dipakai atau dipindahkan**. Tag
`core-contract-v0.3.0` sudah diterbitkan pada `a725dc8` dan tidak dipindahkan oleh
koordinasi berikutnya. Tag kontrak berikutnya hanya dibuat setelah seluruh gerbang G0
lulus pada exact head sesuai ADR-0023. Konfirmasi UI untuk Issue #4 tetap gerbang G4
dan tidak boleh diarang oleh core.

## Lisensi dan risiko akun

Kode scaffold core dilisensikan di bawah **Apache-2.0**; kewajiban dependensi dan notice
tercatat di `NOTICE-CORE.md`. Lihat `docs/security.md` untuk model ancaman. Jangan
memasukkan API hash, token, private key, atau kredensial akun ke repositori. Test DC
memerlukan akun test yang telah didaftarkan; jangan memakai akun produksi untuk probe.
