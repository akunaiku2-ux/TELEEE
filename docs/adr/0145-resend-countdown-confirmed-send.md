# ADR 0145 — G1.4: resend countdown follows confirmed sends only

Status: Accepted (G1.4 batch). Auth-flow honesty fix toward G1 exit.

## Bug

The resend button's onClick called `sendLoginCode()` and then
unconditionally set `resendCountdown = 30`. When the send failed —
today: every attempt, since the engine answers
`NotImplemented(G1)`; tomorrow: wrong number, FLOOD_WAIT — the UI
still showed a 30-second "resend in…" countdown, implying a code was
on its way when none was. The initial entry to the code step had a
second, step-keyed reset doing the same unconditionally.

## Fix

Single source of truth in auth state: `AuthUi.loginCodeSends`
increments only in `AuthReducer.codeSent` (i.e. on engine-confirmed
sends, initial and resends alike; `failed()` does not advance it;
`reset()` returns it to zero). The screen's countdown effect is
keyed to that counter, and the resend button no longer sets the
countdown itself. Failed sends now leave the button enabled with
the localized error banner visible — the user can retry immediately
and is never misled about delivery.

Pinned by `codeSent_countsSuccessfulSendsOnly` in AuthReducerTest.
No contract, string, or navigation changes.
