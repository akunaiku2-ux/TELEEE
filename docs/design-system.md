# Design system — Quiet Sovereign Craft × Material 3 Expressive

Implemented tokens live in `ui/theme/Theme.kt`. This document is the contract
for future screens; deviations need a new ADR (0100–0199).

## Color modes (BAB 6.2)

1. **Light (Default Sovereign):** ivory background `#F7F5F0`, warm surfaces,
   single Deep Petrol Teal primary `#0F766E`, hairline tonal separation.
2. **Dark (Graphite Night):** `#111417` background, tonal surfaces, light teal
   primary `#7FD8C8`.
3. **AMOLED:** pure-black background/surface chain over the dark scheme.
4. **Dynamic color** (Android 12+, toggleable): wallpaper schemes replace
   Material roles only; semantic colors below stay locked.

Semantic roles (always icon + text, never color alone):

| Role | Light | Dark/AMOLED | Meaning |
| :--- | :--- | :--- | :--- |
| pqc | `#0E7A5F` on `#D9F2E6` | `#7FD8B0` on `#0E4A38` | PQC Protected / Ghost |
| caution | `#8A5A00` on `#FFE3B3` | `#FFD38A` on `#5A3D00` | Test DC / Read-only / Cooldown |
| danger | `#B3261E` on `#F9DEDC` | `#F2B8B5` on `#8C1D18` | Error / Revoked / Offline |
| active | `#2F4FD0` on `#DCE2FF` | `#A8BCFF` on `#24306E` | Active stream/chat |

Contrast: every pair above targets WCAG AA ≥ 4.5:1 for text. **Status: token
values chosen from Material tonal baselines; automated contrast measurement
is a G4 gate and any failing pair must be adjusted then — not yet measured
(NOT VERIFIED).**

## Typography & numbers

- Material 3 type scale via `Typography()` defaults; emphasized variants are
  reserved for hero moments (M3E) — do not use everywhere.
- `tnum` (tabular figures) is mandatory for clocks, sizes, speeds, ETA,
  percentages, quotas and countdowns: `TeleeeNumberStyle` /
  `labelMedium` carry `fontFeatureSettings = "tnum"`.
- Monospace only for: Safety Number, BLAKE3 hashes, Lab identifiers, tokens.
- Long file names truncate in the middle so the extension stays visible
  (`Formatters.middleTruncate`).

## Spacing, shape, elevation

- 4dp grid; screen inset 16–20dp; section gap 12dp; row padding 16dp×12dp.
- Cards use Material shape scale; segmented groups (Settings) use large outer
  corners and small inner corners. Elevation is tonal (surface roles), never
  heavy shadows. No blur-over-list, no neon gradients (UI-HC-15).

## Motion & haptics

- `MaterialExpressiveTheme` supplies expressive spring motion by default.
- Reduce Motion (system animator scale = 0) must replace spatial motion with
  short fades — wiring lands with the G4 accessibility pass; G0 keeps
  animations minimal (loading indicator only imperatively).
- Haptics are reserved for primary confirmations (send, copy, lock) and must
  be toggleable; G0 ships no haptic calls yet.

## Components (G0 implementations in `ui/components/Common.kt`)

`StatusPill` (icon+text+TalkBack label), `SectionTitle`, `EmptyState`,
`LoadingState`, `ErrorState` (+ `errorMessage` localization), `SettingRow`,
`SecretField` (masked, no-learn keyboard, explicit show/hide, caller clears),
`ConfirmDialog` (names object + consequence). Planned G2/G3 additions follow
BAB 19.2: `FileRow/FileCard`, `TransferCard`, `ChatBubble`, `DialogRow`,
`MetricBadge`, `SafetyBanner`, `ReadOnlyBanner`, `DetailSheet`,
`FolderPickerDialog`, `RedactedLogRow`, `FingerprintBlock`, `QrPanel`,
`ProgressRail`.

Anti-slop rules (BAB 6.7): one accent; no decorative statistics; empty states
are small-icon + one sentence + one action; icons come from Material Symbols
core (plus the hand-authored original `GalleryIcon`); no marketing copy in-app.

## Glossary (ID ↔ EN, one term per concept)

| ID | EN | Meaning |
| :--- | :--- | :--- |
| Baca-saja | Read-only | safe_read_only mode |
| Berhasil/Gagal | PASS/FAIL | Lab verdicts stay English-coded with local explanation |
| Cache | Cache | disposable local copies, never the catalog |
| Catalog/katalog | Catalog | engine-owned file index |
| Ghost Chat | Ghost Chat | PQC-encrypted conversation space |
| Kunci master | Master key | Keystore-wrapped 32-byte root key |
| Laboratorium Protokol | Protocol Lab | diagnostics screen |
| Mode offline | Offline | local data + banner, no endless spinner |
| Terverifikasi | Verified | fingerprint confirmed by the user |

## Icons & splash

Adaptive launcher icon: original shield+check vector on Deep Petrol Teal,
with monochrome layer. Splash uses `core-splashscreen` with the same mark;
it never waits for the network.
