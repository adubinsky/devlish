# Devlish Documentation

Read the [design charter](DESIGN_CHARTER.md) before proposing a language change. See the [upgrade guide](UPGRADING.md) for the vocabulary changes and release checks.

Last updated: 2026-10-26
Status: Current documentation index.

## Current build order

1. **Application server.** [DEVL-280](https://dealstar.atlassian.net/browse/DEVL-280). `docs/WORKFLOW_APPLICATION_PLAN.md` is the active plan. `docs/WORKFLOW_APPLICATION_CONTRACT.md` is the current framework contract and capability audit. Prove it on the existing `dvl_server` application.
2. **Python-parity standard library.** [DEVL-130](https://dealstar.atlassian.net/browse/DEVL-130). `docs/PYTHON_STDLIB_PARITY_PLAN.md` starts after that server is working. The server needs this library.
3. **Security re-review and fixes.** `docs/SECURITY_BACKLOG.md` follows the standard library.

Paused until the application server is working: `dvl_workflow` (portfolio skills and the numbered example programs `00_chat` through `07_harness_echo`). There is no separate `dvl_examples` tree; those numbered programs are the example queue. Do not pull the next skill or example ahead of the server.

`docs/DEVLISH_2_0_PLAN.md` is removed. It targeted the old `codex/devlish-2-0-foundation` path, including Ruby and JavaScript emitters. The current path is the Rust compiler and shared bytecode VM in `docs/NATIVE_COMPILATION_PLAN.md`.

Use these as the current source of truth:
- `docs/LANGUAGE_REFERENCE.md` - practical authoring guide
- `docs/NATIVE_COMPILATION_PLAN.md` - compiler and VM roadmap (complete: Devlish is 100% Rust)
- `docs/BYTECODE_WASM_FIRST_DELIVERABLES.md` - WASM integration status
- `docs/course/README.md` - dedicated beginner lesson tree
- `docs/BEGINNER_COURSE.md` - beginner-first course plan

Architecture (spec; not all implemented):
- `docs/SERVER_HARNESS_ARCHITECTURE.md` - server-first harness (Rails-like local/remote, WASM views)
- `docs/CAPABILITY_PACKAGES.md` - gem/crate-like capability packages and lockfile admission

Reference:
- `docs/INDEPENDENT_AUDIT_VERIFIER.md` - offline signature and signed-receipt verification, assurance limits
- `docs/LANGUAGE_GRAMMAR.ebnf` - parser-faithful grammar
- `docs/RESERVED_WORDS_CURRENT.md` - historical Ruby vocabulary and current Rust contextual syntax guidance
- `docs/STANDARD_LIBRARY_CURRENT.md` - language-layer and standard-library split
- [Application](APPLICATION.md) - prompt, file/server modes, governed harness runs and restricted authoring
- [Effect policy](EFFECT_POLICY.md) - host-effect decisions and recording
- [Compliance reports](COMPLIANCE_REPORTS.md) - integrity, policy and offline replay reports
- [Policy provenance](POLICY_PROVENANCE.md) - implemented checks and remaining trust-chain work
- [JEV provider](JEV_PROVIDER.md) - typed document batches through verified model routes
- [Execution boundary](EXECUTION_BOUNDARY.md) - contributor enforcement and limits
- [Audit/harness CI](AUDIT_HARNESS_CI.md) - test scope and assurance limits
- [Exact external JSON keys](EXTERNAL_JSON_KEYS.md) - field casing and string escapes
- [HTTP service](SERVE_QUICKSTART.md) - compatibility endpoint guide
- [External-tool qualification](TOOL_LAUNCH_QUALIFICATION.md) - test-only launch primitives and outstanding production gates
- [Linux deployment candidate](../deploy/linux/README.md) - unqualified service recipe and acceptance checks

Archived:
- `docs/DOCUMENTATION.old.md`
- `docs/RESERVED_WORDS.old.md`
- `README.old.md`
