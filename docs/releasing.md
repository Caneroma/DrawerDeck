# Releasing Open Deck

This is the owner's guide to cutting a release, the secrets the release workflow needs, how
updates reach people, and how the release pipeline was tested. Nothing here publishes by
itself: pushing a tag, creating a release and changing repository visibility are owner
decisions.

## Where the version lives

`VERSION` holds the one version string (`0.1.0` today). `scripts/set-version.sh` writes it to:

- `crates/protocol/Cargo.toml`, `crates/host/Cargo.toml`, `crates/desktop/Cargo.toml` (package version)
- `android/app/build.gradle.kts` (`versionName`; `versionCode` is `M*10000 + m*100 + p`, so 0.1.0 is 100)
- `web/public/js/version.js` (`APP_VERSION`, shown in the browser client)
- `packaging/windows/deck-host.rc` (numeric file and product versions)
- `packaging/windows/installer.nsi` (default `VERSION` define)

`Cargo.lock` lists the `deck-*` package versions too. The script does not edit it (the lock
file is written by cargo only). `scripts/set-version.sh --check` reports it until cargo refreshes it.

`scripts/set-version.sh --check` exits non-zero when any of these disagree with `VERSION`. CI
runs it on every push and the release workflow runs it before building.

## Cut a release, step by step

1. Make sure `main` is green in CI (the `CI` workflow on the latest commit).
2. Set the version: `scripts/set-version.sh 0.2.0`.
3. Refresh the lock file without a build: `cargo metadata --format-version 1 >/dev/null`, then
   `scripts/set-version.sh --check` must print `Version check passed`.
4. In `CHANGELOG.md`, move the entries from the unreleased notes into `## [0.2.0] - YYYY-MM-DD`.
   The release notes are copied from the section whose heading is `## [<version>]`, so the
   heading must match `VERSION` exactly.
5. Commit the changed files with explicit paths: `git add VERSION Cargo.lock crates/*/Cargo.toml android/app/build.gradle.kts web/public/js/version.js packaging/windows/deck-host.rc packaging/windows/installer.nsi CHANGELOG.md && git commit -m "release: 0.2.0"`.
6. Tag the commit: `git tag v0.2.0`. The tag must be `v` followed by `VERSION`; the workflow
   stops otherwise.
7. Push the branch and the tag when the owner says so: `git push origin main v0.2.0`.
8. The `Release` workflow builds the Linux AppImage, `.deb` and tarball, the Windows
   `DeckHost.exe` and `DeckHost-Setup.exe`, the Android APK, writes `SHA256SUMS`, signs it and
   creates the GitHub release with the notes from `CHANGELOG.md`.
9. Check the release page: the assets listed below must all be there. Download them and run
   `scripts/verify-release-signature.sh <download-dir> <public-key.pem>`.

Release asset names (fixed, the app looks for them):

| Asset | Built by |
|---|---|
| `DeckHost-x86_64.AppImage` | `scripts/build-desktop.sh` (Debian 11 container) |
| `deck-host_<version>_amd64.deb` | same |
| `deck-host-<version>-linux-x86_64.tar.gz` | same |
| `DeckHost.exe` | `scripts/build-desktop.sh` (mingw cross-build) |
| `DeckHost-Setup.exe` | `scripts/build-desktop.sh` (Debian 12 container, NSIS) |
| `OpenDeck-android.apk` | Gradle release build, signed with the release keystore |
| `OpenDeck-android-debug-signed.apk` | used instead when no keystore secret is set (the release notes say so) |
| `SHA256SUMS` | `scripts/sign-release.sh` |
| `SHA256SUMS.sig` | `scripts/sign-release.sh` |

Tags with a suffix (for example `v0.2.0-rc1`) are marked as pre-releases. The suffix must match
`VERSION`, and the Windows installer takes the version verbatim, so use plain `X.Y.Z` for
anything you intend to ship. The suffix path is not tested.

## Secrets

Set them in the repository settings (Settings, Secrets and variables, Actions). The workflow
never prints them. Nothing secret is written to the repository.

| Secret | What it is | How to make it |
|---|---|---|
| `UPDATE_SIGNING_KEY` | ECDSA P-256 private key, PEM text. Signs `SHA256SUMS`. Required: the release job refuses to publish without it. | `scripts/gen-update-key.sh --out ~/secure/deck-update-key.pem`, then paste the whole PEM file. Keep the file in a password manager. |
| `ANDROID_KEYSTORE_B64` | Base64 of the release keystore (`.jks`). Optional. | `keytool -genkeypair -v -keystore ~/secure/opendeck.jks -alias opendeck -keyalg RSA -keysize 2048 -validity 10000`, then `base64 -w0 ~/secure/opendeck.jks`. |
| `ANDROID_KEYSTORE_PASSWORD` | Keystore password. | Chosen when the keystore is made. |
| `ANDROID_KEY_ALIAS` | Key alias inside the keystore (`opendeck` in the example above). | Chosen when the keystore is made. |
| `ANDROID_KEY_PASSWORD` | Password of that key. | Chosen when the keystore is made. |

Two warnings:

- Lose the update key and the app can no longer trust new releases. Replacing it requires an app
  update that embeds the new public key, shipped under the old key first.
- Lose or change the Android keystore and phones cannot install updates over the existing app,
  because Android requires the same signing key for an update.

Without `ANDROID_KEYSTORE_B64` the APK is signed with the debug key. That is fine for testing, not
for people you ask to install the app.

## How updates reach people

- Every release is a GitHub release with the assets above.
- The PC app and the phone app are meant to ask the GitHub Releases API for the latest release
  (the update code is built separately; this section describes the intended behaviour). A newer version
  shows a notice with a link. Nothing installs without a click.
- The PC app installs an update only when the file's SHA-256 is listed in a `SHA256SUMS` whose
  signature verifies against the public key embedded in the app. The check happens before anything
  is run or replaced.
- The signature is produced by:

  ```sh
  sha256sum <assets...> > SHA256SUMS
  openssl dgst -sha256 -sign update-key.pem -out SHA256SUMS.sig SHA256SUMS
  ```

  The output is DER-encoded ECDSA over the SHA-256 digest of the `SHA256SUMS` bytes. The app
  accepts DER or the raw 64-byte `r||s` form. `scripts/sign-release.sh` runs the same two steps.
- To check a signature by hand, use the public key (derive it with
  `openssl pkey -in update-key.pem -pubout -out update-key.pub.pem`):

  ```sh
  openssl dgst -sha256 -verify update-key.pub.pem -signature SHA256SUMS.sig SHA256SUMS
  ```

  `scripts/verify-release-signature.sh <dir> <key.pem>` runs that and then checks every asset hash.

## Private repository

While the repository is private, GitHub does not serve release downloads or Releases API reads to
anonymous clients. The in-app check shows "Couldn't check for updates" until the repository is
public. The owner decides when to change visibility. This pipeline does not change it.

## Action versions

The workflows use `actions/checkout@v4`, `actions/setup-java@v4`, `actions/setup-node@v4`,
`actions/cache@v4`, `actions/upload-artifact@v4` and `actions/download-artifact@v4`. Only official
actions are used. These are major tags, not commit SHAs: the pipeline was written offline, so the
SHAs could not be looked up. Pin them to full commit SHAs with the Dependabot proposals
(`.github/dependabot.yml` watches `github-actions`, `cargo` and `gradle`) before the first public
release.

## Testing without publishing

- `scripts/set-version.sh --check`: version files agree.
- `scripts/gen-update-key.sh --out <path outside the repo>`: makes a key pair.
- `scripts/release-dry-run.sh`: builds the desktop artifacts and the debug APK, stages them under
  the release names in `dist/release-dry-run/`, signs with a throwaway key and verifies.
  `scripts/release-dry-run.sh --skip-build` does the staging, signing and verification only. The
  throwaway key is generated in a fresh temporary directory outside the repository (`mktemp -d`,
  not a release key); the temp key directory is disposable. `dist/release-dry-run/` keeps only
  the staged assets, `SHA256SUMS` and `SHA256SUMS.sig`; nothing secret is inside the repository.
- Workflow YAML: parse it with `python3 -c "import yaml; yaml.safe_load(open('.github/workflows/release.yml'))"`.
  `act` is not required and is not assumed.
- The workflows themselves run only on GitHub. Their first real run is the first push and tag, which
  the owner approves.
