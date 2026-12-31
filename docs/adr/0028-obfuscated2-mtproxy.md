# ADR-0028: Obfuscated2 dan batas MTProxy

- Status: **MERGED CHECKPOINT — PR #24 merged at `1e476fdf206699c36d72876961e4be62c70ebeee`; exact-head CI passed; not G1 complete or live-verified.**
- Tanggal: 2026-12-29 UTC.
- Scope: Sans-I/O Obfuscated2 header and directional AES-CTR streams in `stg-wire`.
  Socket I/O, MTProxy link parsing, FakeTLS, auth-key/PFS/SRP, session/network
  integration, and live Test DC are separate increments.

## Konteks dan sumber primer

`stg-wire` saat ini mempunyai framing Abridged, Intermediate, dan Padded
Intermediate, tetapi tidak mempunyai Obfuscated2. Master prompt memerlukan
header 64 byte, dua arah AES-256-CTR, secret MTProxy, dan penolakan FakeTLS.
Agar offset tidak ditebak dari memori, keputusan ini memakai source yang sudah
pin di repositori:

- gotd/td `fa000d40b71cadc554e5129ba2612ab11d46d9ea`:
  `mtproxy/obfuscated2/keys.go`, `keys_util.go`, `obfuscated2.go`,
  `server.go`, `obfuscated2_test.go`, dan `mtproxy/secret.go`.
- Telegram Desktop `ee5819bf3913f9e61cb4135c07bb37f58798711e`:
  `Telegram/SourceFiles/mtproto/details/mtproto_tcp_socket.cpp` dan
  `Telegram/SourceFiles/mtproto/connection_tcp.cpp` untuk reserved prefix dan
  secret/codec boundary.

Source tersebut adalah referensi protokol, bukan wrapper Telegram dan bukan
bukti koneksi live. Vektor dan hasil verifikasi ada di
`docs/mtproxy-obfuscated2-vectors.md`.

## Opsi yang dipertimbangkan

1. Menggunakan wrapper Telegram/gotd: ditolak karena melanggar pure-Rust core
   dan menyembunyikan batas Sans-I/O.
2. Membuat CTR dari primitive AES-256 yang sudah ada: dipilih. Ini menghindari
   dependensi baru, membuat counter big-endian dan konsumsi byte eksplisit, serta
   tetap dapat diuji tanpa jaringan.
3. Membuat RNG OS di dalam modul: ditolak. CSPRNG disuntikkan melalui
   `record::RandomSource`; test memakai byte deterministik.
4. Menerima seluruh string secret MTProxy secara ambigu: ditolak. API rendah
   menerima secret key 16 byte yang sudah dipisahkan dari tag/host; parser link
   dan FakeTLS harus fail-closed di lapisan yang memang mendukungnya.

## Keputusan wire dan KDF

Header yang dikirim adalah tepat 64 byte:

```text
init[0..56] plaintext || E_init(init)[56..64]
```

Sebelum header ditulis, `init` adalah 64 byte hasil CSPRNG. Pada kandidat yang
diterima, bytes `56..60` diganti dengan tag protocol 4 byte dan bytes
`60..62` dengan DC sebagai little-endian signed 16-bit. Bytes `62..64` tetap
random. Header pertama 56 byte tidak dienkripsi; delapan byte terakhir adalah
ciphertext dari CTR yang sama yang akan dipakai untuk payload outbound.
Dengan demikian state outbound CTR telah maju tepat 64 byte sebelum payload
pertama.

Derivasi dari `init` sebelum protocol/DC disisipkan:

```text
encrypt_key = init[8..40]       (32 byte)
encrypt_iv  = init[40..56]      (16 byte)
reverse     = reverse(init[8..56]) (48 byte)
decrypt_key = reverse[0..32]    (32 byte)
decrypt_iv  = reverse[32..48]   (16 byte)
```

Untuk secret key MTProxy kosong, key dipakai langsung. Untuk secret key 16 byte,
kedua key diganti dengan:

```text
encrypt_key = SHA256(encrypt_key || secret_key)
decrypt_key = SHA256(decrypt_key || secret_key)
```

IV tidak di-hash. CTR adalah AES-256-CTR dengan counter big-endian, sama dengan
Go `cipher.NewCTR` dan OpenSSL `aes-256-ctr`. Setiap arah mempunyai state CTR
sendiri; `encrypt` dan `decrypt` tidak di-reset pada fragmentasi read/write.

Candidate random ditolak bila memenuhi salah satu aturan yang sama pada gotd
dan Telegram Desktop pin: byte pertama `0xef`; little-endian word pertama
`0x44414548` (`HEAD`), `0x54534f50` (`POST`), `0x20544547` (`GET `),
`0x4954504f` (`OPTI`), `0x02010316`, `0xdddddddd`, atau `0xeeeeeeee`; atau
little-endian word kedua (`init[4..8]`) nol. Source Desktop memakai
`reserved16 = 0x02010316`; source pin tidak mendefinisikan filter prefix TLS
yang lebih luas. Jangan menambah aturan tersebut tanpa sumber/ADR baru.
Kandidat ditolak diulang dari CSPRNG, bukan diubah menjadi header lain. Batas
lokal 1.024 kandidat mencegah RNG yang rusak menyebabkan loop tanpa akhir;
batas ini bukan konstanta protokol Telegram.

## Secret, DC, dan batas fail-closed

- API rendah menerima `[]` untuk direct Obfuscated2 atau tepat 16 byte key untuk
  MTProxy yang sudah di-parse. Panjang lain ditolak. Jangan passing seluruh
  secret link yang berisi tag/host sebagai key; parser link tetap menjadi
  tanggung jawab adapter yang terpisah.
- `ee` FakeTLS memakai ClientHello/ServerHello dan TLS record framing di source
  gotd; ia bukan mode Obfuscated2 biasa. Modul ini tidak mengklaim dukungan
  FakeTLS dan adapter harus menolaknya dengan error bertipe, bukan fallback ke
  koneksi langsung.
- DC offset Test (`+/-10000` pada path gotd tertentu), media-only, dan CDN tidak
  dihitung oleh modul ini. Caller menyerahkan wire DC yang sudah divalidasi;
  tidak ada offset diam-diam atau klaim perilaku server.
- Header receive harus berukuran tepat 64 byte. Server-side `accept` memakai
  stream yang di-swap seperti gotd dan memeriksa tag protocol yang diharapkan
  setelah dekripsi. Unknown tag/mismatch menolak handshake dan menjatuhkan
  state; tag bukan authentication key, sehingga owner tetap wajib menolak
  metadata DC/protocol yang tidak diizinkan dan menutup koneksi pada error.
- Semua key/IV/tmp buffer sensitif di-zeroize. `Debug` tidak mencetak secret,
  key, IV, header, atau payload. Tidak ada OTP/password dalam modul ini.
- Modul tetap Sans-I/O dan tidak melakukan socket, DNS, retry, atau live probe.
  Pada error owner koneksi wajib membuang state dan menutup koneksi; modul tidak
  diam-diam mereset CTR atau fallback tanpa obfuscation.

## Konsekuensi dan verifikasi

Implementasi dan test deterministik sudah ditulis untuk header dan payload
gotd, secret kosong, secret 16 byte, retry reserved prefix, RNG failure,
fragmentasi, continuity CTR, receive accept/mock-server, dan input
secret/header invalid. Vektor independent dihitung dengan Python `hashlib` dan
OpenSSL. Code head `5463dd97d7d27a23fb287617335cb909577e09e0` lulus:

- `ci-core` run `52934580070`: host fmt/clippy/tests, supply-chain, dan `no_std`
  **SUCCESS**.
- `ci-android-ffi` run `52934580066`: **SUCCESS**.
- `ci-android-apk` run `52934580050`: **SUCCESS**.

Run `52933457264` (head `8e2acd7`) dan `52934108353` (head `1dfe25b`) adalah
history repair untuk mutability/format dan CTR counter block; keduanya bukan bukti
final. Head dokumentasi-only `2b70805` memakai `[skip ci]`; verifikasi terpisah
pada SHA itu melalui `workflow_dispatch` juga **SUCCESS**: core `52939765278`,
FFI `52939765222`, dan APK `52939765511`.

PR #24 di-merge sebagai `1e476fdf206699c36d72876961e4be62c70ebeee`. Post-merge
`main` CI pada merge commit tersebut **SUCCESS**: core `52940745035`, FFI
`52940744987`, dan APK `52940744994`. Hasil ini tidak menginferensikan CI untuk
commit dokumentasi atau code berikutnya.

Belum ada klaim live Test DC, physical-device, release, G1 completion, atau
`core-wave1-ready`. ADR ditinjau ulang jika source pin, KDF/CTR, secret parsing,
DC convention, atau kebijakan FakeTLS berubah.

Increment terpisah ADR-0030 menambahkan parser secret/link dan FakeTLS record/HMAC
primitive dalam `stg-wire::mtproxy` dan `stg-wire::faketls`. Keputusan scope di
atas tetap berlaku: primitive tersebut bukan ClientHello generator, socket
handshake, nesting Obfuscated2, atau verifikasi live. Full FakeTLS transport tetap
merupakan increment berikutnya yang harus fail-closed.

Checkpoint berikutnya dicatat terpisah di ADR-0031: `faketls_transport` menambahkan
Sans-I/O FakeTLS dan nested Obfuscated2 dengan minimal reference ClientHello.
Pernyataan di atas tetap menjelaskan scope PR #24/PR #28; ADR-0031 mencatat code
head `ef3c67c…` CI PASSED dan tidak mengklaim browser-compatible production
transport, live Test DC, atau G1 completion. Evidence documentation-only
checkpoint diverifikasi/di-record terpisah di PR #31/Status Board #2.
