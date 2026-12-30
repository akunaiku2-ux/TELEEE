# TL schema parser and registry generator

Status: **G1 implementation draft**. PR #3 was merged at
`172455715f777320db27325cae5f4d8b6d79cafd`; its source head `9f4bc55` passed
core run `52712756269` and Android run `52712766571`. This document describes
the host-side parser/registry, build-time constructor metadata, and the
descriptor-driven typed codec in `rust/stg-tl`; it is not a claim of generated
field structs, a completed MTProto protocol, live Test DC access, Android device
verification, or a release tag. The subsequent bare-constructor hardening draft
requires separate verification.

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
registry output, golden output, the documented vector CRC example and local CRC
regressions, and layer/definition diffs.
`transitive_closure` joins the API and MTProto graphs, includes every constructor with
a referenced result type (including empty/forbidden variants), skips generic variables,
and rejects unknown roots or types. A root may also name an abstract result type such
as `User`, `Message`, or `Update`; it expands to every constructor with that result
type instead of requiring a constructor with the same name.

The profile catalog now covers the BAB 7.3 roots explicitly. `bot-worker` contains
handshake and bounded upload/download methods. `drive-only` adds authentication,
users/peers/channels/admin, message media and history, channel updates, and help
configuration. `chat-full` conservatively roots every pinned function in addition
to its explicit dialog/contact/reaction/draft/forum/sticker/voice/search roots.
Abstract roots include the empty, forbidden, service-message, and update variants.
The schema bytes and provenance remain those recorded in `schemas/PROVENANCE.md`;
layer 237 is a pinned input, not a claim about the newest official Telegram layer.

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
stg-tl-gen closure drive-only ../schemas/api.tl ../schemas/mtproto.tl
stg-tl-gen diff OLD.tl NEW.tl
stg-tl-gen diff OLD.tl NEW.tl drive-only ../schemas/mtproto.tl
```

`generate-registry` sorts entries by category and fully qualified name and emits a
Rust `DefinitionEntry` registry containing both explicit and computed IDs. Output does
not depend on hash-map iteration order or input path names. A golden test fixes the
complete output for a small schema; the closure command prints a deterministic,
sorted constructor list for a profile. `diff` reports layer, added, removed, and
changed definitions after validating both inputs. With `PROFILE` and optional
`COMPANION...` schemas, it also reports required function symbols missing from the
new schema plus companions; this lets an API-only layer diff use `mtproto.tl` for
authentication roots without hiding a genuinely missing symbol. Semantic changes
are reported even when canonicalization gives two definitions the same CRC (for
example, adding or removing an optional `?true` field).

## Build-time constructor metadata

`rust/stg-tl/build.rs` reads the pinned `api.tl` and `mtproto.tl` on the host and
calls `generate_constructor_metadata`. Cargo features `bot-worker`, `drive-only`,
and `chat-full` are additive: enabling more than one unions their closures. With
no profile feature, only the small primitive constructor set is emitted. The
generated file is written to `OUT_DIR/tl_constructors.rs` and is never committed.

The generated `no_std` module contains stable category/name/ID/computed-ID/
explicit-ID records, deterministic profile names, and lookup functions by ID or
name. `stg-tl` uses those lookups for constructor-ID read/write operations and
rejects unknown or ambiguous IDs. Duplicate definitions with different semantics
and different constructors sharing one ID fail generation. The runtime also provides
descriptor-driven field encoding for bare/boxed values, vectors, flags, generics,
and dynamic `Object` values, with focused wire tests. Generated typed field structs
and complete MTProto objects remain G1 work. Host profile tests and bare-metal
profile builds are wired into `ci-core`.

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

Local checks for the Rust code checkpoint `59da125` are static only: delimiter
review, TOML parsing, source inspection, and independent Python schema/ID
calculations. No local `cargo`, `rustc`, or `rustfmt` execution is claimed. The
code checkpoint passed remote core run `52697353406` (host `163088232578`, no_std
`163088232254`, supply-chain `163088232591`) and Android run `52697353415` (job
`163088232438`). A later documentation-only PR head is identified separately in
PR #3 and Status Board #2; no older run is used as evidence for a new Rust change.
PR #3 is merged; the later hardening draft is tracked separately until its new
CI batch completes.

The parser/registry increment includes transitive closure and golden tests; the
runtime consumes generated constructor identity and provides the descriptor-driven
typed codec described above. The manual MTProto objects are listed in
`docs/mtproto-spec-notes.md`; they are not silently included in the active schema
count or presented as generated/runtime support. G1 still requires broader
canonical field-encoding coverage, generated typed constructors, MTProto 2.0
authorization-key derivation, RSA fingerprint verification, AES/CTR/IGE transport,
session/container handling, network/lab/probe integration, and the applicable
live/device gates.
