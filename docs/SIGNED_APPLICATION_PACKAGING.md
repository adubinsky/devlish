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
