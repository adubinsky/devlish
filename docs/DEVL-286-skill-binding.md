# Verify a catalog revision before dispatch

The first endpoint serves Check Document Completeness revision 1. The operator
controls the dedicated loopback address, credential, profile, trust and admission
state. The service is inside the trusted Mac host boundary. A remote client
cannot choose these settings. The HTTP reply is a projection of local admission,
not a portable signature or a claim of remote attestation.

## Build and install

1. Use the [reviewed mapping](DEVL-283-skill-mapping.md). Check the source and
   both schemas with the static checker. Use the exact repository, commit and
   workflow ID from the mapping. Keep the [workspace controls](DEVL-284-workspaces.md).
2. Build one source closure with the following JSON fields. Use compact UTF-8
   JSON, sorted keys at every level and no trailing newline. Hash the original
   file bytes with SHA-256 and use lowercase hex.

| Field | Value |
| --- | --- |
| format | devlish-skill-source-v1 |
| mapping_sha256 | Digest of docs/skill-contract/check-document-completeness.json |
| input_sha256 | Digest of docs/skill-contract/input.schema.json |
| output_sha256 | Digest of docs/skill-contract/output.schema.json |
| files_sha256 | The source.files_sha256 object from the mapping |
| catalog_sha256 | The catalog.file_sha256 string from the mapping |

The closure digest for this revision is
`e05dcfb653bfacef91e09cfc5d9a863fe276aef38047b80f7f5cb368b882a2bc`.
The mapping also pins the workspace, file names, operator limits and source
dependencies. A new revision requires a new review and binding.

3. Configure operator build requirements. Supply signed toolchain and policy
   build statements for the same closure. Include all compiled subjects and the
   compiler link. The builder key must differ from the release key. The
   verifier authenticates the statements. It cannot prove how the builder ran.
4. Use [signed installation](SIGNED_APPLICATION_PACKAGING.md) to admit the exact
   release before startup. The service checks the sequence and manifest under
   the admission lock. A lookup cannot advance the installation record.

## Verify and run

An authenticated GET to /v1/skill-binding returns the reviewed ID, revision,
fingerprint, file digests, closure digest, release digest and earliest expiry.
It returns no usable binding if the service cannot verify those inputs.
No customer files or credentials appear in the reply.

Send expected_skill_fingerprint and expected_release_sha256 with the existing
POST /v1/run request. The service admits the session again. A missing or
changed pin stops the request before the session log or workspace is created.
Existing non-skill workflows retain their protocol.

## Test

Run the verified_run tests with the locked core manifest. For the optional
cross-repository test, build the Polaris web UI and install Chrome and
Playwright. Set POLARIS_TEST_ROOT to the reviewed Polaris checkout. Run
`cargo test --locked --manifest-path crates/devlish_core/Cargo.toml --test verified_run skill_binding_polaris_integration -- --ignored --nocapture`.
The test uses synthetic keys, a private loopback service and an in-memory
catalog. It does not use the live service. DEVL-287 covers installation on
the Mini. DEVL-280 covers named routing.
