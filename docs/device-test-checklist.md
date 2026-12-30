# Device test checklist — fisik (BAB 28)

Everything here is **NOT VERIFIED ON PHYSICAL DEVICE** until a human runs it
on a real arm64-v8a phone and records model, Android version, build, and
result per row. CI-green never substitutes for these rows.

## Install & cold start

- [ ] Install the CI APK on a clean device; onboarding shows; rotate mid-entry.
- [ ] Kill the process during onboarding; reopen: api_id + environment restored, api_hash empty.
- [ ] Force-stop/reopen on each of the 5 tabs: scroll/filter/tab restored.

## Engine & Lab

- [ ] Protocol Lab self-check: storage/PQC/TLS verdicts match CI host results.
- [ ] Copy Lab report and paste elsewhere: no phone numbers, hashes, tokens, or file names of encrypted items.
- [ ] Master key row flips to “stored” after onboarding; reboot keeps it.

## Auth (when core-wave1-ready lands)

- [ ] Phone login: code arrives via official Telegram chat; resend countdown survives backgrounding.
- [ ] Wrong/expired code and FLOOD_WAIT show real server codes with friendly copy.
- [ ] 2FA password clears after every submit; rotation does not resubmit.
- [ ] QR login incl. expiry refresh without flicker and `loginTokenMigrateTo`.

## Platform

- [ ] FLAG_SECURE blocks screenshots on secret screens and Recents preview.
- [ ] Read-only mode: every write explains and stops (Drive FAB, transfers).
- [ ] Permissions screen reflects real states after toggling in system settings.
- [ ] Battery-optimization guidance visible for the device OEM (incl. HyperOS/ColorOS/Funtouch/One UI if available).
- [ ] Share text + `magnet:` links while app open and closed → dialog, nothing auto-fetched.
- [ ] TalkBack pass: onboarding→Lab→storage clear completes; font scale 200% keeps actions reachable.
- [ ] Dark/AMOLED/dynamic-color modes: status pills remain icon+text legible.

## Account switch & cache

- [ ] Add/switch account: no previous-account names/thumbs/notifications flash.
- [ ] Auto-clear frees cache bytes shown in Storage; `offline_pins` and catalog survive.
- [ ] Kill app mid-switch; relaunch recovers or explains (transition marker).

## Later waves (fill as they land)

- [ ] Video opens portrait-first (landscape + portrait sources), rotate w/o restart, PiP keeps stream.
- [ ] External player (VLC/MPV/MX) incl. Android 17 loopback fallback.
- [ ] PDF 300 pages: jump middle, pinch sharp, no OOM; corrupt PDF friendly error.
- [ ] Upload interrupted by network loss resumes per contract; pause from notification with app closed.
- [ ] DocumentsProvider browsable from Files + one third-party app; locked app hides roots.
- [ ] Ghost Chat two-device Safety Number verification; key-change alert blocks sending.
- [ ] Update installs over previous build without data loss; downgrade rejected clearly.
