# Catatan spesifikasi MTProto — riset G0

Status: **pin sumber dan pertanyaan terbuka**, bukan implementasi protokol lengkap.
Tanggal akses: 2026-12-29 UTC. Label: **terkonfirmasi** = source lokal/pin;
**tersirat** = inferensi dari source; **belum diketahui** = memerlukan verifikasi.

## Layer dan constructor

- Pin lokal `api.tl`/`mtproto.tl` menyatakan layer **237**. gotd dan tdesktop pada
  pin yang dicatat juga memakai layer tersebut. Ini terkonfirmasi untuk file pin,
  bukan bukti layer resmi terbaru; akses langsung core.telegram.org kembali 403.
- Perubahan constructor auth/upload/channel/update dari layer sebelumnya belum
  diaudit lengkap. G1 harus membuat diff layer dan menolak constructor tak dikenal.
- Simbol minimum ada pada `schemas/required-symbols.txt`; semua nama tersebut telah
  dicari pada input lokal. Parser/CRC, closure transitif, golden registry, dan diff
  layer telah diimplementasikan pada G1. Bukti workspace test untuk code checkpoint
  `7d35c36d4acfd1f61ec3204184c37af372504f3e` adalah PR #3 core run `52638968475`;
  run current head dicatat pada Status Board #2/PR #3. Lima ID legacy tetap dilaporkan;
  strict validation menolak mismatch. Audit perubahan constructor dari layer sebelumnya
  masih terbuka.

## Objek MTProto manual (belum aktif di parser)

Pinned `schemas/mtproto.tl` mempunyai **69 definisi aktif**. Baris berikut sengaja
masih berupa komentar dan tidak ikut dalam jumlah tersebut, registry, atau closure:

| Objek | Bentuk pada pinned comment | Varian referensi lokal / status |
| :--- | :--- | :--- |
| `rpc_result` | `rpc_result#f35c6d01 req_msg_id:long result:Object = RpcResult;` | gotd `mt.tl` memakai `Object`; decoder request-ID dan `Object` masih manual. |
| `message` | `message msg_id:long seqno:int bytes:int body:Object = Message;` | gotd `mt.tl` juga tanpa ID eksplisit; jangan menebak ID atau menganggap API `message` sama. |
| `msg_container` | `msg_container#73f1f8dc messages:vector<message> = MessageContainer;` | gotd `mt.tl` memakai bare `vector<%message>`; bentuk bare/boxed dan batas container harus diverifikasi sebelum runtime. |
| `msg_copy` | `msg_copy#e06046b2 orig_message:Message = MessageCopy;` | Pinned comment menandai tidak dipakai; jangan aktifkan tanpa kebutuhan dan uji. |
| `gzip_packed` | `gzip_packed#3072cfa1 packed_data:string = Object;` | gotd `mt.tl` memakai `packed_data:bytes`; varian `string`/`bytes` dan batas 32 MiB belum diverifikasi live. |

Objek ini tetap **manual dan belum diimplementasikan** dalam `stg-tl-gen`/`stg-wire`.
Jangan meng-uncomment-nya ke schema pinned hanya untuk menaikkan counts: hash dan
provenance input harus tetap utuh. Implementasi berikutnya harus membuat schema
manual terpisah, memverifikasi CRC dan varian tipe, serta menguji container, gzip,
`rpc_result`, dan service-message behavior.

## Transport framing G1 (draft)

- `stg-wire` menulis decoder Sans-I/O untuk Abridged, Intermediate, dan Padded
  Intermediate MTProxy/gotd, dengan fragmentasi, multiple frame, batas packet
  16 MiB, dan batas buffer agregat. Encoder Intermediate telah diperbaiki agar
  length field berisi panjang body, bukan panjang total termasuk header.
- Padded Intermediate memakai tag koneksi `dd dd dd dd` (tidak disertakan dalam
  frame), payload asli tidak kosong/kelipatan 4, dan padding caller-CSPRNG 0–3
  byte. Decoder memotong `body_len % 4`; quick ACK dan body yang tidak dapat
  di-decode dengan aman ditolak.
- Sumber implementasi: gotd/td pin
  `fa000d40b71cadc554e5129ba2612ab11d46d9ea`, file
  `proto/codec/padded_intermediate.go` dan `proto/codec/intermediate.go`, diakses
  2026-12-29 UTC. Dokumentasi resmi langsung mengembalikan HTTP 403; teks 0–15 byte
  tidak dijadikan dasar klaim kompatibilitas. Varian padding lain, Obfuscated2,
  encrypted records, dan quick ACK handling lanjutan tetap terbuka.
- Test deterministik mencakup seluruh panjang padding, fragmentasi, multiple
  frame, vektor wire, quick ACK, alignment, length field, batas packet/buffer,
  dan oversized input. Code head `1e2730f` lulus core run `52717683089` dan
  Android run `52717683128`; tidak ada kompilasi lokal, live Test DC, atau uji
  perangkat fisik yang diklaim.

## RSA dan fingerprint

Dua PEM publik produksi/Test DC berasal dari TDLib pin
`61f2c63ee8aa0020f00d1d937b3eefb47a466767`. Fingerprint dihitung dari TL
`n:string || e:string` tanpa constructor tambahan, SHA-1, lalu 8 byte suffix
ditafsirkan little-endian signed `i64`. Perhitungan dan vektor gotd dicatat pada
`schemas/PROVENANCE.md`.

Mapping branch production/test terkonfirmasi dari source TDLib; kecocokan dengan
`resPQ` Test DC live **belum diketahui**. Tidak ada handshake yang diklaim.

## Obfuscated2 dan DC ID

gotd `telegram/internal/manager/create.go` menambah 10000 pada `Options.DC` untuk
Test DC key exchange. `telegram/dcs/plain.go` menambah offset hanya ketika
Obfuscated2 dipakai. `stg-net` memisahkan `key_exchange_id()` dan
`obfuscated_handshake_id()`; ID logis tetap dipakai untuk account scope. Aturan
negative/media-only DC belum didukung pada tipe G0 dan harus ditambahkan dengan
vektor sebelum digunakan.

Dengan/tanpa secret proxy: source menunjukkan secret memengaruhi tag/codec dan
handshake Obfuscated2; derivation exact untuk seluruh varian belum diimplementasikan
atau diverifikasi. G1 memerlukan vektor primer untuk secret empty, MTProxy TLS, dan
codec custom.

## Service message dan PFS

Daftar `content-related` belum disalin sebagai fakta final. G1 harus membandingkan
source primer dan menguji setiap service message; jangan menganggap semua seq_no
sama. Temporary auth key/PFS, binding MTProto v1, expiry, dan perilaku server saat
kunci kedaluwarsa masih **belum diketahui secara live** dan belum diimplementasikan.

Error yang hanya muncul tanpa `initConnection` atau layer terlalu lama belum
diverifikasi; G1 harus menguji `initConnection`, layer mismatch, dan error terkait
terhadap server tiruan/Test DC yang diizinkan.

## Upload/download dan batas server

Jumlah part maksimum untuk akun biasa/Premium/bot, retensi potongan server,
perilaku `tg_file_id` setelah perubahan sesi/kunci, masa `file_reference`, dan
ambang `FLOOD_WAIT` **belum diketahui** dari source yang dipin. Jangan menghardcode
angka tanpa konfigurasi resmi. G1/G2 harus mencatat sumber konfigurasi aplikasi,
uji server tiruan, dan fallback backoff terbatas.

## Bot/channel

Method minimum untuk scaffold tercantum pada `required-symbols.txt`; izin bot,
batas admin/bot/channel, discovery `access_hash`, dan batas pembuatan channel
belum diverifikasi sebagai aturan server current. Implementasi harus mengambil data
aktual melalui RPC dan fail closed saat batas tidak diketahui.

## Verifikasi berikutnya

G1 wajib membaca sumber primer yang dapat diakses, membuat diff layer, vektor RSA
live yang diizinkan, vektor Obfuscated2, dan tabel error/service message. Setiap
nilai “belum diketahui” harus mempunyai rencana uji dan cadangan fail-closed.

## Tabel batas dan asal angka

| Ukuran/atribut | Nilai G0 | Status/source | Dinamis atau cadangan |
| :--- | :--- | :--- | :--- |
| TL layer | 237 | terkonfirmasi pada pin lokal/gotd/tdesktop | wajib revalidasi official sebelum G1 |
| TL value/frame | maksimal 16 MiB | batas keamanan lokal, bukan batas server | konfigurasi dapat diperketat; tidak menaikkan tanpa ADR |
| TL depth/vector | 64 / 1.000.000 | batas anti-DoS lokal | generator harus memakai batas yang sama |
| Abridged/Intermediate/Padded Intermediate packet | maksimal 16 MiB | batas anti-DoS lokal | Padded Intermediate MTProxy/gotd 0–3 byte ditulis pada draft `stg-wire`; varian padding lain belum diverifikasi |
| Upload part | belum diketahui | tidak boleh dikarang dari memori | baca `help.getAppConfig`/`help.getConfig`; fallback fail-closed |
| Jumlah part akun/Premium/bot | belum diketahui | belum ada sumber primer yang dapat dibaca | jangan hardcode; konfigurasi runtime + error bertipe |
| Retensi part server | belum diketahui | belum diverifikasi | uji server tiruan/Test DC yang diizinkan |
| `file_reference` | belum diketahui secara praktis | konteks asal belum diimplementasikan | simpan konteks asal dan refresh saat error |
| FLOOD_WAIT/paralelisme | belum diketahui | tidak ada angka tetap | backoff terbatas dari server + jitter terkendali |
| Admin/bot/channel | belum diketahui | tidak diasumsikan 50 sebagai aturan current | ambil rights/config aktual dan reject overflow |
| Message/container | belum diketahui | belum diimplementasikan | batas lokal dan uji server |

## Error dan service message

| Pertanyaan | Status | Rencana verifikasi/cadangan |
| :--- | :--- | :--- |
| Service message `content-related` | belum diketahui lengkap | bandingkan gotd/tdesktop primer dan buat tabel constructor/seq_no |
| Kunci sementara kedaluwarsa saat transfer | belum diketahui live | uji PFS expiry pada server tiruan; retry dengan key baru tanpa plaintext fallback |
| Error tanpa `initConnection` atau layer lama | belum diketahui | uji RPC server tiruan dengan varian init/layer; simpan katalog error resmi bila tersedia |
| Bot method/access hash channel | sebagian simbol minimum terkonfirmasi | verifikasi izin aktual dan akses melalui RPC, bukan handle tebakan |

Sumber primer yang telah dipin: gotd/td `fa000d40b71cadc554e5129ba2612ab11d46d9ea`,
tdesktop `ee5819bf3913f9e61cb4135c07bb37f58798711e`, dan TDLib
`61f2c63ee8aa0020f00d1d937b3eefb47a466767`. core.telegram.org kembali HTTP 403
pada akses langsung; keterbatasan ini dicatat, bukan diisi dengan inferensi.
