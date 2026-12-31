# ADR 0123 — G4.8 data-layer audit + KeystoreManager hardening

> Renumbered from 0119 in G4.9 (ADR 0124): the number collided with
> CORE's ADR 0119 (PR #52), merged earlier. Content unchanged.

Status: Accepted (G4.8 batch). One negative audit, two hardenings.

## Audit (negative result — no change)

`PrefsRepository` persists only non-secret preferences (theme,
environment, read-only/flag-secure toggles, cache quota, onboarding
flag, account label) plus `apiId` — correctly, since `api_id` is
the public half of the Telegram app credential pair. `apiHash`
exists only in `OnboardingUi` memory and is wiped by the ViewModel
on onboarding completion; no secret key (hash, code, password,
token, master key) ever enters DataStore (UI-HC-10). Enum reads are
defensive (`runCatching` → defaults) and datastore IO failures fall
back to empty preferences.

## Hardening (applied)

1. **Atomic wrapped-key publish.** `ensureWrappedMasterKey` wrote
   `master_key_wrapped.bin` in place; a process death mid-write
   would leave a truncated blob that fails unwrap forever after.
   The blob now goes to a `.tmp` sibling and is published with
   `renameTo` (atomic on the same filesystem), failing closed
   (`false`) if the rename fails, with tmp cleanup.
2. **Zeroize verified unwrap.** The unwrap-verify path kept the
   unwrapped master-key bytes alive in a discarded array; they are
   now zeroed immediately after the null check (the wrap path
   already zeroed its generated key).

## Unchanged (verified sound)

AES-256-GCM wrapping (12-byte IV, 128-bit tag), non-exportable
AndroidKeyStore key, StrongBox→TEE fallback, fail-closed `false`
with recovery guidance surfaced via EngineStore state, and the
backup exclusions (ADR-verified manifest rules).
