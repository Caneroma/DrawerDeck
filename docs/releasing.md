# Releasing DrawerDeck

This is the owner's guide to cutting a release: the one-time key setup, the secrets the
release workflow needs, what the workflow does, how to roll back a bad release, and what
the in-app update check looks at. Nothing is published by accident. A release only happens
when a version tag is pushed, and pushing a tag is the owner's decision.

## Where the version lives

`VERSION` holds the one version string, for example `0.2.0`. Every version below 1.0.0 is an alpha: the app, the release
title and the texts say "0.2.0 alpha", and the number itself stays plain, because the update check skips versions with a
suffix. `scripts/set-version.sh`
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

3. Store the private key as the `UPDATE_SIGNING_KEY` secret in the `release` environment (see
   Secrets below), and keep a copy in a password manager.

4. Commit the public key change in its own commit before the release commit.

5. Create the `release` environment (see Environment approval below). Do this before the first tag.

## Cut a release, step by step

1. Push the release to the `staging` branch first and make sure it is green in the `CI` workflow. `main` then moves to the
   same commit.
1a. Write the list for people in `crates/desktop/src/whats_new.rs`: a `Release` entry for the new version, with its
   news in plain words. It must be there before the version is set, or the window shows no "What is new".
2. Set the version: `scripts/set-version.sh 0.2.0`.
3. Refresh the lock file without a full build: `cargo metadata --format-version 1 >/dev/null`.
   Then `scripts/set-version.sh --check` must print `Version check passed`.
4. In `CHANGELOG.md`, make sure a section `## [0.2.0] - YYYY-MM-DD` exists. The release notes are
   copied from the section whose heading starts with `## [<version>]`, so the version must match
   `VERSION` exactly. The workflow stops if the section is missing.
5. Commit the changed files with explicit paths, for example:

   ```sh
   git add VERSION Cargo.lock crates/protocol/Cargo.toml crates/host/Cargo.toml \
     crates/desktop/Cargo.toml web/public/js/version.js packaging/windows/deck-host.rc packaging/windows/deck-host.manifest \
     packaging/windows/installer.nsi CHANGELOG.md
   git commit -m "release: 0.2.0"
   ```

6. Create the tag. It must be `v` followed by `VERSION`:

   ```sh
   git tag v0.2.0
   ```

7. Push the branch and the tag when you are ready: `git push origin main v0.2.0`. The tag must point at
   a commit on `main`, or the workflow stops.
8. The `Release` workflow runs (see the next section). It pauses at the `release` environment until a
   required reviewer approves it. When it finishes, the release is public.
9. Check the release page. It must list exactly these ten files:

   | Asset | Built by |
   |---|---|
   | `DrawerDeck-x86_64.AppImage` | `scripts/build-linux-portable.sh` (Debian 11 container) |
   | `drawerdeck_<version>_amd64.deb` | `scripts/build-linux-portable.sh` |
   | `drawerdeck-<version>-linux-x86_64.tar.gz` | `scripts/build-linux-portable.sh` |
   | `DrawerDeck.exe` | `scripts/build-desktop.sh --windows-only` (mingw cross-build) |
   | `DrawerDeck-Setup.exe` | `scripts/build-desktop.sh --windows-only` (Debian 12 container, NSIS) |
   | `DeckHost-x86_64.AppImage`, `DeckHost-Setup.exe`, `deck-host-<version>-linux-x86_64.tar.gz` | `scripts/sign-release.sh`: copies under the names that 0.1.x looks for |
   | `SHA256SUMS` | `scripts/sign-release.sh` |
   | `SHA256SUMS.sig` | `scripts/sign-release.sh` |

   Download the files into an empty directory and run
   `scripts/verify-release-signature.sh <download-dir> crates/host/src/update_key.pem`.
   It must print `Signature OK` and `Checksums OK`.

Tags with a suffix (for example `v0.2.0-rc1`) are marked as pre-releases. The app's update check
ignores pre-releases, so a suffixed tag is a safe way to test the pipeline on the real release page.

## What the Release workflow does

The workflow is `.github/workflows/release.yml`. It has five jobs:

1. **check-tag**: the tag must equal `v` plus `VERSION`, the tag's commit must be on `main`
   (`git merge-base --is-ancestor` against `origin/main`), `set-version.sh --check` must pass, and
   `crates/host/src/update_key.pem` must hold a real public key. For a tag push it stops on any
   of these. A manual run skips the tag, branch and key checks, because it uses a throwaway key.
2. **linux**: runs `scripts/build-linux-portable.sh --no-smoke`, which builds the AppImage, the `.deb`
   and the tarball in a Debian 11 container.
3. **windows**: runs `scripts/build-desktop.sh --windows-only --no-smoke`, which builds `DrawerDeck.exe`
   and, in a Debian 12 container, `DrawerDeck-Setup.exe`. The container run has a timeout
   (`DECK_INSTALLER_TIMEOUT`, default 600 seconds) and its apt steps are retried up to three times.
4. **sign**: copies three files under their 0.1.x names, writes `SHA256SUMS` over the eight files, signs it with `UPDATE_SIGNING_KEY`, and checks
   the signature against `crates/host/src/update_key.pem`. The job fails if the signature does not
   verify, if the asset set is not exactly the ten names, or if the secret is empty. The key is
   written to a 0600 file under `$RUNNER_TEMP`, never echoed, and shredded when the job ends.
   Only this job reads the secret. On a tag push it runs in the `release` environment, so the secret
   is released only after approval. On a manual run it runs in the `dry-run` environment, which has
   no protection rules and no secrets.
5. **publish**: creates a **draft** release with the notes copied from `CHANGELOG.md`, marked as a
   pre-release when the version has a suffix. It stops if a release for the tag already exists, and
   checks that the draft has ten assets. Only when those checks pass does it publish the release.
   It runs in the `release` environment. It is the only job with `contents: write`. The other jobs
   have read access. Every checkout uses `persist-credentials: false`.

## Environment approval

The `sign` and `publish` jobs of a tag release run in the protected `release` environment. The
environment is what holds the signing secret and what makes a person approve the release.

One-time setup (Settings, Environments, New environment, name it `release`):

- **Required reviewers**: add yourself. The run waits for this approval before `sign` starts.
- **Deployment branches and tags**: choose "Selected branches and tags" and add the tag rule `v*`.
  Nothing else can use the secret.
- **Environment secret**: add `UPDATE_SIGNING_KEY` here, not as a repository secret. Then only the
  release environment can read it.

When a tag run reaches `sign`, GitHub shows "Review pending". Check the run, the tag, and the
`check-tag` log, then approve. Reject the run if anything is unexpected. A manual dry run never waits,
because it does not use the `release` environment.

A manual run (Actions, Release, Run workflow) does jobs 1 to 4 with a throwaway key, uploads the
result as the `dry-run-signed` artifact, and publishes nothing. Use it after changing any build or
release script. The same rehearsal runs locally with `scripts/release-dry-run.sh`.

The CI workflow (`.github/workflows/ci.yml`) runs on every push and pull request: the version
check, `cargo fmt`, `cargo clippy -D warnings`, `cargo test`, the Windows GNU target check, and
the web client's Node tests (Node 22). The browser check (`scripts/verify-web.sh`) is heavy and
runs only when started by hand from the Actions tab.

## Secrets

Store it as an environment secret of `release` (Settings, Environments, release, Environment secrets).
Nothing secret is written to the repository, and the workflow never prints it.

| Secret | What it is | How to make it |
|---|---|---|
| `UPDATE_SIGNING_KEY` | ECDSA P-256 private key, PEM text. Signs `SHA256SUMS`. The release refuses to publish without it. Lives only in the `release` environment and in the owner's password manager. | `scripts/gen-update-key.sh --out ~/secure/deck-update-key.pem`, then paste the whole private key file. |

Losing the private key means the app can no longer trust new releases. Keep an offline copy in the
password manager, and keep the local file outside the repository.

### Key rotation

The app embeds one public key, and it accepts an update only if the signature checks against that key.
So a release signed with a new key is refused by every app that has the old key. Rotation therefore
takes two releases:

1. Generate the new key pair outside the repository. Cut a release that puts the new public key in
   `crates/host/src/update_key.pem`, signed with the **old** private key (still the current
   `UPDATE_SIGNING_KEY` secret). Installed apps accept it and then trust the new key.
2. Once that release is public, replace the `UPDATE_SIGNING_KEY` secret in the `release` environment with
   the new private key. Later releases are signed with it. Destroy the old private key after the
   transition release is verified.

Limit to know before step 1: the sign job checks the signature against the public key embedded in the
repository. On that transition run it sees the new key, so the check fails with the old signature. Cut
that one release by hand: sign with the old key using `scripts/sign-release.sh`, check with
`scripts/verify-release-signature.sh` against the old public key, then upload the files to the draft
release. Fixing this in the workflow (a one-off input for the previous public key) is a known follow-up.

If the private key is compromised, do the same transition as early as possible, and tell users to
download the new release from the release page.

## Roll back a bad release

The update check offers only a version that is newer than the one running, and it reads the
newest published release. Users cannot be pushed back to an older version by the app.

1. Stop the spread first: on the release page, edit the release and tick "Set as a pre-release",
   or delete it. The update check then falls back to the previous published release.
2. Delete the tag if it must not exist: `git push --delete origin v0.3.1` and `git tag -d v0.3.1`.
3. Fix the problem and ship a higher version, for example `0.3.2`. Do not reuse the same version
   number, because the app compares versions and would not offer a rebuilt file with the same number.
4. If a user already installed the bad build, the fixed release is what they receive on their next
   check. Versions never move backwards in the update check.

## What the in-app update check looks at

The code is in `crates/host/src/update.rs` and `crates/host/src/update/`. In short:

- It asks the GitHub Releases API for the latest release of the repository the app was built from
  (`Caneroma/DrawerDeck` unless `DRAWERDECK_UPDATE_REPO` was set at build time). GitHub's "latest" excludes
  drafts and pre-releases.
- It reads the version from the tag, compares it with the running version, and ignores anything that
  is not newer.
- It picks the asset for the running platform and downloads `SHA256SUMS` and `SHA256SUMS.sig`.
- It verifies the signature over `SHA256SUMS` with the public key embedded in the app. The app
  accepts DER or raw r||s signatures. A missing or placeholder key fails closed.
- It downloads the asset with a size cap, hashes it, and compares the hash with the signed list.
  A mismatch discards the download.
- It checks at most once a day unless the user asks, and it never installs without a click.

## Repository visibility

The repository is public, so the in-app check and the release downloads work for anonymous users. If
the repository is ever made private again, GitHub stops serving release downloads and Releases API reads
to anonymous clients, and the in-app check shows that it could not check for updates. This pipeline does
not change repository visibility.

## Action versions

Every `uses:` line is pinned to a full commit SHA with the tag in a comment, for example
`actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4.4.0`. A moved or re-pointed tag cannot
change what runs. Only official actions are used. `.github/dependabot.yml` checks the `github-actions`
ecosystem weekly and proposes newer pins, which update the SHA and the comment together. Review each pin
change like any other code change. Check that no `uses:` line lacks a 40-character SHA with:

```sh
grep -n 'uses:' .github/workflows/*.yml | grep -vE '@[0-9a-f]{40} # v'
```

The command must print nothing.

The `cargo` ecosystem is listed in Dependabot with `open-pull-requests-limit: 0`. Version updates for
Rust crates are off on purpose, because dependencies are frozen. Security updates still open pull
requests. Turn on Dependabot security updates in the repository settings for these to work.

## Dependency audit

The CI workflow has an `audit` job. It installs `cargo-audit` at a pinned version
(`cargo install --locked cargo-audit --version 0.23.0`) and runs `cargo audit --file Cargo.lock`. It fails
when the lockfile has a known vulnerability from the RustSec advisory database. It is advisory: it is not
meant as a required check on `main`, but a red run must be read before a release. When you bump
`cargo-audit`, change the version in `ci.yml` and here together. Dependabot security alerts cover
advisories published after a lockfile was last checked.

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
