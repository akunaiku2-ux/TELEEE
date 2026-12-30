# ADR-0024: Manual MTProto service objects

- Status: **G1 IMPLEMENTATION — source draft written and statically formatted;
  exact-head remote CI and review are pending**. The new `stg-wire::service`
  module and the latest container/ACK edits are uncompiled and unrun locally.
  No local Rust compilation, test result, live Test DC, physical-device result,
  or wave-ready claim is made.
- Tanggal: 2026-12-29 UTC.

## Konteks

`schemas/mtproto.tl` sengaja menyimpan deklarasi service object sebagai komentar.
Mengaktifkannya langsung ke registry API berisiko menabrak constructor API
`message` yang mempunyai ID berbeda. Referensi gotd/td pin
`fa000d40b71cadc554e5129ba2612ab11d46d9ea` menunjukkan elemen container bare,
sedangkan `msg_copy` pada generated `mt.MsgCopy` memakai `Message.Encode` boxed.
Teks layanan resmi memakai `vector message` dan `packed_data:string`; schema
snippet legacy dapat memakai `vector<%Message>` atau `bytes`. Bentuk-bentuk ini
tidak boleh disamarkan dengan menghapus `%` secara diam-diam.

## Keputusan

- `schemas/mtproto-manual.tl` adalah input manual terpisah dengan enam deklarasi:
  `rpc_result`, `msg_container`, `message`, `msg_copy`, `gzip_packed`, dan
  `msgs_ack`. `vector<message>` digunakan sebagai bentuk schema yang canonical
  text-nya sama dengan `vector message`; `msg_copy` memakai boxed `Message`;
  gzip memakai `string`. Schema pinned dan registry generated API tidak diubah.
- ID constructor eksplisit dipertahankan sebagai konstanta protokol, bukan alasan
  untuk menolak memeriksa CRC. Canonicalizer saat ini tidak menghapus penanda
  `%Name`; varian legacy tetap terlihat sebagai mismatch apabila ID-nya berbeda.
  Normalisasi `bytes` ke `string` hanya untuk field bytes langsung dan tidak
  mengubah aturan `%`.
- `stg-wire::mtproto` menulis codec untuk bare/boxed `message`, `msg_container`,
  `msg_copy`, `rpc_result`, dan preservasi `gzip_packed`. Container memakai
  vector bare tanpa constructor vector; `msg_copy` memakai original message
  boxed. `msg_copy` hanya preservasi: payload yang tersembunyi di dalamnya tidak
  diklaim telah divalidasi secara rekursif.
- Container memakai batas lokal master prompt: 1.020 pesan, container 1 MiB,
  dan body message 1 MiB. Simple `msg_container` langsung yang bersarang
  ditolak. `validate_container_message_ids` dan `validate_container_seq_no`
  memeriksa header container tanpa menerapkan monotonicitas global pada receipt.
- Gzip memakai `miniz_oxide 0.9.1` raw-DEFLATE streaming (`no_std + alloc`) dan
  `crc32fast` untuk CRC32. Parser gzip lokal menangani header opsional/FHCRC,
  trailer CRC32/ISIZE, dan menolak trailing data. Output ditambahkan bertahap
  dengan batas keras 32 MiB; fixture independen mencakup batas tepat dan satu
  byte lebih. `validate_gzip_message_container` menambahkan validasi container
  setelah dekompresi.
- Receive memakai `ReplayTracker` terurut berkapasitas terbatas (window 500,
  buffer 1.000). Duplikat tepat dan ID di bawah minimum window ditolak; ID baru
  yang reordered di dalam window diterima satu kali. `receive_message` memisahkan
  keputusan replay dari ACK: odd `seq_no` tetap berarti content-related dan ACK
  dapat tetap dikirim untuk duplikat, sedangkan even tidak.
- `stg-wire::service` menambahkan draft Sans-I/O untuk policy constructor,
  allocator `msg_id`/`seq_no`, codec service vector terbatas, ACK session-scoped,
  dan planner bad-message/bad-salt. Tabel 27 constructor memisahkan policy
  outgoing dari keputusan ACK incoming. API-level RPC memakai alokasi
  content-related terpisah; alokasi otomatis constructor `Either` memerlukan
  pilihan eksplisit, sedangkan constructor `Unverified` atau tak dikenal gagal
  tertutup.
- Policy outgoing mengikuti aturan resmi: API RPC wajib content-related dan empat
  wrapper (`msgs_ack`, `msg_container`, `msg_copy`, `gzip_packed`) wajib
  non-content. Pilihan proyek untuk ping, ping_delay_disconnect, http_wait, dan
  msgs_state_req tetap non-content sesuai master prompt; constructor lain yang
  belum memiliki aturan tunggal tidak ditebak. Incoming `Parity` mengikuti
  gotd/tdesktop, sedangkan pengecualian resmi seperti `rpc_result`,
  `new_session_created`, `future_salts`, ping/pong, dan container dicatat
  secara eksplisit. Nested/special constructor yang belum aman tetap `Unverified`.
- `msg_id` client memakai yield bits `00`, 22-bit jitter XOR pada fraksi, low word
  nonzero, dan fallback monotonic untuk clock regression. Vektor gotd
  `0x5bbe8e4e0000e428` dan vektor deterministik lokal ditambahkan; fallback
  nonzero saat low word kosong adalah aturan dokumentasi resmi, bukan bukti
  bahwa seluruh implementasi referensi identik. Server-side/yield integration
  masih terbuka.
- ACK memakai batch maksimum 16 ID atau flush 2.000 ms sebagai default lokal,
  interval diukur dari ID pertama yang pending (bukan dari idle period),
  session ID pada setiap batch, dan pembuangan queue lama saat session berubah.
  Pemilik session tetap bertanggung jawab mengirim atau membuang batch yang
  dikembalikan. Perbedaan parity-only pada referensi dengan pengecualian resmi
  harus diuji pada integrasi, bukan dianggap selesai oleh unit draft.
- Container decoder sekarang menolak `msg_id <= 0` (termasuk ID container
  nonpositif pada container kosong) dan menghitung panjang encoded container
  tepat satu kali (constructor, bare vector count, dan message header/body).
  Batas proyek tetap 1.020 pesan dan 1 MiB; batas resmi
  1.024 tidak diam-diam menggantikan aturan lokal. Perbedaan ini tetap menjadi
  gate dokumentasi/konfigurasi.
- `ResendBudget::for_bad_message` mengikat planner ke budget satu attempt
  konservatif untuk aksi resend; kode 64 tidak dapat diulang tanpa batas, dan
  aksi reset/new-session ditolak sampai session owner menyelesaikan reconciliasi.
- `bad_server_salt` planner hanya mengembalikan update+bounded resend ketika
  caller mengonfirmasi `was_sent_recently`; notifikasi yang tidak cocok diabaikan.
  gotd yang tetap memperbarui salt untuk notifikasi tidak terduga tetap dicatat
  sebagai perbedaan integrasi yang belum terselesaikan. Mapping kode 16/17
  mengikuti master prompt; perilaku gotd yang memanggil `failSession` untuk
  kode 17 juga tetap harus diuji pada integrasi, bukan disamarkan.

## Gerbang

Self-review BAB 28, `cargo fmt --check`, clippy, workspace tests, TL profiles,
supply-chain/lockfile verification, dan `no_std` build (termasuk
`thumbv7em-none-eabi` untuk crate murni) harus lulus pada satu batch CI remote
exact-head. Draft ini belum memiliki hasil compile/test tersebut. Live Test DC
tetap memerlukan `STG_TEST_DC_ONLY=1` dan persetujuan eksplisit.

Masih terbuka: audit constructor outgoing/incoming sampai tuntas, yield-bit
server-side dan jendela waktu/bootstrap, ownership/pengiriman ACK pada integrasi,
perbedaan batas container 1.020 versus resmi 1.024, resend-versus-ignore untuk
bad salt pada integrasi, PFS/SRP, encrypted transport, dan integrasi
`stg-net`/`stg-lab`/`stg-probe`. Commit `[skip ci]`, push, dan satu batch CI
exact-head telah diotorisasi oleh pengguna; belum ada hasil CI baru yang diklaim
pada saat draft ini ditulis. Tidak ada `core-wave1-ready`, GitHub Release, atau
klaim G1–G5 selesai dari ADR ini.
