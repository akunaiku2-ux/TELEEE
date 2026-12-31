# ADR-0029: DC wire ID dan batas media-only

- Status: **READY — pure-Rust source checkpoint; PR #26 exact-head CI evidence is tracked in PR #26 and Status Board #2; not live-verified or G1 complete.**
- Tanggal: 2026-12-29 UTC.
- Scope: `stg-net::dc::DcWireId` dan transformasi DC signed yang eksplisit.
  Tidak ada socket, DNS, pemilihan alamat/CDN, authorization-key, session, atau
  live Test DC.

## Konteks dan sumber primer

Referensi digunakan pada pin gotd/td
`fa000d40b71cadc554e5129ba2612ab11d46d9ea`:

- `telegram/dcs/plain.go`: pada path Obfuscated2, Test DC menambah 10000 untuk
  `dcID >= 0` dan mengurangi 10000 untuk `dcID < 0`.
- `telegram/dcs/mtproxy.go`: `mtProxy.MediaOnly` membalik tanda hanya ketika
  `dc > 0`; DC yang sudah negatif tetap negatif.
- `telegram/internal/manager/create.go`: path key-exchange Test menambahkan
  10000 pada `Options.DC`. Path ini tidak disamakan secara diam-diam dengan
  transformasi signed pada `plain.dialTransport`.

Source tersebut adalah referensi perilaku, bukan wrapper Telegram, bukti
kompatibilitas live, atau otorisasi untuk melakukan probe Test DC.

## Keputusan

1. `DcWireId` menyimpan signed `i32` tetapi hanya menerima nilai nonzero dalam
   rentang signed 16-bit. Rentang ini cocok dengan API Obfuscated2 Rust yang
   menerima `dc: i16`; nilai yang akan wrapping ke `uint16` ditolak, bukan
   disilangkan secara diam-diam.
2. `mtproxy_media_only()` mengikuti path MTProxy secara eksplisit: positif
   menjadi negatif, negatif tetap tidak berubah. Fungsi ini tidak mengklaim
   perilaku `plain.MediaOnly` atau pemilihan candidate CDN/media-only.
3. `plain_obfuscated_handshake(test)` mengikuti path `plain.dialTransport`:
   Test positif/nonnegatif menambah 10000, Test negatif mengurangi 10000, dan
   path non-Test mengembalikan ID apa adanya.
4. `DcId` yang sudah ada tetap mewakili logical/account DC untuk DC produksi
   dan Test positif `1..=5`. Metode lamanya memakai konstanta `TEST_DC_OFFSET`
   yang sama tanpa mengubah hasilnya. Signed/negative key-exchange policy yang
   belum memiliki path dan vektor yang terverifikasi tidak digeneralisasi.
5. Aritmetika menggunakan `checked_add`/`checked_sub`; hasil di luar signed
   16-bit menghasilkan `DcWireError::Overflow`. Nol dan input di luar rentang
   menghasilkan `DcWireError::InvalidDataCenter`.

## Validasi dan batas

- Test deterministik mencakup DC positif, DC negatif, media-only MTProxy yang
  sudah negatif, Test/Obfuscated2 positif dan negatif, path non-Test, nol,
  batas signed 16-bit, dan overflow.
- Tidak ada alokasi, I/O, RNG, credential, atau dependensi baru. Modul tetap
  pure Rust dan tidak membuka koneksi.
- Pemilihan candidate `Primary`/`MediaOnly`/`CDN`, ordering IPv4/IPv6/static,
  DNS, retry, proxy socket, dan integrasi `stg-net` ke Obfuscated2 tetap menjadi
  gerbang terpisah. Tidak ada klaim perilaku server atau live Test DC.
- Exact-head `ci-core`, `ci-android-ffi`, dan `ci-android-apk` harus diverifikasi
  pada SHA code sebelum status `CI PASSED` digunakan. Hasil dan Run ID dicatat di
  Status Board #2; dokumentasi ini tidak menganggap edit lokal sebagai bukti build.
- Live Test DC tetap memerlukan `STG_TEST_DC_ONLY=1` dan persetujuan eksplisit.
  Tidak ada klaim physical-device, release, G1 completion, atau
  `core-wave1-ready`.
