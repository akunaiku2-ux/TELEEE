# ADR-0105: AGP 9 toolchain, CI-generated Gradle wrapper, background-work plan

- Status: **ACCEPTED for G0** (2026-12-30). Review trigger: first green batch.
- Owner: AGENT-UI.
- Covers BAB 32 rows: navigation library choice is in ADR-0100; this ADR owns
  toolchain, wrapper, DI (with ADR-0100), background work, target SDK, and QR.

## Context

Material 3 Expressive 1.5.0 forces AGP ≥ 9.1.0 and compileSdk 37.1
(see `docs/api-notes-ui.md`). AGP 9 removes the `org.jetbrains.kotlin.android`
plugin application (built-in Kotlin 2.2.10) — applying it fails the build.
The repo also forbids local compilation, so no Gradle wrapper binary can be
produced on a developer machine inside this workflow.

## Decision

- AGP **9.4.1** + Gradle **9.4.1** + built-in Kotlin **2.2.10**; only
  `org.jetbrains.kotlin.plugin.compose` is applied by the app module.
  `kotlin { compilerOptions { jvmTarget.set(JVM_17) } }` pins the target.
- `compileSdk` uses the minor-level DSL `release(37) { minorApiLevel = 1 }`
  (available since AGP 8.13); CI installs `platforms;android-37.1`.
  `targetSdk 37`, `minSdk 26`.
- **Wrapper generated in CI:** `gradle/actions/setup-gradle` provides Gradle
  9.4.1; the job runs `gradle wrapper --gradle-version 9.4.1` and prints
  `gradle-wrapper.properties` (with its distribution checksum) to the step
  summary. No `gradle-wrapper.jar` is committed. If the project later allows
  a committed wrapper, generate it in CI once and commit the artifact via PR.
- **Background work (design; implementation G2):** API 34+ uses UIDT
  scheduled while the app is visible (`RUN_USER_INITIATED_JOBS`); below that,
  a `dataSync` foreground service with partial WakeLock/Wi-Fi lock held only
  during activity and a strict `onTimeout` handler (persist + stop; resume
  only after the user reopens the app — no service-type abuse). WorkManager
  handles periodic/short work. Revisit when the transfer engine lands.
- **QR:** rendering/scanning library (ZXing core, Apache-2.0, no GMS) is
  adopted in G1 with a fresh 16 KiB `.so` audit; until then the QR tab shows
  the token text/countdown honestly instead of a fake bitmap.

## Consequences

- Reproducibility relies on the pinned Gradle/AGP/Kotlin versions plus the
  printed wrapper checksum; `libs.versions.toml` has no dynamic versions.
- The first CI batch is the compatibility proof for this ADR; failures are
  fixed as one collected batch (BAB 18.1), never by downgrading gates.

## Addendum (2026-12-30, CI run 52744651403)

The original pin (Gradle 9.4.1) was wrong: AGP 9.4.1's version-check
plugin rejects it (`Minimum supported Gradle version is 9.6.0`).
Gradle is pinned to **9.6.0** via setup-gradle and invoked directly
(no wrapper generation step — wrapper generation in CI proved fragile
and is unnecessary because setup-gradle provides the exact pinned
distribution). JDK is 21 for the runner (bytecode target remains 17);
the Kotlin catalog tracks Gradle's embedded Kotlin (2.3.0).

Bindings placement (integrated checkpoint): CI generates the `uniffi/`
package directly into the default `src/main/java` source root before static
gates and Gradle compilation. This avoids relying on an extra `java.srcDirs`
addition. Generation verifies `StgEngine`, `StgException`, `FfiErrorInfo`,
`targetWave`, and error metadata; generation/copy failures are fail-closed.
The UI-owned `app-android/uniffi.toml` is passed by both APK and FFI
generation as UniFFI 0.32.2's global config and selects
`disable_java_cleaner = true`: the generated binding uses the JNA cleaner
fallback instead of `java.lang.ref.Cleaner` (API 33), while `minSdk` remains
26. Both generation steps reject any remaining `java.lang.ref.Cleaner`
reference and require `UniffiJnaCleaner`; no `rust/**` file is changed and no
lint suppression/baseline is used. APK and FFI artifact uploads use
`if-no-files-found: error`, so an empty upload cannot masquerade as success.
The earlier run 52751129990 did not prove that AGP ignores `java.srcDirs`, so
that historical claim is not retained as a root-cause conclusion.
