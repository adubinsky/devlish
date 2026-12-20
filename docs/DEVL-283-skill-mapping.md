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
- Bind the input schemas for requirements.json and inventory.json and output schemas for summary.json and report.html to the contract. Keep individual fixture contents outside program identity. The ordinary application check inspects schema structure. The skill check below also validates the supplied payloads. The [input](skill-contract/input.schema.json) and [output](skill-contract/output.schema.json) schemas describe objects keyed by file name under /workspace. The host must enforce the file allowlist separately.

## Compatibility and review

Keep the example beside its schemas. Only the workflow section maps to workflow.toml. No public route is implied. The limits in the source inventory document the author’s requested budget. The operator supplies the effective limits. The release digest stays null until an authorized manifest exists. The listed artifact IDs describe the fixed roles checked by the installer. Additional build evidence and source closure still belong in the signed manifest.

| Change | Required action |
| --- | --- |
| New stage, structure, sites or evidence | Revalidate inputs and record a new invocation. Keep program identity unchanged. |
| Different entry bytes or dependency closure | Rebuild and bind the new program. |
| Changed schema, file access or workflow declaration | Review compatibility and bind the revised contract. Increment the contract version for incompatible changes. |
| Changed operator policy or limits | Recheck authorization and budget bindings even if the program is unchanged. |

The schemas describe synthetic, pre-extracted evidence. Unknown structure on a conditional rule can produce a null required flag only with not-reviewed status. An applicable requirement with unknown evidence keeps required set to true and status set to not-reviewed. The skill check rejects duplicate rule IDs and checks that every inventory target belongs to the declared portfolio or sites. A schema check alone does not authorize a run.

## Reproduce the static review

Run from the Devlish checkout. The source directory must contain the four unmodified catalog files from the commit above. The three synthetic examples under `tests/fixtures/completeness` preserve the inputs and retained outputs from DEVL-273. No user code is dispatched.

```sh
cargo build --locked --manifest-path crates/devlish_core/Cargo.toml
sample=crates/devlish_core/tests/fixtures/completeness/changed
crates/devlish_core/target/debug/devlish-core check \
  --skill-contract docs/skill-contract \
  --source ../polaris/skills/check-document-completeness \
  --inputs "$sample" --outputs "$sample"
```

Repeat with `baseline` and `known-structure`. Each check prints the same program, contract and revision fingerprints. The program covers entry bytes and the dependency list. The contract covers the workflow, workspace declarations and both schemas. The revision combines both with the pinned catalog, source commit, policy, limits and operator references. The catalog fingerprint covers the serialized Polaris record. The file digest separately checks the exact bytes of skill.json.

The checker supports this reviewed revision only. Its reference mapping and schemas ship with the checker. A different revision needs review before updating these references. Omit `--source` to check declarations without claiming source verification. Omit `--outputs` to check proposed inputs alone. The JSON result distinguishes each check performed. The checker reads only named files, never resolves remote schemas, never writes reports and never creates a release.

The summary must preserve the rule and target order, applicability, citations and original evidence records. The report comparison parses table markup without rendering it and checks row values and evidence citations. It does not sanitize HTML for publication. A failed check exits with a field or file diagnostic. For example, an unsupported review state identifies `/inventory.json/evidence/0/review_state`.
