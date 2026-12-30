# ADR-0021: Padded Intermediate MTProxy

- Status: **DRAFT — implementasi dan test ditulis; verifikasi remote belum dijalankan**.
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
- Encrypted records, Obfuscated2, dan varian padding lain tetap di luar increment
  ini dan tidak boleh diasumsikan kompatibel.

## Gerbang

Review statis, test deterministik untuk seluruh panjang padding, fragmentasi,
multiple frame, quick ACK, alignment, dan batas packet harus lulus pada CI remote
exact-head. Tidak ada klaim live Test DC, perangkat fisik, atau implementasi
MTProto lengkap dari ADR ini.
