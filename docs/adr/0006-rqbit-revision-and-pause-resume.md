# ADR-0006: Revisi rqbit dan mitigasi pause/resume

- Status: **DRAFT G0 — spike isolated dipilih; produksi torrent dan pause/resume belum diverifikasi**.
- Tanggal: 2026-12-29 UTC.

## Riset dan penolakan

Pin resmi `librqbit 9.1.0` (`4309d38769ef93f6ee4f01a1ab147009a197fa8f`) dan fork
`anefzaoui/rqbit` (`ef50d87f4a9d5be9e3951b74f722433f9b46bd76`,
`6ae4fcb6889ada879dd9053779d5ea07edac3859`) diperiksa. Fork tidak diadopsi.
Reqwest 0.13 pada jalur tersebut menarik `rustls-platform-verifier`; backend
`sha1-crypto-hash` menarik OpenSSL pada Linux/Android, sedangkan `sha1-ring`
memakai AWS-LC. Fork juga mempunyai diff besar sehingga bukan patch drop-in yang
telah disetujui.

## Keputusan

Spike isolated memakai resmi `librqbit 8.1.1`, tag/commit
`00b97485160ff5b5aa2b379ea0815d568ec665f0`, dengan
`default-features = false` dan `rust-tls`. Dependensinya memakai reqwest 0.12
`rustls-tls-webpki-roots` dan ring, bukan reqwest 0.13/platform verifier.
Feature `torrent-rqbit` hanya membuktikan link dan konstruksi TLS; `default`
tetap tidak mengaktifkannya. Lisensi rqbit adalah Apache-2.0.

## Pause/resume dan batas keamanan

Bug `.bitv` #735/#773 dan concurrent add #711 belum terbukti diperbaiki pada
revisi ini. Produksi torrent dilarang sampai piece journal yang persisten,
watchdog stuck-piece, flush saat pause, dan uji crash/ resume diimplementasikan
serta lulus. Diagnostic tidak membuat `Session`, DHT, listener, tracker, UPnP,
or transfer. AWS-LC untuk SHA-1 dan seluruh unsafe/code native transitif masih
memerlukan audit serta build Android; tidak ada klaim pause/resume aman.

## Gerbang

CI host dan Android harus membangun feature isolated, `cargo-deny`/`cargo-audit`
harus lulus, dan hasilnya dicatat. Uji torrent live, pause/resume, dan perangkat
fisik tetap gerbang terpisah.
