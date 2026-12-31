# Catatan spesifikasi MTProto — riset G0

Status: **pin sumber dan pertanyaan terbuka**, bukan implementasi protokol lengkap.
Tanggal akses: 2026-12-30 UTC. Label: **terkonfirmasi** = source lokal/pin;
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

## Objek MTProto manual (schema terpisah dan codec non-live)

Pinned `schemas/mtproto.tl` mempunyai **69 definisi aktif**. Baris berikut sengaja
masih berupa komentar dan tidak ikut dalam jumlah tersebut, registry, atau closure.
`schemas/mtproto-manual.tl` menyimpan enam deklarasi manual terpisah yang diturunkan
from gotd pin `fa000d40b71cadc554e5129ba2612ab11d46d9ea` serta bentuk service canonical
yang dicatat di bawah; provenance dan hash ada pada `schemas/PROVENANCE.md`. Schema ini
**tidak** di-uncomment ke `mtproto.tl` dan tidak digabungkan ke registry API karena API
sudah mempunyai constructor `message` dengan ID berbeda.

| Objek | Bentuk referensi/canonical lokal | Status increment ini (code head CI `fcbf49d…`; dokumentasi berikutnya tanpa CI baru) |
| :--- | :--- | :--- |
| `rpc_result` | `rpc_result#f35c6d01 req_msg_id:long result:Object = RpcResult;` | Schema/CRC dan codec `stg-wire::mtproto` ditulis. `req_msg_id` diverifikasi; result `Object` disimpan sebagai byte mentah sampai batas input, sesuai `proto/rpc_result.go`. |
| `message` | `message msg_id:long seqno:int bytes:int body:Object = Message;` | ID computed `0x5bb8e511` diverifikasi dari canonical definition. Codec bare (container element) dan boxed ditulis; `bytes` menjadi batas body yang eksplisit, bukan tebakan panjang Object. |
| `msg_container` | Referensi gotd memakai `vector<%message>`; canonical lokal memakai `vector<message>` (`vector message` pada CRC) | Vector bare dan CRC `0x73f1f8dc` diverifikasi secara independen. Canonicalizer tidak menghapus `%Name`; varian legacy tetap mismatch. Codec menolak simple container langsung yang bersarang dan menerapkan batas lokal master prompt. |
| `msg_copy` | `msg_copy#e06046b2 orig_message:Message = MessageCopy;` | Schema/CRC dan codec boxed original message ditulis untuk preservasi. Pemakaian runtime dan validasi rekursif payload tersembunyi belum diklaim. |
| `gzip_packed` | Referensi legacy memakai `bytes`; canonical lokal memakai `string` (`packed_data:string`) | CRC `0x3072cfa1` diverifikasi secara independen. Codec menyimpan byte terkompresi; dekompresi raw-DEFLATE bertahap, header opsional, CRC32/ISIZE, trailing rejection, batas 32 MiB, serta validasi container terkompresi sudah ditulis. Code head `fcbf49d…` lulus remote Rust tests; live belum diuji. |

Codec manual ditulis bersama test deterministik untuk round-trip, panjang body
negatif/truncated/trailing, batas jumlah container, container
bersarang, urutan `msg_id`/`seq_no`, parity `seq_no`, duplicate/reordered replay,
gzip optional header/checksum/trailing/32 MiB batas, dan container terkompresi.
Code head `fcbf49d0b6f36d9d02014502024db2a0dca27f1f` telah lulus ketiga workflow
remote exact-head: `ci-core` `52836127434`, `ci-android-ffi` `52836131729`, dan
`ci-android-apk` `52836135985`, semuanya **SUCCESS**. Commit dokumentasi-only
berikutnya tidak memiliki hasil CI baru; dokumen ini bukan bukti CI untuk commit
tersebut. Canonicalizer saat ini tetap mempertahankan `%Name` agar varian yang
tidak cocok tidak disamarkan.

### Service-message Sans-I/O (code head CI PASSED; integration gates open)

`rust/stg-wire/src/service.rs` adalah modul Sans-I/O dengan 27 entri constructor
dan dua sumbu independen: policy outgoing (`ContentRelated`, `NonContentRelated`,
`Either`, `Unverified`) serta aturan ACK incoming (`Parity`, `Always`, `Never`,
`Unverified`). Unknown constructor dan policy yang belum terverifikasi gagal
tertutup. Code head `fcbf49d…` telah lulus remote CI, termasuk workspace tests
untuk policy/test final. API-level RPC memakai `OutgoingSeqNo::next_api_rpc`;
alokasi otomatis constructor `Either` ditolak dan caller harus memilih parity
secara eksplisit. Test expected-classification memeriksa seluruh 27 entri serta
alokasi otomatis untuk setiap policy.

Bukti primer yang digunakan adalah dokumentasi resmi MTProto serta gotd pin
`fa000d40b71cadc554e5129ba2612ab11d46d9ea` dan tdesktop pin
`ee5819bf3913f9e61cb4135c07bb37f58798711e`. Aturan resmi menyatakan API RPC
wajib content-related, empat wrapper wajib non-content, dan constructor lain
boleh dipilih content-related untuk reliabilitas. Tabel saat ini menetapkan
`rpc_drop_answer`, `get_future_salts`, dan `destroy_session` sebagai
content-related; delapan constructor non-content mengikuti empat wrapper resmi
serta pilihan master prompt untuk ping/ping_delay_disconnect/http_wait/
msgs_state_req. `msg_resend_req` tetap `Either` dengan pilihan eksplisit caller.
Response/notification tanpa outgoing owner yang diklaim tetap fail-closed.
Incoming `msg_copy` mengikuti parity umum, sedangkan `rpc_answer_*` tetap
`Unverified` karena nested response. Pilihan proyek non-content bukan klaim
bahwa parity tersebut satu-satunya cara yang diizinkan server.

Allocator `msg_id` client menggunakan yield bits `00`, fraksi detik dalam unit
2^-32, XOR 22-bit jitter, low word nonzero, dan fallback monotonic. Vektor gotd
`0x5bbe8e4e0000e428` (2018-10-10 23:42:06.000013600 UTC) serta vektor rollback,
exact-second, high-jitter, dan low-word overflow lokal dicatat dalam test deterministik.
Vektor fallback baru `0x6553f100fffffff8` → `0x6553f100fffffffc` →
`0x6553f10100000004` memastikan fallback yang melintasi low word nol tetap
memenuhi aturan resmi; guard ini sengaja lebih ketat daripada fallback gotd.
Server-side msg_id/yield handling kini mempunyai primitive Sans-I/O pada ADR-0032:
yield `01`/`11`, monotonic server allocator, `ServerTime` bootstrap/offset, dan
validasi jendela waktu nanosecond precision. ADR-0033 menambahkan `SessionOwner`
Sans-I/O yang mengkomposisikan allocator, clock, replay, seq_no, dan ACK; metadata
record divalidasi sebelum observasi bootstrap dan jalur nanodetik mencegah truncation
fraksi clock. Integrasi body dispatch, retransmit/reset, Lab/probe/core/FFI, serta
verifikasi end-to-end tetap terbuka. Code head increment
`281fefeead17738a2e90b0b4cb27b4613d3cb5d3` telah mempunyai batch core/FFI/APK
**SUCCESS** (`52977304652`, `52977304634`, `52977304564`); checkpoint dokumentasi-only
berikutnya tidak mewarisi hasil tersebut untuk SHA-nya.

Codec service vector `msgs_ack`, `msgs_state_req`, dan `msg_resend_req` memakai
boxed `Vector<long>` dengan batas 8.192 ID dan menolak ID nonpositif, count
berlebih, truncated input, serta trailing bytes. `bad_msg_notification` dan
`bad_server_salt` mempunyai codec fixed-size yang terbatas. ACK pada modul ini memakai
batch default 16 ID/2.000 ms dengan interval dari ID pertama yang pending,
session-tagged batch, dan pembuangan queue lama pada session change.
Constructor-specific ACK exceptions tidak boleh dihapus
oleh parity generik; integrasi pengiriman batch masih menjadi ownership
session owner.

Container tetap memakai batas lokal 1.020 pesan/1 MiB, bukan diam-diam mengubah
batas resmi 1.024. Decoder saat ini menolak `msg_id <= 0` (termasuk container kosong
dengan ID nonpositif) dan memperbaiki perhitungan byte encoded container agar
constructor dan vector count dihitung tepat satu kali.
Test batas tepat 1 MiB dan satu byte lebih disertakan; workspace tests pada code
head `fcbf49d…` lulus dalam remote CI, tetapi uji server/live tetap terbuka.

Planner bad-message mencakup kode 16/17/18/19/20/32/33/34/35/48/64 sesuai master
prompt dan resend budget caller-owned. `ResendBudget::for_bad_message` memberikan
budget satu attempt konservatif untuk aksi resend (termasuk kode 64) dan menolak
aksi reset/new-session sampai ownership session diselesaikan. `bad_server_salt`
hanya merencanakan update+resend bila `was_sent_recently=true`; aturan resmi dan
`wasSent` tdesktop mendukung guard ini. gotd yang menyimpan salt tanpa
pencocokan tetap dicatat sebagai divergensi yang sengaja tidak diadopsi.

Addendum recovery memperbaiki mapping code 17: code 16 tetap
`SynchronizeTimeAndResend`, sedangkan code 17 menjadi `SynchronizeTimeAndNewSession`
dan ditolak oleh `ResendBudget::for_bad_message`. Varian ini mempertahankan kedua
persyaratan: sinkronisasi offset sesuai master prompt dan replacement sesi sesuai
gotd. Sumber gotd pin `fa000d40…` (`handle_bad_msg.go`)
menunjukkan clock code 17 direset dari notification's own server `msg_id`, bukan
`bad_msg_id`, lalu `failSession()` dipanggil; `session.go` mensyaratkan pending
request dikirim ulang pada connection/sesi baru. `SessionOwner::replace_with_new_session`
menyediakan boundary eksplisit dengan reconciliasi caller dan session ID baru;
helper code-17 menggabungkan reset clock pada clone dengan replacement atomic. Ini
bukan resend otomatis atau bukti integrasi live. Tidak ada live-DC, physical-device,
release, atau wave-ready yang diklaim. Code head `fcbf49d…` memiliki tiga run
exact-head **SUCCESS**; commit dokumentasi-only berikutnya tidak memiliki hasil CI baru.

Addendum request lifecycle (ADR-0034): `RequestTracker` menambahkan status permintaan
`Queued`/`Sent`/`Acked`/`Answered`/`Cancelled`/`Failed`, batas 1.024 record, dan budget
attempt caller. Varian write `SendMessage`/`SendMedia`/`ForwardMessages` wajib menyimpan
`random_id` sebelum send. Retry non-idempoten membutuhkan observed ID dan outcome
`Found`/`NotFound` dari lookup caller; `Found` melarang blind retransmission, sedangkan
idempoten dapat direct-authorize. `mark_sent` hanya mencatat aksi caller, memeriksa random
ID yang sama, dan retry dari `Sent`/`Acked` memerlukan authorization satu-use plus fresh
client `msg_id`; setiap attempt memerlukan reconciliasi baru. `seq_no` dan monotonicitas
global tetap dialokasikan oleh session owner. `pending_requests` mendukung review disconnect
dan `purge_terminal` hanya melepaskan record terminal secara eksplisit. Tracker tidak
melakukan lookup, socket, resend, reset, migrasi session, atau persistensi body. Ini adalah primitive Sans-I/O, bukan
bukti exactly-once atau reconciliasi end-to-end. Code head `c57fa92164708732b86891aa25e9dcbe65075251`
memiliki exact-head **SUCCESS**: core `53017568000`, FFI `53017567979`, APK `53017567938`
(APK retaining the `CI-EVIDENCE` caveat). Head dokumentasi-only diverifikasi terpisah dan
dicatat di PR #41/Status Board; hasil tidak diwariskan lintas head. Tidak ada live Test DC,
physical-device, release, G1 completion, atau `core-wave1-ready` claim.

Addendum disconnect reconciliation planner (ADR-0035): `stg_wire::reconcile::plan_disconnect`
mengubah snapshot metadata `RequestTracker` menjadi bounded, read-only actions untuk review setelah disconnect. `Queued` menghasilkan `SendInitial`; idempoten `Sent`/`Acked` dengan budget tersisa menghasilkan `ResendRequired`; non-idempoten yang belum direkonsiliasi selalu menghasilkan `ReconcileRandomId`, termasuk saat budget habis. Outcome `Found` menghasilkan `HoldForAnswer`, sedangkan `NotFound` hanya dapat menghasilkan resend dengan stable `random_id` yang sama dan budget tersisa. Plan tidak memanggil authorization, lookup, alokasi header, socket, automatic resend, reset/migrasi session, durable storage, atau exactly-once delivery.

Test deterministik mencakup initial send, authorization boundary, stable random ID, kedua outcome, budget exhaustion, `Acked`, `Other`, terminal records, session/bound checks, truncation, dan redaction. Ini primitive Sans-I/O, bukan bukti integrasi mock-server/live. Audit ADR-0034 dan boundaries sebelumnya tetap terbuka. Source head `73e1fc9942255eed797685accaf424d743e9f3ef` memiliki exact-head **SUCCESS**: core `53025070448`, FFI `53025070470`, APK `53025070415` (caveat annotation `CI-EVIDENCE` tetap dicatat). Head dokumentasi-only diverifikasi terpisah dan dicatat di PR #44/Status Board #2. Tidak ada live Test DC, physical-device, release, G1 completion, atau `core-wave1-ready` claim.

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
`obfuscated_handshake_id()`; ID logis tetap dipakai untuk account scope.
ADR-0029 menambahkan `DcWireId` untuk signed wire ID dengan transformasi
`mtproxy_media_only` dan `plain_obfuscated_handshake` yang diberi nama menurut
source path gotd, plus validasi signed-16-bit dan test boundary. PR #26 adalah
checkpoint kebijakan ini; status PR serta Run ID/hasil exact-head dicatat di
PR #26/Status Board #2, bukan di-cache di file ini. Pemilihan candidate
CDN/media-only, DNS, socket, dan perilaku live tetap terbuka.

Dengan/tanpa secret proxy: source gotd pin dan Telegram Desktop pin telah
memverifikasi layout header 64 byte, offset KDF, reverse inbound, SHA-256 dengan
16 byte secret, AES-256-CTR, dan reserved prefix. ADR-0028 dan
`docs/mtproxy-obfuscated2-vectors.md` mencatat vektor deterministic. Code head
`5463dd97d7d27a23fb287617335cb909577e09e0` telah lulus CI exact-head (`ci-core`
`52934580070`, `ci-android-ffi` `52934580066`, `ci-android-apk` `52934580050`).
PR #24 telah di-merge sebagai `1e476fdf206699c36d72876961e4be62c70ebeee`; hasil
post-merge dicatat di Status Board #2. FakeTLS (`ee`) dan parser link MTProxy tetap
di luar modul Obfuscated2 dan harus ditolak/disediakan oleh adapter yang
terverifikasi. ADR-0030 menambahkan checkpoint parser link/secret dan FakeTLS record/HMAC
primitive melalui `stg-wire::mtproxy` dan `stg-wire::faketls`, dengan vektor sintetis
independen dan test deterministik pada source. Parser ini belum melakukan socket,
DNS, ClientHello browser generation, atau FakeTLS handshake lengkap; model Python
static lulus. Code head `01cbfa2869b139c62928df4ea098c32e60486278` telah lulus CI
exact-head (`ci-core` `52955362609`, `ci-android-ffi` `52955362615`,
`ci-android-apk` `52955362638`), termasuk host Rust tests/no_std/Android builds;
head dokumentasi-only dicatat di PR #28/Status Board #2. FakeTLS (`ee`) masih harus
melewati verifier/adapter lengkap sebelum transport dipakai. Tidak ada klaim live
Test DC atau kebijakan CDN/media-only lengkap.

## Service message dan PFS

Parity `seq_no` sudah diimplementasikan sebagai bit content-related/acknowledgment.
Tabel 27 constructor membedakan policy outgoing dan ACK incoming. Empat wrapper
wajib non-content pada client, tiga RPC fungsi wajib content-related, pilihan
master prompt untuk ping/ping_delay_disconnect/http_wait/msgs_state_req tetap
non-content, dan `msg_resend_req` memerlukan pilihan `Either` eksplisit.
Response/notification tanpa outgoing owner yang diklaim tetap fail-closed.
Integrasi tabel tersebut dengan session/transport masih harus diuji; jangan
menganggap semua seq_no sama. Temporary auth key/PFS, binding MTProto v1, expiry,
dan perilaku server saat kunci kedaluwarsa masih **belum diketahui secara live**
dan belum diimplementasikan.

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
live yang diizinkan, vektor Obfuscated2, exact-head compile/test CI untuk setiap
perubahan code berikutnya, validasi `thumbv7em-none-eabi`, serta uji live yang
diizinkan. Code head `fcbf49d…` sudah lulus CI untuk codec/gzip/replay/policy/test
final; uji live tetap terpisah. Setiap nilai “belum diketahui” harus mempunyai
rencana uji dan cadangan fail-closed.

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
| Message/container | body maksimum 1 MiB; container maksimum 1.020 pesan dan 1 MiB | batas lokal dari master prompt; codec/test code head `fcbf49d…` lulus remote CI, bukan batas server/live | konfigurasi dapat diperketat; uji server masih terbuka |
| Gzip decompression | batas target 32 MiB | streaming bertahap dan fixture batas tepat/berlebih lulus code-head CI `fcbf49d…`; live belum diuji | perubahan code berikutnya memerlukan exact-head CI; tidak ada klaim ketahanan live gzip bomb |

## Error dan service message

| Pertanyaan | Status | Rencana verifikasi/cadangan |
| :--- | :--- | :--- |
| Service message `content-related` | tabel 27 constructor direkonsiliasi; response/notification tanpa outgoing owner tetap fail-closed | code head `fcbf49d…` lulus remote CI; integrasi session/transport masih terbuka |
| Kunci sementara kedaluwarsa saat transfer | belum diketahui live | uji PFS expiry pada server tiruan; retry dengan key baru tanpa plaintext fallback |
| Error tanpa `initConnection` atau layer lama | belum diketahui | uji RPC server tiruan dengan varian init/layer; simpan katalog error resmi bila tersedia |
| Bot method/access hash channel | sebagian simbol minimum terkonfirmasi | verifikasi izin aktual dan akses melalui RPC, bukan handle tebakan |

Sumber primer yang telah dipin: gotd/td `fa000d40b71cadc554e5129ba2612ab11d46d9ea`,
tdesktop `ee5819bf3913f9e61cb4135c07bb37f58798711e`, dan TDLib
`61f2c63ee8aa0020f00d1d937b3eefb47a466767`. Fetch langsung core.telegram.org
(termasuk `.md`) kembali HTTP 403. Excerpt halaman resmi melalui pencarian
digunakan hanya sebagai bukti dokumentasi dengan keterbatasan retrieval; keputusan
policy juga diperiksa terhadap source tdesktop/gotd. Ini bukan verifikasi live.
