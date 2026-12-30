# UI inventory — layar, aksi, wiring, state, test

Traceability map (BAB 2.3/36). "Contract op" refers to `SovereignGateway`
operations; G0 contract ops exist only for lifecycle/version/self-check.
Status: **WIRED** = real gateway/local behavior in release; **GATED** = honest
unavailable state naming its core wave (no fake success); **DEBUG-PREVIEW** =
populated only via the debug-source-set preview gateway.

Global states on data screens (BAB 15.1): Loading / Empty / Populated /
Error-Retry always; ReadOnlyBlocked and Offline/RateLimited surface as error
copy + header pills when the engine reports them. `NOT VERIFIED ON PHYSICAL DEVICE`
applies to every row until the device checklist is executed.

| Screen (BAB 36) | Key actions | Contract op / local behavior | Status | Test |
| :--- | :--- | :--- | :--- | :--- |
| 36.1 Onboarding | api_id/api_hash validation, env TEST/PROD, credentials help dialog | Validators (pure); api_id+env→DataStore; hash memory-only; complete→Keystore ensure + engine initialize | WIRED | ValidatorsTest |
| 36.2 Auth phone/code | send code, resend countdown, verify code, back | `request_login_code`/`verify_login_code` → NotImplemented(G1) in release; preview succeeds in debug | GATED (G1) | unit validators; UI manual |
| 36.3 Auth 2FA | password submit (cleared after), forgot dialog | `submit_two_factor_password` → NotImplemented(G1) | GATED (G1) | manual |
| 36.4 Auth QR | token display, countdown, refresh | `request_qr_token` → NotImplemented(G1); QR bitmap rendering is G1 (ZXing decision) | GATED (G1) | manual |
| 36.5 Choose channels | storage vs index channel pick | no contract op in G0 | NOT IN G0 BUILD (route absent, no dead button) | — |
| 36.6 Account manager | current account, label edit, engine restart (switch), add account | label→DataStore; restart→gateway.restartEngine + optional cache clear | WIRED | ErrorAndCacheTest (planner) |
| 36.7 Protocol Lab | env badge, version/TL/state, run self-check, copy report | `version_info`, `state`, `self_check` real FFI; live rows state G1 plainly | WIRED (local) / GATED (live G1) | manual + CI APK |
| 36.8 RPC inspector | redacted activity list, clear | UI-level technical log entries (no payloads/secrets) | WIRED (local log) | manual |
| 36.9 Dialog list | search, folder chips (All/Unread/Ghost PQC), refresh, FABs | `dialogs` → NotImplemented(G3) release; preview list debug | GATED (G3) | manual |
| 36.10 Chat room | messages, reply/edit, entities | no G0 route (would be dead) | NOT IN G0 BUILD | — |
| 36.11 Forum topics | topic switcher | no G0 route | NOT IN G0 BUILD | — |
| 36.12 Dialog info | members/media | no G0 route | NOT IN G0 BUILD | — |
| 36.13 Ghost invite | invite flow | entry via Chats FAB → auth_ghost explainer + sign-in | GATED (G3) | manual |
| 36.14 Identity verification | Safety Number, QR fingerprint | no G0 route | NOT IN G0 BUILD | — |
| 36.15 Drive home | summary, refresh, FAB explanation | `drive_summary` → NotImplemented(G2); FAB dialog deep-links Lab | GATED (G2) | manual |
| 36.16 Files browser | search/filter/sort/grid/multi-select | no G0 route | NOT IN G0 BUILD | — |
| 36.17 Folder picker | destination tree | no G0 route | NOT IN G0 BUILD | — |
| 36.18 File detail sheet | metadata/actions | no G0 route | NOT IN G0 BUILD | — |
| 36.19 Gallery | engine items grid / honest empty+error | `gallery_items` → NotImplemented(G2) | GATED (G2) | manual |
| 36.20 Version history | revisions, restore | no G0 route | NOT IN G0 BUILD | — |
| 36.21 Encryption wizard | PQF1 setup | no G0 route | NOT IN G0 BUILD | — |
| 36.22 Unlock drive | passphrase | no G0 route | NOT IN G0 BUILD | — |
| 36.23 Share/receive folder | envelope flow | no G0 route | NOT IN G0 BUILD | — |
| 36.24 Bot pool | X/50 meter, add bot | no G0 route | NOT IN G0 BUILD | — |
| 36.25 Channels | storage channels/rollover | no G0 route | NOT IN G0 BUILD | — |
| 36.26 Channel scanner | scan/import | no G0 route | NOT IN G0 BUILD | — |
| 36.27 Sync inspector | delta status/devices | no G0 route | NOT IN G0 BUILD | — |
| 36.28 Device enrollment | fingerprint approve | no G0 route | NOT IN G0 BUILD | — |
| 36.29 Backup hub | schedule/rules | no G0 route | NOT IN G0 BUILD | — |
| 36.30 Exclusion editor | glob preview | no G0 route | NOT IN G0 BUILD | — |
| 36.31 Transfers | job cards, pause/resume | `jobs` → NotImplemented(G2) | GATED (G2) | manual |
| 36.32 Add download | URL check (SSRF local reject), sheet | `check_download_url` local validation + NotImplemented(G2) | WIRED (validation) / GATED (download G2) | ValidatorsTest |
| 36.33 Video player | Media3 portrait-first | G2 (ADR-0101) | NOT IN G0 BUILD | — |
| 36.34 Audio player | MediaSession | G2 | NOT IN G0 BUILD | — |
| 36.35 Image viewer | pinch/pager | G2 | NOT IN G0 BUILD | — |
| 36.36 PDF viewer | PdfRenderer mutex | G2 (ADR-0102) | NOT IN G0 BUILD | — |
| 36.37 Text/Markdown viewer | native Compose chunks | G2 | NOT IN G0 BUILD | — |
| 36.38 Archive viewer | zip safety | G2 | NOT IN G0 BUILD | — |
| 36.39 Trash | restore/purge queue | no G0 route | NOT IN G0 BUILD | — |
| 36.40 Offline pins | list/sizes | protected dir honored by CacheScanner; management UI G2 | PARTIAL | ErrorAndCacheTest |
| 36.41 Notes | .md editor | no G0 route | NOT IN G0 BUILD | — |
| 36.42 Clipboard/Remote | trusted devices | no G0 route | NOT IN G0 BUILD | — |
| 36.43 Proxy manager | SOCKS5/HTTP/MTProxy | no G0 route | NOT IN G0 BUILD | — |
| 36.44 Storage & cache | real dir scan, quota presets, clear cache | CacheScanner (IO), DataStore quota | WIRED | ErrorAndCacheTest |
| 36.45 Permissions center | real statuses + system settings intents | PermissionsHelper | WIRED | manual (device) |
| 36.46 DocumentsProvider settings | explanation + wave gate | screen states G2; provider class lands G2 | GATED (G2) | manual |

Settings sub-screens in the G0 build: Appearance (theme/dynamic/per-app
language intent) WIRED; Security (FLAG_SECURE real window flag, read-only
pref effect on Drive/Transfers copy, auto-clear pref effect on switch,
redacted config copy) WIRED; Notifications (honest no-push explanation +
system settings) WIRED; About (BuildConfig version/id, engine TL/state,
licenses dialog) WIRED.

Intent handling: `ACTION_SEND` text and `VIEW magnet:` are validated in
`MainActivity` (both `onCreate` and `onNewIntent`) and shown in a dialog with
Copy/Close — nothing executes automatically (BAB 14.5, G0 scope).

Process-death: navigation back stack via NavController; tab/query/filter via
saveable state; preferences via DataStore; secrets never saved (BAB 21.5).
Rotation: `configChanges` includes orientation/screenSize/uiMode so player
state (G2) survives without restart.
