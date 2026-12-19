# Check Document Completeness · contract mapping

Polaris skill `check-document-completeness`, revision 1, is stored under `skills/check-document-completeness/` in `adubinsky/polaris` at `a30aef938c502da6f77ed6135146ccac9b7789df`. The approved plan pins catalog fingerprint `0e8a8ff1c2667f4b020067ab602007102f7ea8470d274234402fa72aa0f4422d`. The [version 1 example](skill-contract/check-document-completeness.json) describes a static mapping. The following source digests were checked against Git objects without running the skill.

| Source | SHA-256 |
| --- | --- |
| `app.dvl` | `76d8a7aaf1cba729df13e3d7122d0fa873d7a8dacc50ce6173b90a0e679f3166` |
| `policy.dvl` | `ab53df43fb8f37c50be434a3ea8a5742619d860239b51a46aed19ce16c46b3da` |
| `limits.json` | `eae424a62c02ddee32f9db23cb24257d7c70612a1e4e0b38b498e74589864892` |

## Binding boundaries

- [Convention 1](WORKFLOW_APPLICATION_CONTRACT.md) uses the skill ID as the workflow directory and workflow.toml ID. The catalog contains app.dvl. A mapping must declare its entry and schema paths explicitly. The catalog directory alone lacks the convention metadata that the static checker requires.
- Treat the program as source for the compiled program role. Keep operator policy and limits authoritative. The catalog policy may only narrow the operator policy. The limits file cannot authorize a higher effect budget.
- [Signed packaging](SIGNED_APPLICATION_PACKAGING.md) binds the compiled program, policy, runtime, permissions, tool catalog, containment and build inputs through a separately authorized release manifest. A catalog fingerprint identifies a revision and gives no permission to dispatch it.
- Bind the input schemas for requirements.json and inventory.json and output schemas for summary.json and report.html to the contract. Keep individual fixture contents outside program identity. The existing checker inspects schema structure only. The [input](skill-contract/input.schema.json) and [output](skill-contract/output.schema.json) schemas describe objects keyed by file name under /workspace. The host must enforce the file allowlist separately.

## Compatibility and review

Keep the example beside its schemas. Only the workflow section maps to workflow.toml. No public route is implied. The limits in the source inventory document the author’s requested budget. The operator supplies the effective limits. The release digest stays null until an authorized manifest exists. The listed artifact IDs describe the fixed roles checked by the installer. Additional build evidence and source closure still belong in the signed manifest.

| Change | Required action |
| --- | --- |
| New stage, structure, sites or evidence | Revalidate inputs and record a new invocation. Keep program identity unchanged. |
| Different entry bytes or dependency closure | Rebuild and bind the new program. |
| Changed schema, file access or workflow declaration | Review compatibility and bind the revised contract. Increment the contract version for incompatible changes. |
| Changed operator policy or limits | Recheck authorization and budget bindings even if the program is unchanged. |

The schemas describe synthetic, pre-extracted evidence. Unknown structure on a conditional rule can produce a null required flag only with not-reviewed status. An applicable requirement with unknown evidence keeps required set to true and status set to not-reviewed. Require unique rule IDs and check cross-file target membership separately. The existing static checker cannot enforce those relationships or validate payloads. A schema check alone does not authorize a run.
