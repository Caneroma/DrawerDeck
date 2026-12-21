# Security policy

## Reporting a vulnerability

Please report security problems privately. Do not open a public issue or pull request for them.

1. Go to the repository's **Security** tab and choose **Report a vulnerability**. This uses GitHub
   private vulnerability reporting.
2. Describe what you found, how to reproduce it, and what an attacker could do with it.
   Include the version (or commit) and the platform.

The maintainer answers in the same private thread. If the report is valid, the fix is prepared
in private and shipped in a release, and the advisory names you unless you ask not to be named.

Please give the maintainer a reasonable time to ship a fix before you tell anyone else.

## Supported versions

Only the latest published release gets security fixes. Older releases are not patched; install
the latest one. The app's built-in update check offers the newest release.

## What is in scope

- The PC app: `deck-host` (the host and its pairing, the TLS WebSocket server, macros, input
  injection, and power actions) and the `deck-desktop` window.
- The browser client that the PC serves to phones and tablets (`web/`), including pairing with the
  browser device key.
- The update mechanism: the update check, the downloads, and the signature check on `SHA256SUMS`.
- The release pipeline: the workflows in `.github/`, the signing scripts in `scripts/`, and the
  published release files.

Out of scope: problems in third-party software that the app uses (report those to the upstream
project), and issues that need a device that is already unlocked and paired to the attacker's
control unless the app makes that easier than it should.

## Keys

The update signing public key is committed in `crates/host/src/update_key.pem`. Its private key is
never in the repository. If you think the private key leaked, report it through the same channel.
