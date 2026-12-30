# Distribution — signing, verification, updates (BAB 26)

## Release signing (owner-only)

- The release keystore is created and held by the **project owner**, never by
  an agent in the public repo. Losing it means updates cannot be installed
  over previous versions; keep an offline backup.
- CI reads four repository secrets (absent secrets ⇒ CI produces only a
  clearly-labelled `debug-no-keystore-secret` test APK and `release.yml`
  refuses to publish anything):

  - `RELEASE_KEYSTORE_BASE64` — base64 of the `.keystore` file
  - `RELEASE_STORE_PASSWORD`
  - `RELEASE_KEY_ALIAS`
  - `RELEASE_KEY_PASSWORD`

- Suggested creation (any trusted machine with a JDK; the owner may also use
  a GitHub Codespace and download the result privately, deleting the
  workspace copy afterwards):

  ```bash
  keytool -genkeypair -v -keystore teleee-release.keystore -alias teleee \
    -keyalg RSA -keysize 4096 -validity 10000
  base64 -w0 teleee-release.keystore   # → RELEASE_KEYSTORE_BASE64 secret
  keytool -list -v -keystore teleee-release.keystore -alias teleee  # record SHA-256 fingerprint
  ```

- Record the certificate SHA-256 fingerprint on the GitHub Release (the
  publish job writes `SIGNER_SHA256.txt`) and in README via an Issue to the
  README owner (AGENT-UI does not edit core-owned `README.md`).
- `applicationId` is locked by ADR-0001 (`io.github.akunaiku2ux.teleee`);
  changing it later creates a different app.

## Android developer verification (Indonesia first wave)

Per BAB 5.2/26.2 and Google's rollout plan: from 30 September 2026,
installations from participating app stores in Indonesia (and BR/SG/TH)
require a verified developer identity; directly sideloaded APKs were not
part of that first stage, with wider phases planned afterwards.
**Action for the owner before public distribution:** re-check the current
official Android developer-verification rules, register the
`applicationId` + release certificate under the appropriate (limited/
hobbyist if eligible) account type, and follow Google's sideload/ADB
advanced-user flow documentation. Agents prepare guides only; identity
registration is the owner's act.

## Updates (sideload model)

- No auto-update, no Play Billing, no GMS dependency (UI-HC-26/27).
- Users download the new signed APK from the GitHub Release and install over
  the previous build (same signature required).
- An in-app "check for updates" (browser link to Releases, only on explicit
  tap) is planned for G4/G5; it must never download or install silently.
- Engine data migrations must tolerate upgrades; downgrades are rejected by
  the engine with a clear message (core contract).

## Release gates recap (fail-closed)

`release.yml` publishes only when **all** hold: tag `v*.*.*` pushed,
`core-ready-v1.0.0` and `ui-android-ready-v1.0.0` tags exist at that commit,
CI batch green, real release secret present, signer fingerprint recorded.
Until then there is no `v1.0.0` — CI test APKs are labelled accordingly.
