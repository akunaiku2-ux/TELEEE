# ADR 0144 — G1.3: QR token auto-refresh on expiry, flicker-free

Status: Accepted (G1.3 batch). Feature code toward the G1 exit
(device-test-checklist: "QR login incl. expiry refresh without
flicker and loginTokenMigrateTo" — UI side implemented here;
migrate-to handling lands with the engine).

## What

Previously the QR countdown loop simply stopped at zero and the
challenge cleared to the placeholder; the user had to tap Refresh.
Now, at zero, the Auth screen renews the token once in place:

- a successful renewal swaps the challenge atomically (`qrStarted`
  resets the countdown) — the QR stays on screen throughout;
- a failed renewal stops the auto-loop (error shown, manual refresh
  button remains) — never a one-second retry hammer against a
  failing engine;
- one auto-refresh per expiry window, re-armed whenever the
  countdown is positive again (also covers engines that return an
  equal-valued challenge, where StateFlow would not re-emit).

## Reducer hold

`AuthReducer.qrTick` at zero now keeps the challenge while
`busy` (renewal in flight) instead of clearing it, so a slow engine
response cannot flicker the placeholder mid-renewal. Idle behavior
is unchanged and pinned by the pre-existing test; new test
`qrTick_holdsChallengeAtZeroWhileBusy` pins the hold.

Manual refresh (tab entry + button) is unchanged. No contract or
string changes were needed.
