# MTProxy/FakeTLS deterministic vectors

Status: **synthetic fixtures with an independent static model and remote Rust CI
on code head `01cbfa2869b139c62928df4ea098c32e60486278`; no live Test DC result
and no local Rust test claim.** The secret/link examples come from the
pinned gotd `mtproxy/secret_test.go` and `examples/mtproxy-connect/main.go` at
`fa000d40b71cadc554e5129ba2612ab11d46d9ea`. The ClientHello/ServerHello values
below were generated independently with Python `hmac` and `hashlib.sha256` and
then checked by a separate Python record-walk model.

## Secret and link fixtures

```text
Simple =
52a493bdfb90eea55739eabff2d92a14
Simple Base64URL (unpadded) = UqSTvfuQ7qVXOeq_8tkqFA
Simple Base64URL (padded)   = UqSTvfuQ7qVXOeq_8tkqFA==

Secured =
ddf05fb7acb549be047a7c585116581418
Secured with ee tag (gotd test) =
eef05fb7acb549be047a7c585116581418

FakeTLS with cloak host =
ee852380f362a09343efb4690c4e17862e676f6f676c652e636f6d
# key = 852380f362a09343efb4690c4e178628
# tag  = ee
# host = google.com

Reference link forms:
tg://proxy?server=1.2.3.4&port=443&secret=52a493bdfb90eea55739eabff2d92a14
https://t.me/proxy?server=proxy.example.com&port=8443&secret=UqSTvfuQ7qVXOeq_8tkqFA==
```

These are parsing fixtures only. They do not authorize connecting to an endpoint.

## ClientHello digest fixture

The synthetic secret is the ASCII bytes `0123456789abcdef` (hex
`30313233343536373839616263646566`). The injected timestamp is
`0x4cb208bd` (1.286.736.061, 2010-10-10 01:01:01 UTC). The record has a
five-byte TLS header and a structurally consistent ClientHello handshake with
SNI `google.com`, a 32-byte session ID, and cipher suite `0x1301`; its total
length is 103 bytes.

```text
record =
16030100620100005e0303fc16c92b18936d0fda2e5fb84cc506321089b391171ccf14b61204e75a80817020404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f00021301010000130000000f000d00000a676f6f676c652e636f6d

ClientRandom =
fc16c92b18936d0fda2e5fb84cc506321089b391171ccf14b61204e75a808170

HMAC before timestamp XOR =
fc16c92b18936d0fda2e5fb84cc506321089b391171ccf14b61204e7e788333c
```

Construction: zero `record[11..43]`, calculate `HMAC-SHA256(secret, record)`, copy
the 32-byte result into ClientRandom, then XOR its final four bytes with the
little-endian timestamp. Verification zeroes ClientRandom again, checks the first
28 bytes constant-time, recovers the timestamp with XOR, and compares the timestamp
constant-time. This fixture checks only digest/timestamp behavior; it is not a
browser fingerprint or a live ClientHello.

## ServerHello packet fixture

The packet contains, in order:

1. a Handshake record containing a structurally consistent ServerHello
   (82-byte handshake body, matching session ID and cipher suite);
2. one additional Handshake record (`0b 00 00 00`);
3. a ChangeCipherSpec record (`01`);
4. an Application certificate record (`14 00 00 00`).

```text
packet =
16030300520200004e030318a48d9ddddaf09447838d38f5effbabf6368a3053e2c0383d8a67af0f70c13d20404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f1301000006002b0002030416030300040b000000140303000101170303000414000000

ServerRandom/HMAC =
18a48d9ddddaf09447838d38f5effbabf6368a3053e2c0383d8a67af0f70c13d
packet length = 111 bytes
```

The HMAC input is `ClientRandom || packet` with `packet[11..43]` zeroed. The
independent Python check recomputed the same digest and walked the records to the
certificate Application record. Rust tests additionally cover tampering, wrong
client random, wrong secret, truncation, trailing bytes, missing ChangeCipherSpec,
and excessive handshake records.

## FakeTLS transport increment (code head CI passed; documentation checkpoint [skip ci])

The new `faketls_transport` module uses the same 103-byte ClientHello record
above, now constructed with an explicit four-byte handshake header before the
body. The independent Python construction reproduced the record exactly,
including ClientRandom `fc16c92b18936d0fda2e5fb84cc506321089b391171ccf14b61204e75a808170`
and timestamp `1286736061`.

For the nested mock exchange, Python/OpenSSL independently modeled a 64-byte
Obfuscated2 header with random byte `0x11`, protocol `dd dd dd dd`, and DC wire
`10002`. The client `ping` and server `pong` payloads recovered in the correct
directions after the header consumed 64 CTR bytes. Code head
`ef3c67c5a7cd146585cfdd75854102f6a2f20b99` subsequently passed `ci-core` run
`52960557243`, `ci-android-ffi` run `52960559984`, and `ci-android-apk` run
`52960563095`; all three are **SUCCESS**. The initial `4795644…` core failure was
the test record-offset repair described in ADR-0031. These Python/OpenSSL checks
remain static independent checks, not live verification. The minimal ClientHello
profile is not a browser/uTLS fingerprint or a live handshake. The following
documentation-only checkpoint uses `[skip ci]`; its exact-head evidence is tracked
externally in PR #31/Status Board #2.

## Streaming ServerHello reassembly addendum

`FakeTlsServerHelloReader` uses the same 111-byte packet fixture. Its boundary walk
accepts the first Handshake record, the additional Handshake record, ChangeCipherSpec,
and the final Application record, ending at byte 111. A separate Python model walked
those records and reproduced the ServerRandom HMAC. It also simulated one-byte
fragments, a 20-byte partial prefix followed by a coalesced chunk, and a suffix after
the packet; the model preserved the suffix and reported the expected consumed count.

Rust source tests cover the same fragmentation/coalescing cases plus invalid initial
record rejection and poisoning. Formatter WASM and `git diff --check` are static
checks only. Exact-head remote CI on `80f31f6561c654d04ebd90dcc990764f44228199`
passed `ci-core` `52973537523`, `ci-android-ffi` `52973541273`, and
`ci-android-apk` `52973544958`; the APK `failure`-level `CI-EVIDENCE` annotation
caveat remains despite aggregate SUCCESS. This addendum does not claim socket/DNS
transport, a browser fingerprint, or a live handshake.

## Verification boundary

The Python model passed as a static independent check. Remote code head
`01cbfa2869b139c62928df4ea098c32e60486278` also passed `ci-core` run `52955362609`
(host fmt/clippy/tests, supply-chain, and no_std), `ci-android-ffi` run
`52955362615`, and `ci-android-apk` run `52955362638`; all three are **SUCCESS**.
This is not a substitute for mock-server integration, physical-device verification,
or an explicitly authorized live Test DC probe. Those remain separate gates
recorded in the follow-up PR and Status Board #2. The documentation-only checkpoint
uses `[skip ci]`; its own exact-head evidence is tracked externally.
