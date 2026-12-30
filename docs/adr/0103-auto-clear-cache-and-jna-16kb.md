# ADR-0103: Auto-clear cache on account switch; JNA/UniFFI 16 KiB verification

- Status: **ACCEPTED; cache half implemented in G0, full sequence completes in G2** (2026-12-30).
- Owner: AGENT-UI.

## Context

Switching accounts must never flash the previous account's data (UI-HC-14,
BAB 13.3), while catalogs, sessions and Offline Pins survive. Separately,
every `.so` in the APK — including JNA's `libjnidispatch.so` — must pass
16 KiB LOAD alignment or the APK is not shippable.

## Decision

- **Account switch sequence** (implemented progressively): block input →
  stop playback/streams (G2) → pause transfers (G2) → cancel old workers →
  `shutdown()` engine (timeout-bound) → clear memory caches + old-account
  notifications → delete `cache/`+`spool/` **except** pin-protected dirs and
  sole-copy spool of unfinished jobs → keep `catalog.db`, session/bot/key
  vaults, Offline Pins → open new engine. Toggle default ON;
  "also delete Offline Pins" default OFF. A persisted transition marker makes
  an interrupted switch resumable at startup.
  G0 implements the engine-restart + cache-clear core
  (`CacheScanner.clearCache` protects `offline_pins*`; `CachePlanner` is
  pure and unit-tested). Catalog/spool semantics complete with the G2
  drive engine, which is the single eviction owner per directory (BAB 13.2).
- **JNA pin:** `net.java.dev.jna:jna:5.17.0@aar` (16 KiB fix present since
  5.16/5.17; verified across multiple independent projects). The version is
  already the prompt's floor; bumping past it requires re-running the gate.
- **Verification is mechanical, every CI batch:** `llvm-readelf -lW` on every
  `.so` extracted from the final APK asserts all LOAD alignments ≥ `0x4000`,
  `zipalign -c -P 16`, `unzip -l` shows only `lib/arm64-v8a/`, and
  `libstg_ffi.so` is built with `-Wl,-z,max-page-size=16384` by the same job
  that generates its Kotlin bindings (checksum coherence by construction).

## Consequences

- A misaligned third-party `.so` fails CI with the file named — fix by
  upgrading that library, never by weakening the gate (UI-HC-28).
- Cache clearing stays conservative: anything plausibly pin/sole-copy is
  kept until the G2 eviction owner exists.
