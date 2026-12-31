# ADR 0110 — Harden the literal-host SSRF guard (`isLocalOrPrivateHost`)

Status: Accepted (G2.0 batch). Pure UI; no contract change.

## Context

`UniFFIGateway.checkDownloadUrl` pre-checks user-supplied URLs with
`Validators.isLocalOrPrivateHost` (BAB 11.3) before the (still NI-G2)
engine fetch. The previous implementation matched only dotted decimal
prefixes and missed well-known bypasses: cloud metadata
(`169.254.169.254`), CGNAT (`100.64/10`), `0/8`, trailing-dot FQDNs
(`localhost.`), `*.localhost` / `*.local`, IPv6 ULA/link-local and
IPv4-embedded IPv6 forms, and `inet_aton` encodings (single decimal
`2130706433`, hex `0x7f000001`, octal `0177.0.0.1`, shortened `127.1`)
that many resolvers happily connect to.

## Decision

Decode first, then classify: parse `inet_aton` forms (1–4 parts,
decimal/octal/hex) into octets and apply loopback/RFC1918/link-local/
CGNAT/`0/8` checks; normalize trailing dots and case; treat
`*.localhost` and `*.local` as local; parse IPv6 literals (including
embedded dotted-quad tails) for `::1`/`::`, ULA `fc00::/7`, link-local
`fe80::/10`, and classify IPv4-mapped/NAT64 forms by their embedded
address. Encoded public addresses (e.g. `134744072` = 8.8.8.8) remain
allowed by this guard. Host extraction normally uses `java.net.URI`,
with a deterministic manual authority-extraction fallback for literal
forms some parsers refuse to expose a host for (registry-based
authorities) — classification must not depend on JVM-vs-Android URI
quirks. (Added after the first G2.0 CI batch failed `gradle_test`
while lint/assembly passed; sandbox network allowlist blocks log/
artifact download, so the fix removes the whole suspect class.)

## Limits (honest)

Literal-only, best-effort: no DNS resolution here, so a public name
resolving to a private address (or redirecting to one) is NOT caught
by this pre-check — authoritative resolution-time validation remains
the engine downloader's job when G2 lands (noted in the Issue #9 G2
surface spec). Behavior on physical-device `java.net.URI` parsing of
exotic hosts is not device-verified; JVM unit tests pin the logic.
