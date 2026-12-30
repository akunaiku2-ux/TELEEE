# ADR-0024: Manual MTProto service objects

- Status: **G1 IMPLEMENTATION — source checkpoint written and statically formatted;
  exact-head remote CI and review are pending**. No local Rust compilation,
  test result, live Test DC, physical-device result, or wave-ready claim is made.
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

## Gerbang

Self-review BAB 28, `cargo fmt --check`, clippy, workspace tests, TL profiles,
supply-chain/lockfile verification, dan `no_std` build (termasuk
`thumbv7em-none-eabi` untuk crate murni) harus lulus pada satu batch CI remote
exact-head. Live Test DC tetap memerlukan `STG_TEST_DC_ONLY=1` dan persetujuan
eksplisit. Tabel klasifikasi `seq_no` lengkap, jendela waktu/bootstrap, PFS/SRP,
encrypted transport, dan integrasi `stg-net`/`stg-lab`/`stg-probe` masih terbuka.
Tidak ada `core-wave1-ready`, GitHub Release, atau klaim G1–G5 selesai dari ADR ini.
