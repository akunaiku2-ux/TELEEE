# Kontrak core-api-spec — kandidat G0 0.1.0

Status: **DRAFT sampai CI hijau dan review**. Versi scaffold: `0.1.0`; brand:
TELEEE; applicationId: `io.github.akunaiku2ux.teleee`; Rust: `1.89.0`; TL pin:
`237`; target: `aarch64-linux-android`, API minimum 26.

## Permukaan `stg-core`

`Engine::new()` membuat state `New`. `initialize()` mengizinkan transisi
`New -> Ready` dan bersifat idempoten pada `Ready`; setelah `shutdown()` state
menjadi `Stopped`, dan `initialize()` pada `Stopped` mengembalikan
`InvalidState`. `shutdown()` idempoten dan tidak menghapus akun/data.

`version_info()` mengembalikan versi core, layer pin, target Android, dan toolchain.
`self_check()` hanya valid pada `Ready`; ia menjalankan diagnostic storage, PQC,
and TLS secara blocking. Pemanggil Android harus membawanya ke worker thread.
Hasil berupa tiga boolean `storage`, `pqc`, dan `tls`; `live_test_dc` tidak ada
pada report dan tidak pernah diasumsikan benar.

Semua operasi jaringan, login, transfer, chat, drive, sync, dan streaming yang
belum diimplementasikan harus mengembalikan `NotImplemented { operation }` atau
`Unsupported`; tidak boleh dikembalikan sebagai sukses.

## Batas resource awal

- TL: maksimum 16 MiB per nilai, kedalaman maksimum 64, vector maksimum 1.000.000
  elemen; alokasi menggunakan checked arithmetic dan `try_reserve`.
- Transport: maksimum packet 16 MiB dan aggregate decoder 16 MiB; padded
  intermediate yang belum diverifikasi ditolak.
- Store API: cursor/item ID 16 byte; halaman katalog maksimum 1.000 item; session
  dan vault value maksimum 1 MiB; delta maksimum 1.000 entry/16 MiB.
- Stream: read-ahead maksimum 1 MiB; range offset+length diperiksa overflow.
- Downloader: segment count 1–16; torrent operation tetap `NotImplemented` pada
  jalur umum, kecuali spike feature yang tidak membuka session.

## Isolasi

`AccountScope` memuat `account_id`, `owner_kind`, `owner_id`, `dc_id`, dan
`environment`. Production dan Test DC harus dipisahkan pada tipe/environment,
direktori data, brankas, kunci RSA, dan konfigurasi. ID logis DC disimpan terpisah
from ID key-exchange/Obfuscated2 yang dapat di-offset untuk Test DC.

## Error stabil

Kategori: `Network`, `RateLimit`, `Authentication`, `Permission`, `NotFound`,
`Conflict`, `Integrity`, `Crypto`, `StorageFull`, `Database`, `ReadOnly`,
`Cancelled`, `InvalidArgument`, `Unsupported`, `NotImplemented`, `InvalidState`,
`Internal`. Detail dan tindakan pemulihan terdapat pada
`events-and-errors.md`. Error tidak boleh memuat rahasia atau pesan server mentah.
