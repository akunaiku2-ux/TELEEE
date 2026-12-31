# ADR-0026: Lab-only session storage

- Status: **G1 LAB-ONLY DESIGN / source checkpoint; not a production vault, live login, or G1 completion claim.**
- Tanggal: 2026-12-29 UTC.
- Scope: `stg-store-api::SessionStore` yang sudah ada dan implementasi minimal
  `stg_lab::LabSessionStore`; tidak mengubah socket, login, handshake, atau backend G2.

## Keputusan

Trait `SessionStore` di `stg-store-api` tetap menjadi kontrak tunggal dan tidak
definisikan ulang. `stg-lab` menyediakan `LabSessionStore` berbasis
`Mutex<Vec<...>>` untuk pengujian deterministik tanpa I/O. Implementasi ini hanya
menyimpan byte opaque yang sudah dienkripsi oleh caller; ia tidak mengenkripsi,
tidak mempersisten, dan tidak boleh dipakai untuk secret produksi.

Batas Lab adalah 64 `AccountScope` berbeda dan `MAX_SESSION_BYTES` (1 MiB) per blob.
`load_session` mengembalikan salinan owned atau `Ok(None)` untuk scope yang belum
ada. `save_session` mengganti blob untuk scope yang sama dan menolak blob kosong,
melebihi batas byte, atau scope baru melebihi kapasitas dengan `InvalidArgument`.
Kegagalan alokasi/mutex dipetakan ke `StoreError::Backend`. `delete_session` untuk
scope yang tidak ada mengembalikan `NotFound`; penghapusan yang ada berhasil sekali.
`clear` mengosongkan seluruh store Lab. Karena trait mengembalikan `Vec<u8>` owned,
salinan hasil `load_session` tidak dapat dijamin auto-zeroize oleh wrapper; caller
bertanggung jawab membersihkannya, dan trait tidak diubah dalam increment ini.

## Keamanan dan ownership

Blob disimpan sebagai `Zeroizing<Vec<u8>>`; replace, delete, clear, error path, dan
drop membersihkan salinan sementara serta blob lama. `load_session` hanya mengembalikan
salinan owned untuk caller. Debug store hanya menampilkan jumlah entry atau label
redacted, tidak pernah byte session. Caller tetap wajib menyediakan byte terenkripsi;
tidak ada fallback plaintext, keystore, CSPRNG, atau klaim enkripsi oleh Lab store.

## Verifikasi dan batas

Test di samping implementasi mencakup round-trip/ownership, isolasi scope, replace,
delete/clear, batas byte/entry, replacement pada kapasitas penuh, dan redaction Debug.
Tidak ada Cargo/Rustc lokal, socket, login, live Test DC, physical-device, release,
atau `core-wave1-ready` yang diklaim. Setelah static review, satu batch CI exact-head
diperlukan; hasilnya dicatat terpisah.
