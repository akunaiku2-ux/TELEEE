# Obfuscated2 deterministic vectors

Status: **synthetic test fixtures; CI PASSED on code head
`5463dd97d7d27a23fb287617335cb909577e09e0`, not a live Test DC result.** The
primary reference is gotd/td commit
`fa000d40b71cadc554e5129ba2612ab11d46d9ea`, especially
`mtproxy/obfuscated2/obfuscated2_test.go`. All values below use protocol
`dd dd dd dd` and DC `2` (`02 00` little-endian).

The header construction is:

```text
init[0..56] || AES_256_CTR_encrypt(init)[56..64]
```

The outbound CTR stream has consumed 64 bytes when payload encryption starts.
`abcd` is the four-byte payload used in the gotd `TestEncrypt` vector. The
`decrypted_abcd` value is the result of applying the independent inbound stream
to plaintext `abcd`; it is not a claim that a server sent those bytes.

## 1. gotd `TestEncrypt` (MTProxy secret)

Synthetic fixture copied from the pinned gotd test:

```text
init =
f5768f50b731260a46be1027c2eeaa39350624f0b6da59eba56c81fe4510c2e0b61d3dd323ee02388633e3837a0c1c24fa6f29ccd724be6f416ff7b026f6cce6
secret_key =
8a96ef6e42a18c21837580cd1c91c5a8
```

Expected values (hex):

```text
header =
f5768f50b731260a46be1027c2eeaa39350624f0b6da59eba56c81fe4510c2e0b61d3dd323ee02388633e3837a0c1c24fa6f29ccd724be6fbea2dde16dc59dd2
encrypted_abcd = ca7a8226
decrypted_abcd = 8f711982
```

The first 56 header bytes are the corresponding plaintext prefix of `init`;
the final eight bytes are `bea2dde16dc59dd2`. The expected payload values match
the pinned gotd test: decimal `[202, 122, 130, 38]` and
`[143, 113, 25, 130]`.

## 2. Empty secret, sequential init (local independent vector)

This fixture deliberately uses `init = 00 01 ... 3f` and an empty secret to
check the direct/no-MTProxy-key path. It is synthetic and was calculated with
Python `hashlib` plus OpenSSL `aes-256-ctr`.

```text
init =
000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f
secret_key = <empty>
header =
000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f3031323334353637752b166d1c00fd5d
encrypted_abcd = 53cba24c
decrypted_abcd = 4eff8014
```

## 3. gotd one-character RNG/header vector

The pinned `Test_generateKeys` uses 64 ASCII `a` bytes as its random source and
16 bytes `aa` (hex `aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa`) as the secret. The expected
64-byte header is:

```text
header = (hex byte 61 repeated 56 times) || ab4162424f66fddc
```

The Rust test constructs the 56-byte `61` prefix programmatically, avoiding a
transcription error in a long hexadecimal literal.

For the same fixture, independent OpenSSL calculation gives:

```text
encrypted_abcd = 38589e09
decrypted_abcd = 14ba5d2f
```

This vector also checks that the secret is the 16-byte value `aa...aa`, not 32
ASCII `a` bytes.

## Verification and planned tests

- The gotd header and payload values above were independently recomputed with
  Python `hashlib.sha256` and OpenSSL 3.0.20 `enc -aes-256-ctr`; the gotd header
  matched exactly.
- Rust tests are written for reserved-prefix retry (including a zero second
  word), retry exhaustion, RNG failure, empty/short/long secret rejection,
  exact 64-byte header input, chunked encrypt/decrypt continuity, and a
  deterministic mock-server accept/decrypt exchange. They passed in remote
  exact-head CI on `5463dd97d7d27a23fb287617335cb909577e09e0` (`ci-core`
  `52934580070`, `ci-android-ffi` `52934580066`, `ci-android-apk` `52934580050`).
- No Cargo/Rust compilation is claimed locally by this document. The listed
  remote runs verify only that code head; any separately approved live Test DC
  verification remains required and has not been performed.
