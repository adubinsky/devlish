# Operate Check Document Completeness on the Mini

The checklist has its own deployment, service, client grant and admission record. Keep Jira Review on port 7421.
The checklist listens on loopback port 17427. The LaunchAgent is io.dealstar.polaris-checklist.
Use the operator's Library/Application Support/Devlish directory. The checklist uses Deployments/checklist-287,
Authority/checklist-287 and Operators/checklist-287. Restrict these directories to the operator.

## Verify service and evidence

1. Check the installed manifest digest against the current pointer and the admission record.
2. Use the protected credential for GET /v1/skill-binding on loopback. Keep the credential out of browsers, arguments and logs.
3. Compare the release, closure, fingerprint, file digests, revision and expiry with the approved [binding](DEVL-286-skill-binding.md).
4. Use the client credential with the Polaris machine API on loopback port 5174. Only this checklist has discovery and run grants.
5. Read the previous request with GET /api/v1/skills/check-document-completeness/runs?requestId=devl287-baseline-v1.
6. Compare the session and artifact digests with the protected execution log and both baseline files.
7. For a new check, supply a unique request ID and the reviewed synthetic inputs. Check the count before and after.
8. If delivery fails, retrieve the original request. Do not retry an uncertain operation with a new ID.

## Renew or replace

1. Before the earliest expiry, obtain current revocations and trusted operator requirements. Check both build statements and the release.
2. Preserve the admission floor, revocations, logs, credentials, service configuration and Polaris database. Use a consistent database backup.
3. Check the source mapping and limits. Build the locked runtime and compiler in a clean checkout.
4. Compile app.dvl and policy.dvl from the reviewed source directory. Use relative file names.
5. Recompute the closure. Check both subject sets against the independently reviewed build outputs.
6. Keep builder.json, requirements.json and artifacts in a private staging directory. Keep the release and builder keys separate.
7. For each build kind, store the four reviewed input records as KIND-NAME.json. Use toolchain or policy for KIND.
   Use build_definition, dependencies, builder_image and options for NAME. Pin the digests in the operator requirements.
8. Use the macOS publisher build of devlish-core. The command keychain enroll-checklist-builder returns the builder's public entry.
   Verify the key against operator records. Stop if the enrolled key differs.
9. Use keychain attest-checklist STAGING KIND for each build kind. Save each output as a build-attestation artifact.
   Check the displayed subjects before signing. These records authenticate local claims. They do not prove independent CI execution.
10. Issue a new sequence above the floor. Obtain separate Mac authorization for the release through [signed installation](SIGNED_APPLICATION_PACKAGING.md).
11. Check the package in isolation. Use the installed bootstrap with install-application BUNDLE --deployment DIRECTORY --update.
12. Update the private Polaris binding and restart the checklist and Polaris UI agents. Repeat the evidence checks.

## Recover or roll back

If trust fails, stop dispatch. Compare the approved key identities, build pins, revocations and expiration dates.
If the release differs, check the installed pointer, admission record and Polaris binding. Correct the binding only after independent verification.
If the release expired, request an authorized renewal. Never change the clock or extend signed dates locally.
If the floor advanced during an interrupted installation, retry the same signed bundle.
For rollback, obtain a newly authorized higher sequence with the previously approved behavior. Never restore an older admission floor.
If admission state is missing or damaged, isolate the service and request operator recovery. Preserve all records.
