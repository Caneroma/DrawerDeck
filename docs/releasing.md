# Releasing Open Deck

This is the owner's guide to cutting a release: the one-time key setup, the secrets the
release workflow needs, what the workflow does, how to roll back a bad release, and what
the in-app update check looks at. Nothing is published by accident. A release only happens
when a version tag is pushed, and pushing a tag is the owner's decision.

## Where the version lives

`VERSION` holds the one version string (`0.1.0` for the first release). `scripts/set-version.sh`
writes it to:

- `crates/protocol/Cargo.toml`, `crates/host/Cargo.toml` and `crates/desktop/Cargo.toml` (package version)
- `web/public/js/version.js` (`APP_VERSION`, shown in the browser client)
- `packaging/windows/deck-host.rc` (numeric file and product versions)
- `packaging/windows/installer.nsi` (default `VERSION` define)

`Cargo.lock` lists the `deck-*` package versions too. The script does not edit it, because only
cargo writes the lock file. `scripts/set-version.sh --check` reports a stale lock until cargo
refreshes it.

`scripts/set-version.sh --check` exits non-zero when any of these disagree with `VERSION`. CI runs
it on every push, and the release workflow runs it before it builds.

## One-time setup before the first release

1. Generate the update signing key pair outside the repository:

   ```sh
   scripts/gen-update-key.sh --out ~/secure/deck-update-key.pem
   ```

   This writes the private key (mode 600), `deck-update-key.pem.pub.pem` (public key), and prints
   the public key.

2. Replace the placeholder in `crates/host/src/update_key.pem` with the public key PEM (the block
   that starts with `-----BEGIN PUBLIC KEY-----`). The public key is not a secret and is committed.
   Until this is done the app cannot verify updates and fails closed, and the release workflow
   refuses to publish.

3. Store the private key as the `UPDATE_SIGNING_KEY` secret (see Secrets below), and keep a copy
   in a password manager.

4. Commit the public key change in its own commit before the release commit.

## Cut a release, step by step

1. Make sure the latest commit on `main` is green in the `CI` workflow.
2. Set the version: `scripts/set-version.sh 0.1.1`.
3. Refresh the lock file without a full build: `cargo metadata --format-version 1 >/dev/null`.
   Then `scripts/set-version.sh --check` must print `Version check passed`.
4. In `CHANGELOG.md`, make sure a section `## [0.1.1] - YYYY-MM-DD` exists. The release notes are
   copied from the section whose heading starts with `## [<version>]`, so the version must match
   `VERSION` exactly. The workflow stops if the section is missing.
5. Commit the changed files with explicit paths, for example:

   ```sh
   git add VERSION Cargo.lock crates/protocol/Cargo.toml crates/host/Cargo.toml \
     crates/desktop/Cargo.toml web/public/js/version.js packaging/windows/deck-host.rc \
     packaging/windows/installer.nsi CHANGELOG.md
   git commit -m "release: 0.1.1"
   ```

6. Create the tag. It must be `v` followed by `VERSION`:

   ```sh
   git tag v0.1.1
   ```

7. Push the branch and the tag when you are ready: `git push origin main v0.1.1`.
8. The `Release` workflow runs (see the next section). When it finishes, the release is public.
9. Check the release page. It must list exactly these seven files:

   | Asset | Built by |
   |---|---|
   | `DeckHost-x86_64.AppImage` | `scripts/build-linux-portable.sh` (Debian 11 container) |
   | `deck-host_<version>_amd64.deb` | `scripts/build-linux-portable.sh` |
   | `deck-host-<version>-linux-x86_64.tar.gz` | `scripts/build-linux-portable.sh` |
   | `DeckHost.exe` | `scripts/build-desktop.sh --windows-only` (mingw cross-build) |
   | `DeckHost-Setup.exe` | `scripts/build-desktop.sh --windows-only` (Debian 12 container, NSIS) |
   | `SHA256SUMS` | `scripts/sign-release.sh` |
   | `SHA256SUMS.sig` | `scripts/sign-release.sh` |

   Download the files into an empty directory and run
   `scripts/verify-release-signature.sh <download-dir> crates/host/src/update_key.pem`.
   It must print `Signature OK` and `Checksums OK`.

Tags with a suffix (for example `v0.2.0-rc1`) are marked as pre-releases. The app's update check
ignores pre-releases, so a suffixed tag is a safe way to test the pipeline on the real release page.

## What the Release workflow does

The workflow is `.github/workflows/release.yml`. It has five jobs:

1. **check-tag**: the tag must equal `v` plus `VERSION`, `set-version.sh --check` must pass, and
   `crates/host/src/update_key.pem` must hold a real public key. For a tag push it stops on any
   of these. A manual run skips the tag comparison and the key check, because it uses a throwaway key.
2. **linux**: runs `scripts/build-linux-portable.sh --no-smoke`, which builds the AppImage, the `.deb`
   and the tarball in a Debian 11 container.
3. **windows**: runs `scripts/build-desktop.sh --windows-only --no-smoke`, which builds `DeckHost.exe`
   and, in a Debian 12 container, `DeckHost-Setup.exe`. The container run has a timeout
   (`DECK_INSTALLER_TIMEOUT`, default 600 seconds) and its apt steps are retried up to three times.
4. **sign**: writes `SHA256SUMS` over the five binaries, signs it with `UPDATE_SIGNING_KEY`, and checks
   the signature against `crates/host/src/update_key.pem`. The job fails if the signature does not
   verify, if the asset set is not exactly the seven names, or if the secret is empty. The key is
   written to a 0600 file under `$RUNNER_TEMP`, never echoed, and shredded when the job ends.
   Only this job reads the secret.
5. **publish**: creates a **draft** release with the notes copied from `CHANGELOG.md`, marked as a
   pre-release when the version has a suffix. It stops if a release for the tag already exists, and
   checks that the draft has seven assets. Only when those checks pass does it publish the release.
   This is the only job with `contents: write`. The other jobs have read access.

A manual run (Actions, Release, Run workflow) does jobs 1 to 4 with a throwaway key, uploads the
result as the `dry-run-signed` artifact, and publishes nothing. Use it after changing any build or
release script. The same rehearsal runs locally with `scripts/release-dry-run.sh`.

The CI workflow (`.github/workflows/ci.yml`) runs on every push and pull request: the version
check, `cargo fmt`, `cargo clippy -D warnings`, `cargo test`, the Windows GNU target check, and
the web client's Node tests (Node 22). The browser check (`scripts/verify-web.sh`) is heavy and
runs only when started by hand from the Actions tab.

## Secrets

Set it in the repository settings (Settings, Secrets and variables, Actions). Nothing secret is
written to the repository, and the workflow never prints it.

| Secret | What it is | How to make it |
|---|---|---|
| `UPDATE_SIGNING_KEY` | ECDSA P-256 private key, PEM text. Signs `SHA256SUMS`. The release refuses to publish without it. | `scripts/gen-update-key.sh --out ~/secure/deck-update-key.pem`, then paste the whole private key file. |

Losing the private key means the app can no longer trust new releases. Replacing the key requires
an app release that embeds the new public key, and that release must be signed with the old key.
Keep an offline copy.

## Roll back a bad release

The update check offers only a version that is newer than the one running, and it reads the
newest published release. Users cannot be pushed back to an older version by the app.

1. Stop the spread first: on the release page, edit the release and tick "Set as a pre-release",
   or delete it. The update check then falls back to the previous published release.
2. Delete the tag if it must not exist: `git push --delete origin v0.1.1` and `git tag -d v0.1.1`.
3. Fix the problem and ship a higher version, for example `0.1.2`. Do not reuse the same version
   number, because the app compares versions and would not offer a rebuilt file with the same number.
4. If a user already installed the bad build, the fixed release is what they receive on their next
   check. Versions never move backwards in the update check.

## What the in-app update check looks at

The code is in `crates/host/src/update.rs` and `crates/host/src/update/`. In short:

- It asks the GitHub Releases API for the latest release of the repository the app was built from
  (`Caneroma/deck` unless `OPEN_DECK_UPDATE_REPO` was set at build time). GitHub's "latest" excludes
  drafts and pre-releases.
- It reads the version from the tag, compares it with the running version, and ignores anything that
  is not newer.
- It picks the asset for the running platform and downloads `SHA256SUMS` and `SHA256SUMS.sig`.
- It verifies the signature over `SHA256SUMS` with the public key embedded in the app. The app
  accepts DER or raw r||s signatures. A missing or placeholder key fails closed.
- It downloads the asset with a size cap, hashes it, and compares the hash with the signed list.
  A mismatch discards the download.
- It checks at most once a day unless the user asks, and it never installs without a click.

## Private repository

While the repository is private, GitHub does not serve release downloads, or Releases API reads, to
anonymous clients. The in-app check then shows that it could not check for updates. The owner decides
when the repository becomes public. This pipeline does not change repository visibility.

## Action versions

The workflows use major version tags: `actions/checkout@v4`, `actions/setup-node@v4`,
`actions/cache@v4`, `actions/upload-artifact@v4` and `actions/download-artifact@v4`. Only official
actions are used. `.github/dependabot.yml` watches `github-actions` and `cargo` each week, so the
proposals can move these to full commit SHAs when you choose to pin them.

## Testing without publishing

- `scripts/set-version.sh --check`: version files agree.
- `scripts/gen-update-key.sh --out <path outside the repo>`: makes a key pair.
- `scripts/release-dry-run.sh`: builds the desktop artifacts, stages them under the release names
  in `dist/release-dry-run/`, signs with a throwaway key and verifies. `--skip-build` does the
  staging, signing and verification only, using what is already in `dist/`. The throwaway key is
  made in a temporary directory outside the repository and is not a release key.
- The Release workflow, run by hand, does the same rehearsal on GitHub and publishes nothing.
- Workflow YAML can be checked locally with
  `python3 -c "import yaml; yaml.safe_load(open('.github/workflows/release.yml'))"`.

The workflows run only on GitHub. Their first real run is the first push of a tag, or the first
manual run, which the owner starts.
