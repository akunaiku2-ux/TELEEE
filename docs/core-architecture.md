# Arsitektur core TELEEE — G0

Status: **G0 contract `0.3.0` candidate — static-review checkpoint; exact-head CI and
tag evidence are recorded separately in Status Board #2.** AGENT-UI telah menjalankan
scaffold; pemetaan core terdapat di `contracts/ui-handoff-map.md`, sedangkan konfirmasi
UI tetap Issue #4/G4. Keputusan gerbang dan versi tag dicatat di ADR-0023. Dokumen ini
menjelaskan batas tanggung jawab, bukan menyatakan seluruh fitur Master Prompt selesai.

## DAG 19 crate

| Lapisan | Crate | Tanggung jawab G0 | Batas |
| :--- | :--- | :--- | :--- |
| Host | `stg-tl-gen` | parser, CRC, registry, closure, golden, diff | typed constructors/runtime G1 berikutnya |
| Pure | `stg-tl` | primitive/vector TL codec, guard, dan generated constructor metadata | tanpa I/O; typed field constructors G1 berikutnya |
| Pure | `stg-wire` | framing Sans-I/O | tanpa socket/tokio; encryption/PFS G1 |
| Pure | `stg-pqc` | diagnostic deterministik | bukan key management/CSPRNG |
| Pure | `stg-store-api` | trait dan batas storage | tanpa backend concrete |
| Infra | `stg-store` | SQLite + SurrealKV spike | secret encryption belum ada |
| Infra | `stg-net` | DC identity + explicit rustls | belum ada socket/login |
| Infra | `stg-updates` | cursor/gap policy | bukan difference engine lengkap |
| Domain | `stg-botpool` | bounded worker budget | bukan orkestrator Telegram |
| Domain | `stg-drive` | scoped resume set | bukan cloud drive |
| Domain | `stg-sync` | Lamport/trust transitions | bukan signed delta engine |
| Domain | `stg-stream` | range/read-ahead arithmetic | belum ada loopback server/FD |
| Domain | `stg-downloader` | segment/range; isolated spike | bukan HTTP/torrent produksi |
| Domain | `stg-chat` | identity/envelope bounds | bukan messaging/Ghost Chat |
| Lab | `stg-lab` | experiment state/diagnostic | live probe `NotImplemented { operation, target_wave = G1 }` |
| Host | `stg-probe` | CLI diagnostic | live Test DC belum dijalankan |
| Facade | `stg-core` | lifecycle/version/self-check | bukan seluruh engine |
| FFI | `stg-ffi` | UniFFI object/error boundary | binding CI exact-head evidence: Status Board #2; perangkat fisik belum diverifikasi |
| Host | `stg-uniffi-bindgen` | generator entry point | harus memakai UniFFI yang sama |

## Anggaran performa dan memori

Target desain: transfer buffer global default 64 MiB, cache chunk streaming 32 MiB
per file dengan batas total, tidak ada polling sibuk saat idle, dan startup tidak
menunggu jaringan. Angka ini adalah sasaran arsitektur, bukan hasil benchmark.
CI harus mengukur alokasi/anggaran pada mock; RAM 4 GB, battery saver, temperatur,
foreground service, dan perilaku proses mati memerlukan uji perangkat fisik.

Semua ukuran jaringan harus mempunyai batas atas, checked addition, dan
backpressure. Tidak ada channel async tak terbatas, pre-alokasi berdasarkan panjang
tak terverifikasi, atau lock lintas `.await`.

## State dan recovery

Engine: `New -> Ready -> Stopped`; `Ready -> Ready` pada initialize idempoten,
`Stopped -> Stopped` pada shutdown idempoten, transition lain ditolak. Setiap job
non-terminal harus mempunyai owner, batas retry, state persisten, dan recovery
setelah restart. Pembatalan tidak boleh dicatat sebagai kegagalan data.

Invarian lintas crate yang tersentuh scaffold: isolasi account/environment,
fail-closed input, batas alokasi, checked offset, dan tidak ada secret pada log/event.
Invarian Telegram/PQC/sync yang lebih kompleks menunggu implementasi dan test-nya.

## Build dan Android

Rust 1.89.0, edition 2024, target release hanya `aarch64-linux-android`, minimum
API 26. CI host Linux hanya lingkungan verifikasi. Flag linker
`-Wl,-z,max-page-size=16384` dan `-Wl,-z,common-page-size=16384` dipasang eksplisit;
`llvm-readelf` memeriksa setiap LOAD segment minimal `0x4000`, akhir GNU_RELRO yang
16 KiB-aligned, arsitektur `AArch64`, simbol ekspor UniFFI/core, checksum artifact, dan
ukuran `libstg_ffi.so` terhadap batas scaffold 64 MiB pada ADR-0022. Profil release
memakai LTO thin, satu codegen unit, opt-level z, strip debuginfo, dan panic unwind.

Tidak ada GUI desktop, Windows/macOS/iOS CI, Web/Electron/Tauri/WebView, atau WASM
UI. `app-android/**` tetap milik AGENT-UI dan tidak diubah oleh AGENT-CORE.

## Diagram lapisan dan DAG

```mermaid
flowchart LR
  GEN[stg-tl-gen host] --> TL[stg-tl no_std]
  TL --> WIRE[stg-wire Sans-I/O]
  API[stg-store-api no_std] --> STORE[stg-store SQLite + SurrealKV]
  PQC[stg-pqc no_std] --> LAB[stg-lab]
  NET[stg-net rustls] --> LAB
  STORE --> CORE[stg-core facade]
  PQC --> CORE
  NET --> CORE
  CORE --> FFI[stg-ffi UniFFI]
  GEN --> PROFILES[3 schema profiles]
```

## Model konkurensi dan cancellation

Inti `no_std` synchronous tidak mempunyai task atau lock async. `stg-store` dan
engine infrastruktur menggunakan Tokio current-thread untuk diagnostic dan adapters
async untuk operasi berikutnya. Setiap job mempunyai owner, cancellation token,
bounded queue, dan recovery state; tidak ada `std::sync::MutexGuard` yang dipegang
melintasi `.await`. Android memanggil diagnostic blocking dari worker thread.

## Alur yang akan diimplementasikan

1. **Upload/download:** identitas akun/DDC → intent persisten → part berbatas →
   hash/integrity → commit katalog → resume setelah restart. G0 hanya menyediakan
   scope/resume primitives.
2. **Stream:** `RangeReader` → read-ahead beranggaran → loopback HTTP/1.1 range
   server dengan token 32-hex dan TTL; belum ada socket pada G0.
3. **Sync:** snapshot/delta berbatas → verifikasi signature → Lamport/trust merge →
   apply-once dan compaction; implementasi menunggu G2.

Semua alur di atas adalah kontrak desain, bukan klaim bahwa jaringan atau transfer
sudah berjalan pada G0.

## Status fitur

Hanya primitive/scaffold yang tercantum memiliki test statis. Semua klaim
`CI PASSED`, Android link, binding, live Test DC, dan perangkat fisik harus diisi
from exact-head run evidence pada Status Board #2 dan `docs/core-progress.md`;
jangan disimpulkan dari source.
