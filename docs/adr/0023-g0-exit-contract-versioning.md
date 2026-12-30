# ADR-0023: Gerbang keluar G0, versi kontrak, dan batas klaim

- Status: **G0 decision — reconciles BAB 22/26/29 without claiming later waves**.
- Tanggal: 2026-12-30 UTC.

## Keputusan

G0 adalah riset, ADR, kontrak, scaffold 19 crate, spike, dan tiga workflow sesuai
BAB 22.1 dan 34.1. G0 tidak menyamakan dirinya dengan implementasi seluruh produk.
BAB 26 untuk `stg-core` yang menuntut seluruh kontrak terimplementasi dan nol
`NotImplemented` adalah DoD final crate pada G3 (BAB 22.1 secara eksplisit menempatkan
tuntasan `stg-core`/`stg-ffi` di G3). Pada G0, future operation harus mempunyai nama,
signature, error, ownership, dan target wave yang jelas; stub yang memang diekspos
harus fail-closed dengan `NotImplemented`.

Gerbang keluar G0 tetap `ci-core.yml` + `ci-android-ffi.yml` hijau pada exact head,
sel-review, dokumen sesuai kode, Status Board, dan daftar keterbatasan. Live Test DC
adalah gerbang G1; perangkat fisik, R8 release, dan GitHub Release adalah gerbang
release/eksternal. Keduanya tetap dicatat sebagai belum diverifikasi, bukan disembunyikan
oleh hasil CI hosted.

BAB 29 mengizinkan `belum diketahui` dengan rencana verifikasi dan cadangan. Fase 0
karenanya ditinjau sebagai lembar riset yang lengkap bila setiap referensi mempunyai
bukti primer **atau** unknown eksplisit beserta rencana/fallback fail-closed. Unknown
tidak boleh ditulis sebagai terkonfirmasi; ini tidak mengklaim grammers, layer resmi
terbaru, RSA live, atau perilaku server telah diverifikasi.

## Versi dan tag

Tag `core-contract-v0.1.0` sudah terbit pada commit `7fcc9eb` sebelum gerbang
terpenuhi dan targetnya mempunyai trailer co-author yang dilarang. Tag tersebut
**non-compliant, tidak boleh dipakai, dan tidak boleh dipindahkan**. Tag
`core-contract-v0.2.0` adalah kandidat historis, bukan baseline migrasi `0.3.0`.
BAB 22/5.4 menyebut tag `core-contract-v0.1.0`, tetapi nama itu sudah terpakai secara
tidak sah pada `7fcc9eb`; prompt yang tersimpan tetap byte-identical dan tidak diedit.
Kontrak kandidat ini kemudian dibekukan sebagai versi `0.3.0`. Tag
`core-contract-v0.3.0` telah diterbitkan pada target
`a725dc8aabd49af00e8bec481fe1afde03bdb5e1` setelah exact-head CI dan review sebelumnya
lulus. Ini adalah deviasi nama yang terdokumentasi; tag lama tidak diubah atau dipindahkan,
dan commit koordinasi berikutnya tidak memindahkan tag `0.3.0`. Status CI exact-head terbaru
dicatat pada Status Board #2, bukan diasumsikan dari publikasi tag historis tersebut.

## Handoff UI dan Issue #4

`docs/contracts/ui-handoff-map.md` wajib menjadi sumber pemetaan core ke scaffold UI,
termasuk auth challenge, `targetWave`, ownership, dan alias yang tidak mempunyai
padanan satu-ke-satu. Penulisan peta ini merupakan deliverable G0. Konfirmasi eksplisit
pemilik UI, PR/UI SHA, dan test migrasi tetap diperlukan untuk menutup Issue #4 dan
merupakan bagian integrasi G4; dokumen core tidak akan mengarang konfirmasi tersebut.

## Keterbatasan yang harus tetap jujur

Tidak ada klaim live Test DC, login nyata, transfer nyata, perangkat fisik, binding
R8 rilis, atau GitHub Release hanya karena CI berhasil. Pertanyaan BAB 29 yang belum
terjawab ditandai `belum diketahui` beserta rencana verifikasi dan fallback fail-closed;
angka server yang tidak mempunyai sumber primer tidak boleh dihardcode.
