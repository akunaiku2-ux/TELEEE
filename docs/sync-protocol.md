# Protokol sinkronisasi — kandidat desain G0

Status: **desain awal; belum ada snapshot/delta engine atau tanda tangan produksi**.

## Format yang direncanakan

Snapshot diberi magic `#stg-snap-v1`, dikompresi zstd dengan batas dekompresi dan
anti-rasio, serta disimpan maksimal dua versi. Delta diberi magic
`#stg-delta-v1`, dibatasi 1.000 entry/16 MiB pada kontrak awal, dan ditandatangani
ML-DSA setelah implementasi key management. Format byte final, AAD, canonicalization,
dan vektor emas belum dibekukan.

## Ordering dan trust

`LamportClock` pada scaffold memakai checked increment dan observasi remote;
`DeviceTrust` hanya mengizinkan transisi yang didefinisikan dan menolak perangkat
revoked kembali menjadi trusted. Lamport LWW per field, tombstone precedence,
OwnWrites, anti-tamper, dan compaction masih memerlukan implementasi dan uji
konvergensi dua perangkat offline.

Setiap operasi sync harus mempunyai sequence, device identity, signature, dan
apply-once effect. Perangkat unknown/untrusted tidak boleh menerapkan delta. State
update dan efek datanya harus atomik; secret tidak boleh masuk snapshot/log/event.

## State machine minimum

`Unknown -> VerificationRequested -> WaitingVerification -> Trusted` atau
`Revoked`; `Trusted -> Revoked`; `Revoked -> Revoked` idempoten. Transisi lain
menjadi `InvalidTransition`. Saat proses mati, perangkat non-terminal harus dapat
dilanjutkan dari sequence terakhir; pembatalan tidak boleh menyebabkan apply ganda.

## Gerbang uji

CI harus menguji dua perangkat offline, delta asing/tamper, compaction, restart,
dan anti-replay. Live Test DC dan perangkat fisik tetap belum diverifikasi.
