# ADR-0006: Revisi rqbit dan mitigasi pause/resume

- Status: **G0 REVIEW — spike isolated ditinjau; exact-head CI/audit evidence: Status Board #2**.
- Tanggal: 2026-12-30 UTC.

## Riset dan penolakan

Pin resmi `librqbit 9.1.0` (`4309d38769ef93f6ee4f01a1ab147009a197fa8f`) dan fork
`anefzaoui/rqbit` (`ef50d87f4a9d5be9e3951b74f722433f9b46bd76`,
`6ae4fcb6889ada879dd9053779d5ea07edac3859`) diperiksa. Fork tidak diadopsi.
Reqwest 0.13 pada jalur tersebut menarik `rustls-platform-verifier`; backend
`sha1-crypto-hash` menarik OpenSSL pada Linux/Android, sedangkan `sha1-ring`
memakai AWS-LC. Fork juga mempunyai diff besar sehingga bukan patch drop-in yang
telah disetujui.

Revisi resmi 8.1.1 (`00b97485160ff5b5aa2b379ea0815d568ec665f0`) mempertahankan
reqwest 0.12, tetapi lockfile G0 memilih `leaky-bucket 1.1.5` yang memerlukan
Rust 1.95 dan `quick-xml 0.37.5` yang terkena RUSTSEC-2026-0194/0195. Karena
UPnP adalah dependensi wajib pada revisi tersebut, pin transitive tidak dapat
memperbaiki advisory tanpa mengubah graph.

## Keputusan

Spike isolated memakai commit resmi `ikatson/rqbit`
`4e5f94cbcf1d57ec500885c77cf1e24d70232d89`, dengan
`default-features = false` dan `rust-tls`. Commit ini masih mempunyai reqwest
0.12 dan feature `rust-tls`, serta manifest upstream yang meminta `quick-xml
0.41`; perubahan reqwest 0.13 terjadi pada commit berikutnya. Package version
yang diekspos oleh `librqbit::version()` adalah `9.0.0-rc.0`. Ini adalah pin Git
diagnostik, bukan klaim bahwa rilis crates.io dengan perbaikan tersebut telah
diterbitkan.

Dependensi langsung tetap reqwest **0.12.24** dengan
`rustls-tls-webpki-roots`; Tokio dikunci pada **1.53.5** untuk perbaikan
RUSTSEC-2026-0386 tanpa memasuki rentang rentan 1.54.0. Feature spike juga
meminjam pin `leaky-bucket` **1.1.2** (MSRV 1.63) agar transitif DHT tidak memilih
1.1.5 yang memerlukan Rust 1.95. Tidak ada fork, default TLS, web UI, Postgres,
Prometheus, OpenSSL, atau platform verifier yang diadopsi.

Feature `torrent-rqbit` hanya membuktikan link dan konstruksi TLS; `default`
tetap tidak mengaktifkannya. Lisensi rqbit adalah Apache-2.0. Lockfile dan graph
fitur aktual diverifikasi pada exact-head CI dan dicatat di Status Board #2; hasil
itu tidak membuktikan keamanan pause/resume atau perangkat fisik.

## Pause/resume dan batas keamanan

Bug `.bitv` #735/#773 dan concurrent add #711 belum terbukti diperbaiki pada
revisi ini. Produksi torrent dilarang sampai piece journal yang persisten,
watchdog stuck-piece, flush saat pause, dan uji crash/resume diimplementasikan
serta lulus. Diagnostic tidak membuat `Session`, DHT, listener, tracker, UPnP,
or transfer. AWS-LC untuk SHA-1 dan seluruh unsafe/code native transitif masih
memerlukan audit serta build Android; tidak ada klaim pause/resume aman.

## Gerbang

CI host dan Android harus membangun feature isolated, `cargo-deny`/`cargo-audit`
harus lulus, dan hasilnya dicatat. Advisory tidak boleh di-ignore hanya untuk
membuat job hijau. Uji torrent live, pause/resume, dan perangkat fisik tetap
gerbang terpisah. Jika spike tidak dapat diperbaiki bersih, perubahan fallback
harus didokumentasikan pada ADR baru sebelum G1.
