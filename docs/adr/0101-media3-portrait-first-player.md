# ADR-0101: Media3 player, portrait-first opening, external fallback

- Status: **ACCEPTED as design decision; implementation in G2** (2026-12-30).
- Owner: AGENT-UI. Review trigger: first Media3 integration (G2).

## Context

Clicking a file must open the in-app viewer by default (UI-HC-13). Phone
video must open portrait-first even for landscape content, vertical video
must fill the screen without black bars, rotation must not restart the
stream, and external players (VLC/MPV/MX) remain an explicit choice.

## Decision

- Use **Media3 (stable 1.11.x line; never 1.12 RC for releases)** with
  `media3-ui-compose` surfaces and a `MediaSession` for audio/background.
- The `Player` instance lives **outside composition** (owned by a controller
  in the ViewModel layer); recomposition/rotation only rebinds the surface.
  `configChanges` in the manifest also prevents activity recreation.
- Opening: portrait layout first on phones; smart Fill/Fit for vertical
  video honoring rotation metadata without cropping subtitles; explicit
  fullscreen-landscape button for horizontal content. On `sw >= 600dp`
  layouts follow window size (system ignores orientation locks there).
- Gestures (double-tap ±10s, vertical brightness/volume, horizontal seek
  preview, long-press 2×) always have button equivalents; overlay auto-hide
  ~3.5s disabled while TalkBack is active; audio-focus/becoming-noisy and
  PiP are first-class states. `view_position_ms` persists every 5s + on exit.
- Data source: prefer the in-process engine stream `DataSource`. External
  playback uses a short-TTL loopback token URL + a legal foreground service;
  Android 17 inter-app loopback limits (`USE_LOOPBACK_INTERFACE`) require a
  tested `content://` seekable-FD fallback — G2 must verify on device/emulator
  images before claiming support.
- ASS/SSA subtitle styling limits in Media3 are stated honestly in UI copy.

## Consequences

- Player code stays out of the G0 APK (size + compile risk deferred to the
  wave that owns viewers), while the UX contract is fixed now so Drive/Gallery
  rows can deep-link correctly later.
- G2 must add `media3-exoplayer`, `media3-ui-compose`, `media3-session` and
  re-run the 16 KiB ELF gate over every bundled `.so`.
