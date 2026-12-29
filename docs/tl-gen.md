# TL schema parser and registry generator

Status: **G1 implementation draft**. This document describes the host-side increment in
`rust/stg-tl-gen`; it is not a claim of typed TL serialization, a completed MTProto
protocol, live Test DC access, Android device verification, or a release tag.

## Scope and input coverage

The crate parses every active definition line in the pinned inputs, rather than
silently skipping malformed lines. Comments, blank lines, and the `---types---` /
`---functions---` section directives are handled explicitly. The parser retains TL
type expressions as text so bare/boxed, generic, repeated, and namespaced types are
not discarded before the typed serializer exists.

| Input | Active definitions | Layer marker |
| :--- | ---: | ---: |
| `schemas/api.tl` | 2,718 | 237 |
| `schemas/mtproto.tl` | 69 | none in the file |

The tests also cover the vector constructor, `4*[ int ]`/`8*[ int ]` repeated types,
generic `!X` references, conditional flags, all required profile symbols, deterministic
registry output, and layer/definition diffs. The schema bytes and provenance remain
those recorded in `schemas/PROVENANCE.md`; layer 237 is a pinned input, not a claim
about the newest official Telegram layer.

## Constructor CRC32 policy

`canonicalize_definition` implements the Telegram textual canonicalization rules:
remove the explicit constructor ID and TL punctuation, normalize `bytes` to `string`,
omit optional `?true` fields, normalize square-bracket spacing, and collapse
whitespace. `crc32_ieee` is CRC-32/ISO-HDLC with the IEEE polynomial.

`Schema::validate(CrcPolicy::Strict)` requires every explicit ID to equal the computed
CRC. `CrcPolicy::Pinned` additionally accepts only the exact legacy tuples below,
including the expected computed CRC. Changing a definition therefore cannot be hidden
by retaining only its name or explicit ID. Unexpected mismatches remain errors.

Five unique legacy IDs occur eight times across the two pinned files:

| Definition | Explicit ID | Computed CRC32 | Occurrences |
| :--- | ---: | ---: | ---: |
| `ipPortSecret` | `37982646` | `402d9b47` | `api.tl`, `mtproto.tl` |
| `accessPointRule` | `4679b65f` | `020634ce` | `api.tl`, `mtproto.tl` |
| `help.configSimple` | `5a592a6c` | `066d2808` | `api.tl`, `mtproto.tl` |
| `inputPeerPhotoFileLocationLegacy` | `27d69997` | `a8f0f7a0` | `api.tl` |
| `inputStickerSetThumbLegacy` | `0dbaeae9` | `b0eff77b` | `api.tl` |

These are retained as visible compatibility exceptions, not rewritten to make a test
pass. Strict validation intentionally fails on them; the pinned report lists them.
No upstream fixture or schema byte was changed for this increment.

## Commands and deterministic output

From the `rust/` workspace, the host CLI supports:

```text
stg-tl-gen validate ../schemas/api.tl ../schemas/mtproto.tl
stg-tl-gen generate-registry ../schemas/api.tl
stg-tl-gen diff OLD.tl NEW.tl
```

`generate-registry` sorts entries by category and fully qualified name and emits a
Rust `DefinitionEntry` registry containing both explicit and computed IDs. Output does
not depend on hash-map iteration order or input path names. `diff` reports layer,
added, removed, and changed definitions after validating both inputs.

## Source and license review

- Telegram TL canonicalization reference: <https://core.telegram.org/mtproto/TL>;
  accessed 2026-12-29 UTC. This is a protocol-rule reference, not evidence of a live
  exchange.
- `gotd/tl` commit `699b9020796c1814e5d97dbf3b43800742e9b5c8` (MIT), especially
  `definition.go`, `schema.go`, `type.go`, `parameter.go`, and `flag.go`: inspected
  for grammar and constructor-ID behavior. No source file was copied verbatim into
  TELEEE. The pinned schema input remains `gotd/td` commit
  `fa000d40b71cadc554e5129ba2612ab11d46d9ea` as documented in `schemas/PROVENANCE.md`.
- `https://gist.github.com/Justasic/86601a40680e452eb35450104a29d8f2`, revision
  `d060776ed02c889c6581bf28f0cecaab91f8497f`: inspected as an independent canonicalization
  reference. No gist source was copied verbatim; no license claim is made for the gist.
  Clean-room/license review remains a gate before redistribution of derived work.

## Verification limits and remaining G1 work

Local checks are static only: delimiter review, source inspection, and independent
Python CRC/count calculations. No local `cargo`, `rustc`, or `rustfmt` execution is
claimed. Remote PR #3 verification for code checkpoint `7d35c36d4acfd1f61ec3204184c37af372504f3e`
passed: core run `52638968475` (host `162895703226`, no_std `162895703553`,
supply-chain `162895703724`) and Android run `52638968428` (job `162895702931`).
These run IDs identify the Rust code checkpoint; subsequent documentation-only
commits do not alter the tested Rust sources. PR #3 remains open pending G0 review.

The registry generator is not yet a typed serializer. G1 still requires canonical
encoding tests, MTProto 2.0 authorization-key derivation, RSA fingerprint verification,
AES/CTR/IGE transport, session/container handling, network/lab/probe integration, and
the applicable live/device gates.
