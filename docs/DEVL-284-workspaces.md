# Run Check Document Completeness in a private workspace

The signed containment artifact selects this mode for both verified adapters.

```json
{"format":"devlish-containment-profile","format_version":1,"mode":"check-document-completeness-v1"}
```

Use the reviewed program, policy and limits in the [DEVL-283 mapping](DEVL-283-skill-mapping.md).
The operator must verify the complete release. This mode alone does not certify a catalog revision.
The signed permissions must list read_file, write_file and respond. Set maximum counts of 2, 2 and 1 respectively.
Set the total to 12 or less and the instruction limit to 100,000 or less. Lower limits can stop a run.
The signed catalog and policy must also permit each operation. The runtime rejects raw replay evidence for this mode.

## Supply the inputs

Use the existing authenticated POST /v1/run or run-verified command. Supply an input object with exactly two keys.
Set requirements.json and inventory.json to the corresponding JSON objects from one fixture in
crates/devlish_core/tests/fixtures/completeness. Use a new session ID and a fresh protected log.
The HTTP limit is 65,536 bytes for the entire request. The input object has a 65,536 byte limit.
Each serialized input has a 49,152 byte limit. Use the service for private data. CLI arguments can appear in process listings.

The session validates both files before dispatch. It binds the envelope digest to the start record.
The program receives an empty argument object. It must read the files through policy checks.
The private host recognizes only /workspace/requirements.json and /workspace/inventory.json for reads.
It accepts one write each to /workspace/summary.json and /workspace/report.html, up to 524,288 bytes each.
The host never resolves a filesystem path. Other file operations have no signed permission.
A private adapter replaces NativeHost for these sessions so no credentials or native filesystem adapters are available.
Existing in-process releases keep their original behavior. Do not configure them for this skill.

## Check the result

Read outputs only from a complete success response. Expect summary.json and report.html together.
For each file, encode content as UTF-8 and verify bytes and sha256 before use. Preserve whitespace.
Treat HTML as untrusted data. The contract checks citations and consistency. It does not sanitize HTML.
The service suppresses intermediate responses. It checks for denied and failed effects, a completed run,
a synced terminal record, valid schemas and agreement between the inputs, summary and report.
A successful VM log alone does not prove delivery or successful output validation.

## Recovery and retention

Each run owns its four slots in memory. Return, error or process exit releases them. There is no directory
to recover, no shared cache and no retained output to fetch. Protect swap and crash dumps at the host.
After an interruption, discard incomplete responses. Inspect the protected policy log before starting a new session.
A missing outcome leaves the effect uncertain. Never retry automatically or delete a log to reuse a session ID.
Keep the operator's existing audit retention policy. Each effect has a decision and each dispatched operation
has an outcome if recording completes. Records use digests and omit file contents.

This reuses the existing verified artifact snapshots, digest checks, exclusive log creation and admission guard.
No general protected executor or filesystem sandbox is assumed. The remaining DEVL-224 host protections
and DEVL-252 agent profiles have separate scope. DEVL-285 and DEVL-286 cover result presentation and release binding.
The signed integration tests use source lines from the pinned Polaris revision. They verify the three source digests before compilation.
