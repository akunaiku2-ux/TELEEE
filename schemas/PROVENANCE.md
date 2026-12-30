# Schema and public-key provenance

Access date: 2026-12-29 (UTC). These are pinned reference inputs, not build-time
 downloads. A hash identifies bytes; it does not by itself prove that a source is
the current official Telegram publication.

## TL schemas

| Local file | Exact source | Source blob / local SHA-256 | Status and limits |
| :--- | :--- | :--- | :--- |
| `api.tl` | `gotd/td` `_schema/telegram.tl` at commit `fa000d40b71cadc554e5129ba2612ab11d46d9ea` (MIT) | blob `16761760fc59b9aa2c8b4d0f125f53e33ccf8c19`, 315251 bytes; local SHA-256 `58c429417486309e16655652ad5820b276573dde8006537b6c8bf12d57aa9ee4` | Exact byte match to that gotd blob. The file declares layer 237 and embeds source SHA-256 `8d4e3e6ff6ab3c1ff76673d61b8c8d7070d99b62400c0d72a3954a742cdcdf63`. It is a generated/merged reference, not the raw official file. |
| `api.tl` raw comparison input (not separately shipped) | `telegramdesktop/tdesktop` `Telegram/SourceFiles/mtproto/scheme/api.tl` at commit `ee5819bf3913f9e61cb4135c07bb37f58798711e` | blob `ccd931442cfd1e79ec3b2130a189f33163f94dbd`, 312224 bytes; SHA-256 `8d4e3e6ff6ab3c1ff76673d61b8c8d7070d99b62400c0d72a3954a742cdcdf63` | The raw tdesktop bytes match the hash embedded in the gotd file. They are **not byte-identical** to shipped `api.tl`; the gotd file adds generated/merged content. |
| `mtproto.tl` | `telegramdesktop/tdesktop` `Telegram/SourceFiles/mtproto/scheme/mtproto.tl` at commit `ee5819bf3913f9e61cb4135c07bb37f58798711e` | blob `76225965bfc794388db241f3f760db8ab79e84f8`, 5663 bytes; local SHA-256 `40c10255afb6cfcbcfc190a457a53b66ec9e410f6418cd97cc4c276709a739a9` | Exact byte match to that tdesktop blob. tdesktop is GPL-licensed; this is a protocol data input, not copied implementation code. Clean-room review is required before redistribution. |
| `mtproto-manual.tl` | Six service declarations derived from `gotd/td` `_schema/mt.tl` at commit `fa000d40b71cadc554e5129ba2612ab11d46d9ea` (MIT) and the canonical service forms recorded in `docs/mtproto-spec-notes.md`; includes `msgs_ack` | source blob `4b128153284f0c3a7b3dd1c471195aa5a942ebc7`, 3920 bytes; source SHA-256 `c660bddad01d7c6150aa3c6b1d87b3be45c877a214cbd695295edfeb57547a19`; local SHA-256 `3f92881ebe6a5f77038afe3bd2d43e83823f18b1df743519e00d6e1ba15cc073` | Separate manual input, not merged into `mtproto.tl` or the generated API registry. The API already has a different `message` constructor. Canonical local forms use `vector<message>`, boxed `Message`, and `packed_data:string`; published legacy variants are documented rather than silently erased. This is a reviewed subset with comments, not a byte-identical copy of the gotd schema. |

The direct official `core.telegram.org` schema/authentication pages returned
HTTP 403 to the retrieval tool during this wave. Search snippets were not used
as authoritative verification. Consequently, layer 237 is the layer declared by
these pinned files, **not a claim that it is the current official layer**. G1
must revalidate against a readable primary source and record any delta.

## RSA public keys

Both PEM files were extracted from literal public-key blocks in TDLib
`tdlib/td` `td/telegram/net/PublicRsaKeySharedMain.cpp` at commit
`61f2c63ee8aa0020f00d1d937b3eefb47a466767` (Boost Software License 1.0).
Source blob: `9553c2852b1b1b449d3c103ea8b561f631b3b43a` (2776 bytes). The
source's `is_test` branch contains the test key; its production branch contains
the production key. No private key is included.

| Local file | Role established by source branch | Local PEM SHA-256 | SHA-1 of TL `n:string || e:string` fields | Raw digest suffix `SHA1[12..20]` | Signed `i64::from_le_bytes(suffix)` | Big-endian display of suffix |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `telegram_test_rsa.pem` | Test DC (`is_test`) | `f10cc4bb4700743797760a4d6d14635ef6647330bd3b1f1c0c917cec5250f3e4` | `5e79685a3c1e70aef39bdb1303268d20df9858b2` | `03268D20DF9858B2` | `-5595554452916591101` (`0xB25898DF208D2603` as an unsigned bit pattern) | `0x03268D20DF9858B2` |
| `telegram_production_rsa.pem` | Production (`else` branch) | `c81f976f60a02923e5c405f69a1cf65bde8c8dc8c8aff189f92a45923fae7303` | `0e654fa95e8a12079ada852085fd64de851d9dd0` | `85FD64DE851D9DD0` | `-3414540481677951611` (`0xD09D1D85DE64FD85` as an unsigned bit pattern) | `0x85FD64DE851D9DD0` |

Fingerprint calculation uses the TL **fields only**, without an additional
constructor ID: big-endian minimal `n` and `e`, each encoded as a TL `string`,
concatenated, then SHA-1. The last eight digest bytes are reinterpreted as a
little-endian signed `i64`, matching gotd's implementation and TDLib's
`as<int64>`/memory representation. The raw suffix is also retained so a wire
byte-order mistake cannot be hidden by a decimal representation.

Independent gotd test evidence at the same gotd commit:

- `crypto/rsa_fingerprint.go`, blob `4e4759d4f1ab9bd0618924b5d920fcc70c86d375`
- `crypto/rsa_fingerpting_test.go`, blob `424dcf50b373d38ee7acd7ea3ec8d7484c26ee15`
- The upstream test key produces suffix `7539B7CE82EB8F1A`; little-endian
  signed decoding is `1914007313702140277`, exactly the upstream expected value.
  Big-endian display of that suffix is `0x7539B7CE82EB8F1A`.

TDLib source evidence (`td/mtproto/RSA.cpp`, blob
`2d57ada1951042a2228cdf8e28765d95f7a8512e`) serializes `rsa_public_key`, hashes
it, and reinterprets digest bytes with `as<int64>`. Its separate unit-test key
has expected signed fingerprint `-7596991558377038078`; that is a different key
from the Telegram PEMs above and is not represented as a live handshake result.

## Verification limits and required follow-up

- The fingerprint calculations above were independently reproduced from the
  pinned PEM modulus/exponent and the gotd test vector. They are source/vector
  evidence, **not a controlled Test DC exchange**.
- The production/test role mapping is established by the TDLib source branches,
  but the keys have not been compared with a live Test DC `resPQ` response in
  this wave. No live Test DC claim is made.
- No API ID, API hash, bot token, account session, private key, or real test
  account credential is included.
- Before G1, revalidate the official schema and key publication, run a controlled
  Test DC exchange, and record any layer/key delta in `docs/mtproto-spec-notes.md`
  and the Status Board. Unknown constructors must fail closed in the generator.
