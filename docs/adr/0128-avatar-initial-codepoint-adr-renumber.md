# ADR 0128 — G4.11: code-point avatar initial; ADR 0125→0127 renumber closure

Status: Accepted (G4.11 batch).

## Fix: avatar initial surrogate hazard

`ChatsScreen.DialogRow` rendered the avatar initial with
`dialog.name.take(1).uppercase()` — the same UTF-16 hazard fixed for
shared text in G4.10 (ADR 0125): an emoji-led dialog name produced a
lone high surrogate as the initial. It now uses
`Formatters.takeCodePoints(dialog.name, 1)`, pinned by a unit test
(emoji-led name yields the whole emoji; empty name yields empty).

Negative audit of the remaining Char-indexing sites: all other
`[0]`/`substring` uses operate on numeric arrays or ASCII host
strings already validated by the SSRF guard, and the one UI site
(`Locales.get(0)`) indexes `Locale` objects — no change needed.

## ADR registry: closing the 0125 collision

PR #62 (CORE) merged an ADR numbered 0125, already taken on main by
the UI lane's G4.10 ADR. The coordinating comment on PR #62 asked
CORE to renumber to 0127 as a follow-up; with no CORE PR open and no
follow-up landed, the UI lane performs the mechanical rename here:
`0125-rpc-response-correlation.md` → `0127-rpc-response-correlation.md`,
its title updated, and every reference in `core-progress.md`, both
`self-review-g1-*.md` files and ADR-0126 updated. Content unchanged;
the UI ADR keeps 0125. This ADR therefore takes the next free
number, 0128. Both lanes keep claiming numbers from the shared
listing at write time (third collision prevented prospectively).
