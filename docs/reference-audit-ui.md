# Reference audit — UI (G0)

Clean-room audit per BAB 5.3. References were studied in `/tmp/refs/` only
and are **never committed**. Studying structure/UX is permitted; copying
code/XML/drawables/strings/assets is not (UI-HC-05).

## Mahmud0808/TeleDrive — commit `e88ff9c` (shallow clone, Apache-2.0)

License verified from the clone's `LICENSE` header (Apache License 2.0) and
README badge. TeleDrive is a Kotlin Multiplatform project (`ui/` common +
`android/` + `desktop/`); TELEEE is Android-native only, so only interaction
patterns and information architecture were considered transferable.

Observed structure (names found in-tree, summarized, not copied):

- `presentation/home` — Home with counts/sections/skeleton states;
  `presentation/files` — Files browser; `presentation/gallery` — Gallery
  with date tabs and skeleton loading; `presentation/channels` — channel
  management; `presentation/note` — note editor; `presentation/onboarding`;
  `presentation/applock` — app-lock screen.
- `android/.../preview` — media player family (`MediaPlayer`, controls,
  gestures, resize modes, rotation, session, tracks) plus PDF preview
  package. This confirms the BAB 12 gesture/control surface TELEEE must
  cover in G2 (portrait-first start, double-tap seek, vertical brightness/
  volume, long-press speed, lock, loop, tracks/subtitles, PiP/session).
- Multi-locale Compose resources (`values-id` present among many locales),
  reinforcing full ID/EN parity as table stakes.

Adaptation decisions for TELEEE (clean-room, own implementation):

1. Drive Home pattern: continue-watching strip + real summary + quick
   actions; empty sections hidden rather than rendered as empty boxes.
2. Files/Gallery patterns: breadcrumb + search/filter/sort + grid/list +
   multi-select contextual bar; gallery grouped by date with instant
   cached thumbnails (never whole-file downloads for thumbs).
3. Player pattern: gesture set from BAB 12.1 adopted as a *checklist*;
   Media3 implementation is original G2 work (ADR-0101).
4. Channels/bot management density informs BAB 10.9 screens (meter X/50,
   health badges, auto-demote confirmation wording).
5. Nothing visual was lifted: no layouts, drawables, colors, strings, logos,
   or screenshot assets from TeleDrive appear in TELEEE.

## RookieEnough/Orion-Store — principles only (GPL-3.0, NOT cloned)

Per the master prompt, only aesthetic/craft *principles* were considered:
tonal surface layering without heavy shadows, disciplined spacing rhythm,
segmented grouped lists, spring motion, and honest storage-cleaner UX.
The repository was deliberately not cloned; no GPL-3.0 code, XML, strings,
or assets were read or copied. Any future visual comparison must stay at
the principle level.

## Modern messaging clients (patterns only)

Composer/draft persistence, jump-to-message, scroll restoration, and send
state handling (queued/sent/failed/read) follow BAB 9; no third-party
assets or identities were reused.

## Contracts cross-check

Every G0 screen was mapped against `docs/contracts/*` (see
`docs/ui-inventory.md`). Anything the G0 contract cannot serve is rendered
as an explicit wave-gated state, never as invented local data in release.
