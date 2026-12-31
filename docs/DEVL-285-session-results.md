# Match a verified session to a Polaris request

Use the existing authenticated POST /v1/run endpoint. Include expected_release_sha256
with the lowercase SHA-256 digest of the signed release manifest. Admission still
uses the operator profile. A mismatched pin returns 412 before dispatch. Omitting
the field preserves the earlier protocol. A null or malformed pin returns 400.

For a successful pinned request, read record.version 1. Compare session_id,
release_sha256, request_input_sha256 and outcome with the request and response.
Hash the exact UTF-8 JSON input value for request_input_sha256. The input_sha256
field uses the parsed JSON encoding from the log start record. The policy_sha256
field identifies the compiled policy. The terminal_sha256 field identifies the
synced final log entry. The effect_attempts field counts recorded decisions,
including denied attempts. Missing resource measurements remain unknown.

For the [private workspace](DEVL-284-workspaces.md), check the returned pair
against output_sha256 and the individual byte counts. These digests identify the
validated output bytes after the VM finishes. They are separate from the terminal
record digest. Keep file contents inside the authorized adapter. A session record
does not verify execution origin or supply a DEVL-225 independent signature.

The adapter must persist the projection with its original request before reporting
success. Look up an existing request after a lost reply. If the adapter has no
complete retained result, report an unresolved outcome. Never resend an uncertain
effect automatically. The log alone cannot recover the private files. This change
adds no replay service, signing authority, release installation or deployment.
