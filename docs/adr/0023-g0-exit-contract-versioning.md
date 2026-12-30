# ADR-0023: Gerbang keluar G0, versi kontrak, dan batas klaim

- Status: **G0 decision — reconciles BAB 22/26/29 without claiming later waves**.
- Tanggal: 2026-12-29 UTC.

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

## Versi dan tag

Tag `core-contract-v0.1.0` sudah terbit pada commit `7fcc9eb` sebelum gerbang
terpenuhi dan targetnya mempunyai trailer co-author yang dilarang. Tag tersebut
**non-compliant, tidak boleh dipakai, dan tidak boleh dipindahkan**. Tag
`core-contract-v0.2.0` adalah kandidat historis, bukan baseline migrasi `0.3.0`.
Karena nama BAB 22 `core-contract-v0.1.0` sudah terpakai secara tidak sah, kontrak
kandidat ini memakai versi `0.3.0`; tag baru `core-contract-v0.3.0` hanya boleh dibuat
setelah exact-head CI dan review lulus. Ini adalah deviasi nama yang terdokumentasi,
bukan klaim bahwa tag sudah ada sebelum tindakan publikasi. Status aktual tag dicatat
pada Status Board #2; tag lama tidak diubah.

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
