# API notes — AGENT-UI version verification (G0, 2026-12-30)

Sources accessed 2026-12-30 via search of primary/official pages and merged
CI-proven projects. **Confidence: confirmed** = official release notes;
**implied** = corroborated by multiple merged projects; re-verify at G1.

## Toolchain matrix (this build)

| Component | Pinned | Why | Confidence |
| :--- | :--- | :--- | :--- |
| AGP | 9.4.1 | material3 1.5.0 AARs require AGP ≥ 9.1.0 | implied (AAR metadata quoted in projects) |
| Gradle | 9.6.0 | **CI-proven**: AGP 9.4.1 version-check fails on Gradle 9.4.1 with `Minimum supported Gradle version is 9.6.0` (run 52744651403). Pinned via setup-gradle; no wrapper binary in repo. | verified-in-CI |
| Kotlin | 2.2.10 (AGP built-in) | AGP 9 supplies built-in KGP 2.2.10; applying `org.jetbrains.kotlin.android` fails on AGP 9; Compose compiler plugin 2.2.10 aligns KGP | confirmed (migration guides/projects) |
| JDK | 17 (Temurin) | AGP 9.4 requirement | confirmed |
| compileSdk / targetSdk | 37.1 / 37, minorApiLevel DSL | Compose 1.13 UI/foundation AARs require 37.1; DSL available since AGP 8.13; sdkmanager package `platforms;android-37.1` | confirmed (AndroidX notes + projects) |
| Compose BOM | 2026.11.01 | first BOM mapping material3 1.5.0 (stable 2026-11-18) | confirmed |
| material3 | 1.5.0 (BOM) | `MaterialExpressiveTheme`, `MotionScheme.expressive()` stable; `LoadingIndicator`/`MaterialShapes` still experimental → **avoided in G0** | confirmed |
| activity-compose | 1.11.0 | proven in Nov-2026 project branches; needs compileSdk ≥ 36 | implied |
| lifecycle | 2.9.0 | runtime-compose + viewmodel-compose lines used by G0 screens | implied |
| navigation-compose | 2.9.0 | classic string-route NavHost API; Navigation 3 deferred to its own ADR decision at G1 if adopted | implied |
| datastore-preferences | 1.1.1 | non-secret prefs only | confirmed (long-stable) |
| coroutines | 1.10.2 | engine/store flows | implied |
| core-splashscreen | 1.0.1 | splash theme only | confirmed |
| JNA | 5.17.0 `@aar` | 16 KiB fix for `libjnidispatch.so` landed in 5.16/5.17; multiple projects verified `0x4000` LOAD alignment; CI readelf gate re-verifies | confirmed |
| NDK | r27.0.12077973 | same pin already proven by core `ci-android-ffi`; r28+ also 16 KiB-default if core CI bumps | confirmed |

## Material 3 Expressive API safety in G0

Used stable surface only: `MaterialExpressiveTheme`, `lightColorScheme`/
`darkColorScheme`(+`copy`), dynamic schemes, `NavigationBar(Item)`,
`FilterChip`, `Switch`, `RadioButton`, `ModalBottomSheet`,
`SegmentedButton`/`SingleChoiceSegmentedButtonRow`, `Scaffold`, `TopAppBar`,
`Lazy*` layouts, `LinearProgressIndicator(progress = {})`.
Avoided (still experimental in 1.5.0): `LoadingIndicator`,
`ContainedLoadingIndicator`, `MaterialShapes`. Wavy progress indicators are
stable in 1.5.0 but their exact lambda signatures were not pinned from
primary docs in this pass — deferred to G2 with the transfer cards rather
than guessed (BAB 5.2).

## Deferred to their waves (not declared in G0)

- **Media3** (1.11.x stable per prompt; 1.12 RC rejected for releases),
  `media3-ui-compose`, `MediaSession`, PiP — G2 viewers (ADR-0101).
- **Coil 3** fetchers for thumbnails — G2 (ADR-0102).
- **ZXing/CameraX** QR scan/render (no-GMS, 16 KiB `.so` check) — G1.
- **Biometric** app-lock gate (separate from master-key wrapping) — G1+.
- Baseline Profiles — only if CI cost stays sane (BAB 23).

## Platform behaviors noted for G1/G2 design

- Large-screen (`sw >= 600dp`) orientation/aspect/resizability restrictions
  are ignored by the system — player must be layout-adaptive, not lock-based.
- Android 17 loopback inter-app limits (`USE_LOOPBACK_INTERFACE`) affect
  external-player stream URLs; G2 must ship the `content://` FD fallback.
- Android 15 FGS `dataSync`/`mediaProcessing` 6h/24h caps with `onTimeout`;
  UIDT only schedulable while visible (API 34+) — background design in ADR-0105.
- Android developer verification (ID/BR/SG/TH first wave) — see
  `docs/distribution.md`; sideloaded APKs are not the gated path at this stage.
