# ADR 0147 — Bounded DH safe-prime and public-value validation

> Renumbered from 0145 to 0147: number 0145 was already taken on main by
> the UI lane's G1.4 ADR when PR #98 merged. Content unchanged; all
> references updated mechanically.


Status: G1 source checkpoint. Exact-head CI and merge state are recorded in the
implementing PR and Status Board #2. This ADR does not claim a local native
build, live Test DC, physical-device verification, release, overall G1
completion, or `core-wave1-ready`.

Date: 2026-12-29 UTC.

## Context

BAB 8.3 of `docs/prompts/PROMPT-AGENT-CORE.md` requires a 2048-bit DH prime
for which both `p` and `(p - 1) / 2` are prime, Telegram's generator/residue
rules, strict public-value ranges, and reuse of already validated `(g, p)`
pairs. The preceding ADR-0040 completed bounded RSA_PAD and pinned public-key
handling; it deliberately left DH validation as the next gate.

## Decision

Add `rust/stg-wire/src/dh.rs` and export `stg_wire::dh`.

1. `DhParams::new` accepts exactly 256 big-endian bytes for `p`, requires the
   2048-bit high bit and an odd modulus, and restricts `g` to `2..=7`.
   Construction does not imply primality. `validate`/`validate_with_limits`
   returns a private-field `ValidatedDhParams` token only after both primality
   checks and the generator checks succeed.
2. Primality first tries all 54 primes through 251. For full-size DH values it
   then performs **40 Miller–Rabin rounds by default** for each of `p` and
   `(p - 1) / 2`; callers may request 40 through 64 rounds. The base-sampling
   bound defaults to 256 attempts and is also caller-configurable within
   `1..=256`. These are local anti-DoS limits, not Telegram constants.
3. Bases are sampled only from the injected `record::RandomSource`. Random
   bytes are masked to the modulus bit length and rejected unless they are in
   the inclusive Miller–Rabin interval `[2, n - 2]`; rejection sampling avoids
   modulo bias. RNG failure and sampling exhaustion are typed errors. No OS
   RNG or implicit random generator is introduced.
4. Arithmetic uses 32 little-endian `u64` limbs (2048 bits), fixed-limb
   Montgomery REDC with an extra carry limb, and a 16-entry four-bit window for
   public-exponent exponentiation. Full-size exponents use 512 nibbles. The
   implementation does not expose DH exponentiation or a secret-exponent path.
5. Generator rules match gotd/Telegram exactly: `g=2` requires `p mod 8 = 7`;
   `g=3` requires `p mod 3 = 2`; `g=4` has no additional residue condition;
   `g=5` requires `p mod 5` in `{1,4}`; `g=6` requires `p mod 24` in
   `{19,23}`; and `g=7` requires `p mod 7` in `{3,5,6}`. The basic
   `1 < g < p - 1` check is also enforced.
6. `ValidatedDhParams::validate_public_value` and `validate_public_pair`
   require strict `2^1984 < value < p - 2^1984`, in addition to the basic
   `1 < value < p - 1` check. Empty, oversized, boundary, and out-of-range
   values fail closed. Pair validation is read-only and performs no DH math.
7. `DhValidationCache` retains at most eight entries keyed by the **complete
   `(g, p)` pair**, with the validated round count. A cache hit is allowed only
   when the stored round count covers the requested count. A full cache does
   not reject a new valid pair; it simply declines to retain another entry.
   The cache is in-memory only, has explicit `clear`, and zeroizes stored
   entries on drop.

## Verification artifacts

- `rust/stg-wire/tests/fixtures/dh-official.bin` is an independent 768-byte
  `p || g_a || g_b` fixture assembled from gotd's Telegram documentation
  vectors (`check_gp_test.go` and `dh_test.go`). The modulus and `g=3`
  generator-eligibility vector are from `TestCheckGP`; the `g_a || g_b` bytes
  are from `TestGAB`, whose example uses `g=2`, and are used only as
  public-range inputs, not as a claimed `g=3` DH key exchange. Its SHA-256 is
  `2fe8345ed85fb70cbee0bed0d4080b39889d833aef09c700e6093dd7f406bdd3`.
  Python independently confirmed the 2048-bit prime, its Sophie Germain
  cofactor, `g=3` residue eligibility, and both strict public ranges.
- `/tmp/teleee_dh_model.py` is an independent fixed-limb Montgomery model. It
  checked random moduli from 3 through 2048 bits, full-width exponentiation
  against Python `pow`, small safe primes, composites without small factors,
  and 40 Miller–Rabin rounds for both official `p` and `(p - 1) / 2`.
- Rust tests cover fixture hash/conversion, small multi-nibble and full-width
  arithmetic, every generator rule, strict range boundaries, safe primes above
  the trial division table, composites requiring Miller–Rabin, RNG failure,
  base exhaustion, invalid limits, cache hit/key/clear/capacity/round-upgrade
  behavior, redaction, and the official full safe-prime/public-value path. The
  full-width Fermat oracle uses `2^(p-1) mod p = 1`; `2^(p-2)` is the inverse
  of two for odd `p`, not one.

## Boundaries and remaining gates

This increment does not implement `server_DH_params_ok` decryption, temporary
key/IV derivation, nonce/hash verification, `set_client_DH_params`, `dh_gen_*`
handling, auth-key derivation, DH shared secrets, SRP, socket/DNS transport,
durable cache storage, or live Test DC. Secret-exponent timing risk is **not**
implemented or assessed here; that remains a separate security gate. CPU-heavy
validation must remain off async workers as required by the master prompt.
No local native Rust build/test/lint/cross-compilation is claimed; exact-head
`ci-core`, `ci-android-ffi`, and `ci-android-apk` results must be reviewed in
GitHub Actions. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate
explicit approval.
