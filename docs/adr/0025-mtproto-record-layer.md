# ADR-0025: MTProto 2.0 encrypted record layer

- Status: **G1 SOURCE CHECKPOINT — static BAB 28 review written; not compiled or CI PASSED by this document.**
- Tanggal: 2026-12-29 UTC.
- Scope: `rust/stg-wire/src/record.rs` and its deterministic tests/fixtures only.
  Obfuscated2, authorization-key handshakes, PFS/SRP, sockets, session/network
  integration, and live Test DC are not implemented by this ADR.

## Konteks dan alternatif

Modul transport Sans-I/O dan codec manual MTProto sudah ada, tetapi belum ada
record layer terenkripsi. gotd `fa000d40b71cadc554e5129ba2612ab11d46d9ea` dan
`gotd/ige` digunakan sebagai referensi protokol/API, bukan sebagai wrapper
Telegram atau bukti live. RustCrypto `aes 0.9.1`, `sha2 0.11.3`, `subtle
2.6.1`, dan `zeroize 1.8.1` dipakai sebagai blok primitif/hash/comparison dan
zeroization; implementasi IGE tetap ditulis di atas blok AES.

Alternatif yang dipertimbangkan:

- Menggunakan mode IGE dari crate lain akan menambah dependensi dan menyembunyikan
  invarianta blok; keputusan ini memakai primitive AES-256 dan rumus IGE eksplisit.
- Membuat RNG OS di dalam modul akan melanggar `no_std` dan menyulitkan pengujian
  deterministik. RNG disuntikkan melalui `RandomSource`; `encrypt_record` dengan
  padding eksplisit disediakan untuk vektor dan adapter yang sudah memiliki byte.
- Mempercayai jam lokal saat offset belum sinkron akan membuka celah replay. Keputusan
  bootstrap adalah fail-closed untuk record terenkripsi sampai owner sesi menyediakan
  `server_now_unix_seconds`; hanya path handshake/sinkronisasi waktu yang boleh
  mendahului record. Tidak ada fallback jam lokal atau bypass replay.

## Keputusan wire dan kriptografi

Semua integer pada record memakai little-endian. Envelope luar adalah:

```text
auth_key_id[8] || msg_key[16] || AES_256_IGE_ciphertext[]
```

Plaintext yang dienkripsi adalah:

```text
salt[8] || session_id[8] || msg_id[8] || seq_no[4] ||
message_data_length[4] || opaque_object_body[] || random_padding[]
```

Body tetap opaque `Object`; modul ini tidak menebak constructor atau schema.
Constructor-aware dispatch wajib memanggil policy manual/service yang fail-closed
sebelum body digunakan; record layer tidak melemahkan gerbang unknown-constructor.
Body minimal 4 byte, kelipatan 4, dan maksimal 1 MiB sesuai batas lokal yang sudah ada.
Padding harus 12–1024 byte dan total plaintext harus kelipatan 16. Padding tidak
pernah ditambahkan diam-diam oleh IGE; `padding_len_for` hanya menghitung panjang
yang valid dan caller/source acak menyediakannya.

Untuk arah klien→server, `x = 0`; untuk server→klien, `x = 8`:

```text
msg_key_large = SHA256(auth_key[88+x .. 120+x] || plaintext_with_padding)
msg_key       = msg_key_large[8 .. 24]

sha256_a = SHA256(msg_key || auth_key[x .. x+36])
sha256_b = SHA256(auth_key[40+x .. 76+x] || msg_key)
aes_key  = sha256_a[0..8] || sha256_b[8..24] || sha256_a[24..32]
aes_iv   = sha256_b[0..8] || sha256_a[8..24] || sha256_b[24..32]
```

IV mempunyai 32 byte dan dibagi menjadi dua blok IGE awal. Dengan `C[-1]` dan
`P[-1]` dari dua blok IV tersebut:

```text
C[i] = AES_K_encrypt(P[i] XOR C[i-1]) XOR P[i-1]
P[i] = AES_K_decrypt(C[i] XOR P[i-1]) XOR C[i-1]
```

`decrypt_record` memverifikasi `msg_key` dengan `subtle::ConstantTimeEq` setelah
dekripsi dan sebelum membaca/mempercayai field dalam atau menyalin body. `auth_key_id`
juga dibandingkan constant-time. Kegagalan tidak jatuh ke plaintext atau mode tanpa
verifikasi.

## Validasi, state, dan batasan sumber daya

- `AuthKey` menyimpan kunci 256 byte dan ID wire-format yang disuplai handshake;
  SHA-1 derivation ID tidak dimasukkan ke increment ini. Debug key di-redact dan
  key/material sementara di-zeroize pada drop.
- `decrypt_record` memerlukan `expected_session_id`; sesi nol atau tidak cocok
  ditolak. Client `msg_id` positif, kelipatan 4, dan fraksi bawah nonzero; server
  `msg_id` positif dan ganjil. `seq_no` tidak boleh negatif.
- Panjang body negatif, bukan kelipatan 4, melebihi buffer, atau melebihi batas
  lokal ditolak. Sisa padding diperiksa terhadap plaintext yang sebenarnya.
- Receive time memakai detik tinggi 32 bit dari `msg_id` dan jendela tertutup
  `[-300s, +30s]` terhadap waktu server yang disuntikkan. Waktu tidak sinkron,
  waktu negatif, atau overflow aritmetika gagal tertutup.
- `validate_received_record` memakai `ReplayTracker` yang sudah ada (window 500,
  kapasitas 1.000), bukan mendefinisikan ulang `SessionStore` atau tracker.
  `TooOld` menjadi error eksplisit. Duplikat tidak boleh di-dispatch ulang, tetapi
  keputusan ACK parity tetap dikembalikan agar ACK yang hilang dapat diperbaiki.
  Tidak ada monotonicitas global pada receipt.
- Seluruh alokasi record memakai `try_reserve_exact` dan batas `MAX_RECORD_*`;
  plaintext/ciphertext sementara di-zeroize. Body yang dikembalikan dimiliki caller.
  Modul tetap Sans-I/O: pada error, owner koneksi wajib membuang paket dan menutup
  koneksi sesuai kontrak integrasi; modul ini tidak mengklaim telah melakukan I/O.
- Outbound `msg_id`/`seq_no` tetap menjadi tanggung jawab `MessageIdAllocator` dan
  `OutgoingSeqNo` di `service.rs`; record layer tidak menduplikasi state tersebut.

## Verifikasi yang ditulis (bukan bukti eksekusi Rust)

1. Vektor KDF client/server diadaptasi dari gotd `crypto/key_test.go` untuk auth key
   `00..ff` dan msg key `00..0f`.
2. `record-ige-aes256.bin` berisi key/IV/plaintext/ciphertext 160 byte. Ciphertext
   dihitung independen dengan OpenSSL AES-256-ECB dan rumus IGE gotd.
3. `record-mtproto2-client-envelope.bin` (72 byte) dan
   `record-mtproto2-server-envelope.bin` (88 byte) dihitung independen dengan
   Python `hashlib` dan OpenSSL, termasuk header, padding, `msg_key`, KDF, dan IGE.
   `msg_key` fixture adalah `a35ab5c5e889f2014d79dadbff968937` (client) dan
   `ad13756560b4bba86708c290f137137c` (server). Key fixture bersifat sintetis.
4. Test beside implementation mencakup vektor tersebut, tamper ciphertext/msg_key/ID,
   arah salah, sesi salah, panjang negatif/berlebih, padding pendek, blok IGE parsial,
   batas body/padding, RNG injeksi/kegagalan, waktu batas, duplikat, dan replay di
   luar window. Test ini belum dijalankan secara lokal; eksekusi wajib pada CI.
5. Pemeriksaan statis yang dilakukan: `git diff --check`, parsing TOML/lockfile, dan
   dekripsi fixture independen dengan Python/OpenSSL. SHA-256 fixture:
   - IGE: `83dba7d06cf55a9f8925934a87df23f99eb7abecb03d645d87d38b40ecbd39f8`
   - client envelope: `715937e66d34d9f44365d8a0604f405613ced3b42b239c1797d6dc614c6409b0`
   - server envelope: `88dbae7443d30932cf8cf20fb194e8071595722002bd010427502abdab4a6560`

## Gerbang dan kondisi tinjau ulang

Belum ada run CI untuk perubahan record layer ini. Exact-head `ci-core` dan
`ci-android-ffi` (serta APK bila dipicu workflow yang relevan) harus diverifikasi
pada satu SHA sebelum status berubah menjadi CI PASSED. Tidak ada klaim live Test
DC, physical device, GitHub Release, G1–G5 completion, atau `core-wave1-ready`.
Obfuscated2, handshake permanen/temporary, PFS/SRP, session/network, constructor
policy integration, dan live gates tetap terbuka. ADR ditinjau ulang jika rumus
MTProto, versi dependensi, aturan bootstrap waktu, atau kebijakan replay berubah.
