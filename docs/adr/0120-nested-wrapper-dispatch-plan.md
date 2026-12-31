# ADR 0120 — Bounded nested wrapper dispatch plan

Status: G1 implementation increment. Exact-head CI evidence must be recorded separately for the actual source head; this ADR does not inherit results from PR #52 or earlier increments.

## Context

ADR-0119 added `decode_application_object` for one complete application `Object`, but the manual `rpc_result`, `msg_copy`, `msg_container`, and `gzip_packed` codecs still preserve their nested payloads as opaque bytes. A caller therefore cannot safely compose those wrappers without either guessing wrapper semantics or dispatching an earlier sibling before a later malformed sibling is discovered.

## Decision

Add `stg_wire::dispatch` as a Sans-I/O, two-phase composition layer:

- `NestedDispatchContext` requires a nonzero session ID, positive top-level `msg_id`, and nonnegative `seq_no`. These values must come from an already verified record; the module does not authenticate them.
- `plan_nested_dispatch` recursively handles the four existing manual wrappers and validates every reachable application object with `decode_application_object`. It retains owned bodies and their session/message/sequence metadata in deterministic order. An `rpc_result` contributes its positive `req_msg_id` as the explicit request correlation; a nested RPC result cannot silently replace an existing correlation.
- Only the top-level container and the container produced by `gzip_packed` are accepted as containers. An `rpc_result` result must be one application `Object`; other manual wrappers inside it are rejected rather than guessed. A container hidden by `msg_copy` or an `rpc_result` is rejected as `NestedContainer`. Other service constructors are not reinterpreted as application objects.
- `NestedDispatchPlan::dispatch` and `dispatch_application_body` invoke a caller-owned `NestedApplicationHandler` only after the complete tree has passed planning. A malformed later sibling therefore produces no callback. A handler error stops subsequent callbacks but does not roll back earlier application side effects.
- Existing per-body, container, TL, and gzip limits remain in force. The recursive wrapper walk additionally limits depth to 64, visits at most 8,192 wire bodies, and accounts for at most 32 MiB of wire/decompressed input. These are conservative local resource bounds, not claims about a server configuration.
- The plan does not perform replay/duplicate suppression, ACK updates, session replacement, application authorization, socket I/O, or session-state mutation. Callers must apply their replay/duplicate policy before dispatch. This increment is not constructor-by-constructor end-to-end G1 completion.

## Verification boundary

Deterministic tests cover direct application objects, RPC correlation, container and `msg_copy` recursion, an independently generated gzip container, malformed later siblings with zero callbacks, nested-container/RPC rejection, wrapper depth, aggregate budgets, invalid context, and non-application service constructors.

The small fixtures `dispatch-gzip-container-plain.bin` and `dispatch-gzip-container.bin` were generated independently with Python using the pinned `tlsBlockScope` constructor (`0xe725d44f`, after the TL canonical punctuation/whitespace normalization) and standard gzip framing. Their SHA-256 values are:

- plaintext container: `81f0e21c5b020477d001ce19416e890bdf2a5209f739b50f5329e8b1100bf01a`
- gzip payload: `6d554038746a05a7abd6eb94d5d4335461f83a0caef71b0a77d6ef33c1f5e859`

Static source review and `git diff --check` are local checks only. No local native Rust build, test, Clippy, Android cross-build, live Test DC, physical-device verification, tag, release, merge, G1-completion, or `core-wave1-ready` claim is made by this ADR. Required exact-head CI must be run and recorded separately.

## Remaining gates

Replay/ACK integration, constructor-by-constructor end-to-end coverage, durable production storage and key management, `stg-net`, Lab/probe/core/FFI integration, deterministic mock-server coverage, and independently approved live/device/release gates remain open.
