# NOTICE — AGENT-UI (Android app)

TELEEE Android UI is licensed under **Apache-2.0** (clean-room build; see
`NOTICE-CORE.md` for the Rust engine notice).

## Third-party components used by the Android app

| Component | License | Use |
| :--- | :--- | :--- |
| Jetpack Compose / Material 3 (incl. Expressive 1.5.0) | Apache-2.0 | UI toolkit |
| AndroidX Activity / Lifecycle / Navigation / DataStore / Core SplashScreen | Apache-2.0 | Platform primitives |
| Kotlin standard library + kotlinx-coroutines | Apache-2.0 | Language/runtime |
| UniFFI 0.32.2 generated Kotlin bindings | MIT / Apache-2.0 | Engine boundary (generated in CI) |
| JNA 5.17.0 (`net.java.dev.jna:jna@aar`) | LGPL-2.1-or-later / Apache-2.0 (dual) | UniFFI native interop |

Full license texts ship with each artifact in the SDK/Maven packages; the
About screen summarizes them for users.

## Reference audit (clean-room)

- **`Mahmud0808/TeleDrive` (Apache-2.0, audited at commit `e88ff9c`)** — its
  *interaction patterns* (Drive home sections, files browser, gallery,
  media-player gestures, channels management) were studied as UX reference.
  No source code, XML, drawables, strings, icons, or assets were copied.
  LICENSE was verified in the cloned tree (`Apache License 2.0` header).
- **`RookieEnough/Orion-Store` (GPL-3.0)** — only general craft principles
  (tonal layering, spacing rhythm, segmented grouped lists, honest storage UX)
  were considered from the master-prompt description. The repository was
  **not cloned** and no code, XML, drawables, or strings were copied.
  GPL-3.0 code must never enter this Apache-2.0 project (UI-HC-05).

## Trademarks

TELEEE is an original project name. Telegram is a trademark of its respective
owner; this unofficial client is not affiliated with or endorsed by Telegram.
