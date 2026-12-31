# Self-review G1 — DC wire-ID policy (non-live)

**Status: READY — static source review complete; PR #26 exact-head CI evidence is tracked in PR #26 and Status Board #2; not G1 complete or live-verified.**

Date: 2026-12-29 UTC. Repository branch: `arena/1214e927-teleee`.
Review ini mencakup `rust/stg-net/src/dc.rs`, ekspor dan konstanta di
`rust/stg-net/src/lib.rs`, test di modul yang sama, ADR-0029, dan catatan progress.
Ia tidak menetapkan compilasi lokal, eksekusi test, perilaku server, perangkat
fisik, atau release.

## BAB 28.1 — module/dependency/trait review

- `dc` diekspor dari `stg-net`; tidak ada dependensi baru, wrapper Telegram,
  socket, async runtime, atau kode `unsafe`.
- `DcWireId` memiliki field privat sehingga invariant nonzero signed-16-bit hanya
  dapat dibuat melalui `new` atau transformasi yang memvalidasi hasil.
- `DcWireError` memiliki dua arm `Display` yang lengkap: input invalid dan overflow.
  Tidak ada error yang dibuang atau diubah menjadi fallback.
- `DcId` lama tetap tersedia dengan semantic logical/account DC. Penggantian literal
  offset menjadi `TEST_DC_OFFSET` tidak mengubah nilai untuk DC positif yang sudah
  divalidasi.

## BAB 28.2 — correctness review

- `mtproxy_media_only` hanya membalik tanda untuk nilai positif, sesuai
  `telegram/dcs/mtproxy.go` pada gotd pin. Nilai negatif tidak dibalik lagi.
- `plain_obfuscated_handshake` membedakan Test negatif (`-10000`) dan Test
  nonnegatif (`+10000`), sesuai `telegram/dcs/plain.go`. Path non-Test tidak
  mengubah ID.
- Nilai nol dan di luar signed 16-bit ditolak. Hasil transformasi diperiksa ulang;
  aritmetika memakai checked operation dan overflow tidak menjadi wrap.
- Test mencakup positif, negatif, media-only yang sudah negatif, non-Test,
  nol, batas `-32768`/`32767`, dan overflow kedua arah.
- Tidak ada klaim bahwa fungsi ini menggantikan pemilihan candidate DC, CDN,
  DNS, proxy, atau key-exchange handshake.

## BAB 28.3 — security review

- Tidak ada credential, key material, socket, DNS lookup, live endpoint, atau data
  akun dalam kode/test. Error hanya memuat kategori kegagalan, bukan input sensitif.
- Validasi ketat mencegah wrapping signed/unsigned yang dapat mengirim DC salah.
  Tidak ada fallback ke DC produksi, plaintext, atau mode tanpa obfuscation.
- Modul tidak membuka atau menutup koneksi; owner integrasi tetap bertanggung jawab
  atas kebijakan koneksi dan penutupan pada error.

## BAB 28.4 — cleanliness/ownership review

- Tidak ada `todo!`, `unimplemented!`, debug print, production `unwrap`/`expect`,
  atau kode yang dikomentari sebagai implementasi. `unwrap` hanya muncul pada test
  dengan input yang sudah diketahui valid.
- Perubahan dibatasi pada `rust/stg-net/**` dan dokumentasi core. Tidak ada
  `app-android/**`, workflow, schema pinned, tag, atau file milik AGENT-UI yang
  diubah oleh increment ini.
- ADR-0028 dan progress Obfuscated2 direkonsiliasi ke merge PR #24 yang sudah
  terverifikasi; riwayat repair tetap dibedakan dari bukti final.

## BAB 28.5 — process and next batch

Kode, test, ADR-0029, self-review, dan dokumentasi ditulis sebelum batch CI.
Pemeriksaan statis lokal terbatas pada `git diff --check`, pembacaan source pin,
dan review manual; tidak ada Cargo/Rustc lokal yang diklaim. Commit checkpoint
menggunakan `[skip ci]`. PR #26 dan Status Board #2 mencatat Run ID serta hasil
batch consolidated exact-head untuk HEAD yang sedang diverifikasi; dokumen ini
sengaja tidak meng-cache hasil CI yang berubah. Batch pertama pada head `f3be38c`
(`ci-core` `52949107253`) menemukan dua lint manual range dan dua diff rustfmt di
`dc.rs`; perbaikan hanya menerapkan range `contains` dan format yang diminta CI.
Hasil FFI/APK pada head tersebut tetap history repair, bukan bukti untuk head
berikutnya.

Belum ada merge, tag, release, physical-device, live Test DC, G1–G5 completion, atau
`core-wave1-ready` claim dari review ini. Menurut aturan repository, merge PR aktif
berhenti untuk persetujuan **Continue** dari pengguna.
