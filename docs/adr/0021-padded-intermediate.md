# ADR-0021: Padded Intermediate MTProxy

- Status: **G1 IMPLEMENTATION — implementasi dan test ditulis; code head `1e2730f` lulus CI
  remote; review provenance, merge, dan gerbang live tetap terbuka**.
- Tanggal: 2026-12-29 UTC.

## Konteks

`stg-wire` sebelumnya hanya mendukung Abridged dan Intermediate, serta menolak
Padded Intermediate. Dokumentasi resmi `core.telegram.org/mtproto/mtproto-transports`
tidak dapat diambil langsung pada akses ini (HTTP 403). Source `gotd/td` pada pin
`fa000d40b71cadc554e5129ba2612ab11d46d9ea`, khususnya
`proto/codec/padded_intermediate.go` dan `proto/codec/intermediate.go`, memberikan
bukti implementasi yang dapat diperiksa untuk varian MTProxy/gotd.

## Keputusan

- Increment ini mendukung **Padded Intermediate varian MTProxy/gotd dengan
  padding 0–3 byte**, bukan mengklaim seluruh varian padding 0–15 dari teks
  dokumentasi resmi yang belum dapat diverifikasi langsung.
- Tag koneksi Padded Intermediate adalah `dd dd dd dd`; tag tersebut tidak
  dimasukkan ke dalam frame oleh fungsi encoder, sama seperti tag Intermediate
  `ee ee ee ee` tidak dimasukkan oleh encoder yang ada.
- Length field Intermediate dan Padded Intermediate adalah **panjang body**, tidak
  termasuk 4 byte length field itu sendiri. Payload Intermediate harus tidak kosong
  dan kelipatan 4 byte.
- Payload Padded Intermediate asli harus tidak kosong dan kelipatan 4 byte.
  Padding disediakan caller sebagai byte CSPRNG; crate ini tidak membuat RNG sendiri.
- Decoder memotong `body_len % 4` byte padding. Body dengan panjang kurang dari 4
  byte ditolak. Quick ACK ditolak dengan error bertipe agar tidak disalahartikan
  sebagai MTProto payload.
- Decoder memiliki batas packet per frame dan batas buffer agregat. `with_limits`
  memungkinkan kedua batas dikonfigurasi, tetapi batas buffer tidak dapat melebihi
  hard cap global 16 MiB.
- Encrypted records, Obfuscated2, dan varian padding lain tetap di luar increment
  ini dan tidak boleh diasumsikan kompatibel.

## Gerbang

Review statis, test deterministik untuk seluruh panjang padding, fragmentasi,
multiple frame, quick ACK, alignment, dan batas packet/buffer harus lulus pada CI
remote exact-head. Tidak ada klaim live Test DC, perangkat fisik, atau implementasi
MTProto lengkap dari ADR ini.

## Bukti verifikasi remote

- Code head `1e2730f2da250ca8229fb5af4e6bbfc4c2a3721b` lulus core run
  `52717683089` (host `163155327490`, no_std `163155327890`, supply-chain
  `163155327952`) dan Android run `52717683128` (job `163155325451`).
- Run awal `52716577918` dan `52717251426` gagal pada diagnostik rustfmt/clippy;
  perbaikan formatting dan test buffer kemudian diverifikasi pada head di atas.
  Kegagalan historis tersebut tidak dihapus dari catatan.
- Tidak ada kompilasi lokal, live Test DC, perangkat fisik, merge, atau release
  yang diklaim dari bukti ini.
