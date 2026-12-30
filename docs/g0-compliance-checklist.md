# Checklist kepatuhan G0 — kontrak 0.3.0

Status: **G0 0.3.0 — source/contract review; exact-head CI evidence is tracked in
Status Board #2; user reports AGENT-UI started, but explicit mapping
confirmation and contract tag remain open.**
Tanggal: 2026-12-29 UTC.

Checklist ini mendefinisikan gerbang dan lokasi bukti. `REVIEWED` hanya berarti
pemeriksaan source/configuration non-kompilasi; `CI-EVIDENCE: Status Board #2`
berarti SHA, Run ID, dan conclusion dibaca dari Issue #2, bukan diklaim ulang di
file ini; `OPEN-UI` dan `OPEN-EXTERNAL` tidak dapat ditutup oleh CI hosted. Tidak
ada Run ID historis yang boleh dipindahkan ke head 0.3.0.

## A. Struktur, kontrak, dan identitas

| ID | Kriteria | Bukti/lokasi | Status saat penulisan |
| :--- | :--- | :--- | :--- |
| G0-A01 | Exact 19 crate, `stg-core`, `stg-ffi`, dan binding sebagai boundary | `rust/Cargo.toml`; `rust/stg-core`; `rust/stg-ffi`; CI Android | REVIEWED; CI-EVIDENCE: Status Board #2 |
| G0-A02 | Exact tiga workflow: core, Android FFI, manual Test DC | `.github/workflows/`; `ci-bootstrap.yml` dihapus | REVIEWED; CI-EVIDENCE: Status Board #2 |
| G0-A03 | Setiap job berbatas waktu | `timeout-minutes` pada semua job; YAML parse audit | REVIEWED; CI-EVIDENCE: Status Board #2 |
| G0-A04 | Brand, applicationId, Rust 1.89.0, layer 237 sebagai pin lokal | ADR-0001; `stg-core::CORE_VERSION` dan `version_info()` | REVIEWED; layer bukan klaim resmi terbaru |
| G0-A05 | Kontrak cocok dengan API aktual; katalog operasi BAB 32 | `docs/contracts/*`; audit statis 123/123 baris `NI-`, 19/19 crate terinventori | REVIEWED static; CI-EVIDENCE: Status Board #2 |
| G0-A06 | Primitive/scaffold/future dibedakan | Kolom status setiap tabel API | REVIEWED |
| G0-A07 | Setiap future stub eksplisit `NotImplemented`, operation, target wave | `stg-chat` G3; `stg-downloader`/`stg-stream` G2; `stg-lab`/`stg-probe` G1; core/FFI | REVIEWED; CI-EVIDENCE: Status Board #2 |
| G0-A08 | Rich error mempertahankan code/retry/action/seconds/operation/target_wave | `stg-core`, `stg-ffi` unit tests; generated Kotlin metadata | REVIEWED; CI-EVIDENCE: Status Board #2 |
| G0-A09 | Handoff kepada AGENT-UI sebelum breaking change | Issue #4 dan `contract-change`; pengguna melaporkan UI telah dijalankan, konfirmasi pemetaan belum tercatat | OPEN-UI |
| G0-A10 | Lockfile reproducible dan verifikasi lock | `.github/scripts/verify_lockfile.py`; `rust/Cargo.lock`; CI | CI-EVIDENCE: Status Board #2 |

## B. Verifikasi host dan supply chain

| ID | Kriteria | Bukti/lokasi | Status saat penulisan |
| :--- | :--- | :--- | :--- |
| G0-B01 | Format, clippy `-D warnings`, workspace test, dan feature profiles | Job `host`; steps `fmt_check`, `clippy_check`, `test_check`, `tl_profiles` | CI-EVIDENCE: Status Board #2 |
| G0-B02 | Resolusi workspace dan fitur melalui build/test aktual | Job `host`; `clippy_check`, `test_check`, `tl_profiles`; bukan klaim `cargo verify-project` | CI-EVIDENCE: Status Board #2 |
| G0-B03 | `cargo-deny` dan `cargo-audit` tanpa ignore advisory | Job `supply_chain`; steps `deny_check`, `audit_check` | CI-EVIDENCE: Status Board #2 |
| G0-B04 | Build no_std `thumbv7em-none-eabi` untuk crate murni | Job `no_std` | CI-EVIDENCE: Status Board #2 |
| G0-B05 | Lockfile diperiksa tanpa mengubah dependensi | Job `supply_chain`; steps `lockfile_check`, `version_check` | CI-EVIDENCE: Status Board #2 |
| G0-B06 | Fixture parser dan vector ML-KEM/ML-DSA/X25519 deterministik | Unit/integration tests pada job `host` | CI-EVIDENCE: Status Board #2 |

## C. Android dan FFI

| ID | Kriteria | Bukti/lokasi | Status saat penulisan |
| :--- | :--- | :--- | :--- |
| G0-C01 | Binding Kotlin non-kosong dari library release yang sama | Job `android`; steps `ffi_build`, `locate_so`, `generate_bindings` | CI-EVIDENCE: Status Board #2 |
| G0-C02 | Simbol binding dan property Kotlin `targetWave` serta metadata diperiksa | Step `generate_bindings`; property `operation`, `seconds`, `code`, `retry`, `action` | CI-EVIDENCE: Status Board #2 |
| G0-C03 | `libstg_ffi.so` release arm64-v8a/API 26, LOAD segment minimal `0x4000` | Steps `ffi_build`, `align_elf`; `llvm-readelf` | CI-EVIDENCE: Status Board #2 |
| G0-C04 | SQLite + FTS5 dan SurrealKV dikompilasi untuk Android | Step `storage_build` | CI-EVIDENCE: Status Board #2 |
| G0-C05 | PQC dan TLS dikompilasi untuk Android | Steps `pqc_build`, `net_build` | CI-EVIDENCE: Status Board #2 |
| G0-C06 | Downloader isolated spike dikompilasi/link | Step `downloader_build`; tanpa session/transfer | CI-EVIDENCE: Status Board #2 |
| G0-C07 | Artifact library/Kotlin diberi checksum | Step `generate_bindings`; `bindings/SHA256SUMS` | CI-EVIDENCE: Status Board #2 |
| G0-C08 | ELF AArch64, simbol ekspor, alignment, dan batas 64 MiB | Step `align_elf`; ADR-0022 | CI-EVIDENCE: Status Board #2 |
| G0-C09 | JNA/Kotlin rilis dan uji pada perangkat fisik | Gerbang eksternal; perangkat tidak tersedia | OPEN-EXTERNAL |

## D. Riset, spike, dan keterbatasan nyata

| ID | Kriteria | Bukti/lokasi | Status saat penulisan |
| :--- | :--- | :--- | :--- |
| G0-D01 | Riset library resmi, pin, lisensi, advisory, dan alasan penolakan | ADR terkait; `docs/dependency-audit.md` | REVIEWED; CI-EVIDENCE: Status Board #2 |
| G0-D02 | SurrealKV patch tidak memakai exception BSL | `rust/vendor/surrealkv/PATCH.md`; deny/audit | CI-EVIDENCE: Status Board #2 |
| G0-D03 | rqbit hanya isolated spike; tidak ada transfer/DHT/listener/tracker/UPnP | ADR-0006; `stg-downloader` | REVIEWED; runtime transfer belum ada |
| G0-D04 | Pause/resume torrent dan bug concurrent add belum diklaim aman | ADR-0006 | OPEN-FUTURE G2 |
| G0-D05 | Live `resPQ`, handshake, login, upload/download belum diklaim | `stg-lab`, `stg-probe`, `schemas/provenance.json` | OPEN-FUTURE G1; tidak dijalankan |
| G0-D06 | Audit kripto/constant-time/Argon2id pada target belum diklaim | ADR-0003 | OPEN-FUTURE sebelum produksi |
| G0-D07 | Benchmark RAM/thermal/battery/process death belum diklaim | ADR-0018 | OPEN-EXTERNAL perangkat fisik |

## E. Review, dokumen, CI, tag, dan release

| ID | Kriteria | Bukti/lokasi | Status saat penulisan |
| :--- | :--- | :--- | :--- |
| G0-E01 | Self-review terdokumentasi dan tidak mengklaim gerbang luar telah lulus | `docs/self-review-g0.md` | REVIEWED |
| G0-E02 | README/CHANGELOG/progress tidak memuat status usang atau klaim palsu | Dokumen status; referensi historis diberi label | REVIEWED |
| G0-E03 | Commit tanpa hook/co-author AI, tanpa `[skip ci]` untuk pembuktian final | Commit final/PR #5; CI exact head | See PR #5 and Status Board #2 |
| G0-E04 | Core, supply-chain, no_std, Android exact-head sukses | API GitHub Actions berdasarkan SHA | CI-EVIDENCE: Status Board #2 |
| G0-E05 | Tag baru hanya setelah CI, binding Kotlin, dan konfirmasi AGENT-UI lulus | Tag kontrak baru; tag lama tidak dipindahkan | OPEN-UI: konfirmasi pemetaan belum tercatat; tag belum diterbitkan |
| G0-E06 | GitHub Release | Belum dibuat; bukan klaim G0 tanpa tindakan eksplisit | OPEN-EXTERNAL |
| G0-E07 | Live Test DC dan perangkat fisik | Belum dijalankan; `NotImplemented { operation, target_wave = G1 }` | OPEN-EXTERNAL; bukan klaim G0 selesai |

## Aturan penutupan

Kontrak G0 hanya dapat dinyatakan selesai saat E03–E05 lulus pada commit/tag yang
sama dan tidak ada celah kontrak terbuka. E05 juga mensyaratkan artifact Kotlin
yang memuat metadata baru dan konfirmasi pemetaan error dari AGENT-UI; Issue #4
tetap terbuka sampai tautan PR, bukti CI exact-head, dan konfirmasi tersebut ada.
E06–E07 tetap tercatat sebagai gerbang external; keberhasilan CI hosted tidak boleh
diubah menjadi klaim Release, live Test DC, atau perangkat fisik. Status final
harus menyertakan SHA, run IDs, hasil setiap job, tag, dan keterbatasan yang masih
terbuka.
