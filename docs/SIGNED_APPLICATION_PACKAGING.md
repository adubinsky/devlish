# Install a signed Devlish application

A deployment has three participants. The publisher assembles the release, the release authority signs the manifest, and the Mini's operator installs the approved bytes. Once installed, a user starts the application by name. On Polaris, the command is `polaris serve`.

## Build and approve

Compile the workflow and policy with the runtime identified in the release. Build a directory with three entries:

```text
manifest.json
signature.json
artifacts/
```

Use the v1 Devlish release manifest. The signed `workflow` field is the installed command name (lowercase ASCII, starting with a letter; digits and hyphens allowed). Files under `artifacts/` use their manifest IDs as filenames. The exact IDs `runtime`, `program`, `policy`, `permissions`, `tool-catalog`, and `containment` select the corresponding signed roles. Include the compiler, source closure, applicable assets and build evidence in the manifest. Runtime and compiler may be the same executable, each bound under its own role. Release manifests requiring authenticated builder statements must provide them. Preserve compiler source paths when reproducing compiled JSON.

Sign the exact manifest bytes with the operator-authorized Ed25519 release key using the domain-separated `release-manifest` signing input. Store the detached signature envelope in `signature.json`. The [verification reference](INDEPENDENT_AUDIT_VERIFIER.md#signature-and-trust-format) specifies the bytes, envelope and trust formats. A local passphrase-protected signer can sign the input with `openssl pkeyutl -sign -rawin -inkey PRIVATE_KEY -in SIGNING_INPUT -out SIGNATURE`. The key stays with the release authority. No credentials belong in a package.

Once the authority returns the signed envelope, assemble a distributable directory from the prepared artifact files:

```sh
devlish-core pack-application "$ARTIFACTS" --manifest manifest.json --signature signature.json --output "$BUNDLE"
```

## Sign and package with macOS Keychain

On the publisher Mac, build the CLI with the Swift bridge using Xcode command
line tools and Rust. The signing Mac needs a Secure Enclave and an unlocked
graphical session. Receiving machines use the ordinary installer.

```sh
make macos-publisher
publisher=crates/devlish_core/target/publisher/devlish-core
service=org.example.releases
key_id=example-1
"$publisher" keychain enroll "$service" "$key_id"
```

Choose a stable service and key ID. To reuse a deployed identity, use its
existing service and ID and skip enrollment. Enrollment displays a native
confirmation before creating a key. Repeating it returns the existing public
entry. The operator independently verifies this entry before adding it to
the keys in trust.json and authorizing its ID in requirements.json. Protect
these operator files separately from the candidate application.

Keychain holds a sealed Ed25519 seed. The Secure Enclave protects the P-256
key that unlocks it after user authentication. CryptoKit briefly holds the
unsealed signing key in process memory. Plan for a separately authorized
replacement key if this Mac is lost. Signing never creates a missing key.

From the directory containing the prepared artifacts and v1 manifest, use
the operator's trusted files to check the candidate and then sign it.

```sh
"$publisher" pack-application artifacts --manifest manifest.json \
  --keychain "$service" "$key_id" --trust "$DEPLOYMENT/trust.json" \
  --requirements "$DEPLOYMENT/requirements.json" --check

"$publisher" pack-application artifacts --manifest manifest.json \
  --keychain "$service" "$key_id" --trust "$DEPLOYMENT/trust.json" \
  --requirements "$DEPLOYMENT/requirements.json" --output "$BUNDLE"
```

The check reads the Keychain entry and matches the public key. macOS may
prompt for Keychain access. Review the release, permissions, sequence and
manifest digest before choosing **Sign release** and authenticating on the Mac.
The CLI signs the exact manifest bytes and verifies the resulting envelope,
artifacts and required build evidence before packaging. Use a new output
directory. Cancellation leaves the deployment untouched. The operator still
controls installation, revocation data and the durable rollback floor.

## Authorize routine publishing on a Mac

Use the operator key for installations, runtime upgrades, publisher changes and
changes to permissions or policy. Keep its user presence requirement. A separate
routine key can sign a new skill program and its source and build evidence, or
renew the same artifacts. Each release still needs a new sequence and must
match the current operator requirements, including the approved source commit.
Polaris task approval remains separate.

Before you change trust, check that the installed bootstrap, runtime, and offline
verifier all support the routine field. Older versions reject it and can stop
the service on restart. Complete the approved software upgrade first. Preserve
the admission floor, workflow records, credentials and logs. Do not replace
the installed command during a bundle update.

Use an operator-controlled publisher binary from a stable installation path.
Keep its build unchanged between releases. Preview the grant with the current
operator-signed deployment.

```sh
service=org.example.routine
"$publisher" keychain enroll-routine "$service" "$DEPLOYMENT" --check
```

Check the baseline, publisher digest, policy and expiry. To enroll, omit
`--check` and confirm the Mac prompt. The output is a public trust entry.
Verify the entry independently. Add the complete entry to the operator trust
keys and its ID to the authorized release keys. Retain the operator key.
Enrollment does not change either file. Protect the files from publisher and
candidate writes. Never register the routine public key as an unrestricted key.

Use the same signing command for each eligible publication or renewal.

```sh
"$publisher" pack-application "$ARTIFACTS" --manifest manifest.json \
  --keychain "$service" @routine --trust "$DEPLOYMENT/trust.json" \
  --requirements "$DEPLOYMENT/requirements.json" --output "$BUNDLE"
```

The Mac must be unlocked. The publisher selects one matching key. It stops if
the selection is ambiguous, the publisher changed, or access requires a prompt.
It never switches to the operator key automatically. Keep the signed bundle
and signing log. Install with the normal verified update procedure.

The account ID binds the authority ID and public key digest, the baseline
manifest, publisher digest, sequence floor, control digest and revocation
deadline. Both publisher and verifier check the artifact inventory, runtime,
compiler, tools, verifier, permissions, containment and policy. The destination
also checks the current release requirements and durable admission floor.
The publisher checks its own executable digest locally. This does not attest
to the identity of a remote process.

Revoke the routine entry before replacing its publisher or changing the
approved controls. Revocation of the authority or baseline also stops routine
admission. Plan the replacement release before revocation. A routine signature
cannot extend the approved revocation window. To change that window, get a
fresh operator decision and authorize a new grant from an operator-signed release.

## Provision at first launch

A platform-authenticated app may include a trusted operator directory with
`trust.json` and `requirements.json` alongside its release. Verify the app's
publisher before accepting those files. Pass the directory explicitly from
the launcher. Never use a directory selected by the downloaded workflow.

```sh
devlish-core install-application "$BUNDLE" --deployment "$DEPLOYMENT" --provision-from "$OPERATOR"
"$DEPLOYMENT/devlish-commands/polaris" serve --port 17421
```

The destination parent must exist and be under operator control. For a new
destination, the installer verifies the bundle, creates private admission
state and generates a random local credential. Repeating the command preserves
the credential and admission floor. Existing deployments require the same
bootstrap bytes and trust file. Updates may advance the approved commit,
sequence and revocation window while retaining prior revocations. A change
to mandatory controls or signer policy requires separate operator review.
After interruption retry with the same package. Missing state in an existing
deployment requires recovery. The optional port is loopback only.

## Install

Provision a private, operator-owned directory per application, with independently trusted `trust.json`, `requirements.json`, and an admission state. Specify the expected repository, commit, environment, platform, application name, policy identity, authorized signers, revocation window and sequence floor. The application directory and its ancestors are under operator control. Use a trusted Devlish bootstrap containing the install command.

```sh
devlish-audit init-admission "$DEPLOYMENT/admission.json" --requirements "$DEPLOYMENT/requirements.json"
devlish-core install-application "$BUNDLE" --deployment "$DEPLOYMENT"
"$DEPLOYMENT/devlish-commands/polaris" serve
```

Initialize admission once. For service mode, provision a 64-hex `DEVLISH_SERVE_TOKEN` in `$DEPLOYMENT/credentials/` with mode 0600 before starting. The API listens on loopback port 7421. Its logs and workflow state live in `logs/` and `workflows/` under the deployment directory. Place `devlish-commands` on the user's PATH if desired. Named programs also accept `--input JSON` for a single recorded invocation.

The installer verifies the release against the host's target and current time, snapshots up to 128 artifacts with a total limit of 256 MiB, rejects unexpected files and linked artifact paths, and stages verified bytes within the installation filesystem. A digest identifies each immutable release directory. Publishing a synced pointer selects the current version. The command rechecks the package, expected profile and rollback floor and invokes the fixed signed runtime with an explicit credential source and private logs. Session admission verifies the runtime and retains workflow and policy bytes. Existing policy logs bind execution to the manifest digest; the manifest binds the digest to the command name and release ID.

## Update and recover

Update the external requirements when approving a new source revision. Use the same trusted bootstrap to install the next signed bundle:

```sh
devlish-core install-application "$NEXT_BUNDLE" --deployment "$DEPLOYMENT" --update
```

An existing command collision fails unless the operator requests an update and the installed bootstrap matches. Restart the service to open the new version. Existing workflow runs remain pinned to their original manifest. If installation stops after the admission floor advances, retry that same release with `--update`. Preserve the original state and logs. Loss or corruption of admission state requires operator recovery. To restore older behavior, issue a newly approved release at a higher sequence.

Supported targets are Apple Silicon and Intel macOS, and x86-64 GNU/Linux. The application directory, bootstrap, host clock, trust distribution, revocation data and signing key custody are operator responsibilities. Process isolation from the same OS user or a hostile administrator requires a separately protected service account or host. Build evidence recorded locally does not establish independent builder provenance.
