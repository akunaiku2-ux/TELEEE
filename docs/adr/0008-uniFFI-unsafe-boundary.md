# ADR-0008: Batas unsafe UniFFI

- Status: **G0 REVIEW — batas source/metadata error ditinjau; exact-head binding/Android evidence pending di Status Board #2**.
- Tanggal: 2026-12-30 UTC.

## Keputusan

Semua crate kecuali `stg-ffi` melarang `unsafe_code`. `stg-ffi` memperbolehkan
hanya surface C ABI yang dibangkitkan UniFFI 0.32.2 dan mewajibkan
`unsafe_op_in_unsafe_fn = "deny"`. Tidak ada operasi unsafe buatan tangan pada
kode bisnis. Panic dari method ditangkap pada boundary dan dipetakan ke
`StgError::Internal`; profil release tetap `panic = "unwind"`.

## Alasan

Macro UniFFI menghasilkan `unsafe extern "C"` dan unsafe impl untuk converter.
Melarang semua unsafe pada crate tersebut akan memblokir generator resmi, bukan
memperbaiki keamanan. Batas ini diperkecil pada satu crate dan diverifikasi oleh
binding serta build Android.

## Gerbang

CI harus membangun `libstg_ffi.so`, menghasilkan Kotlin dari library yang sama,
dan memeriksa setiap LOAD segment minimal `0x4000`. Audit manual harus memastikan
tidak ada unsafe tambahan saat API diperluas. Setiap unsafe buatan tangan baru
memerlukan ADR dan komentar `SAFETY:`.
