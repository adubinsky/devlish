# Devlish as the engine for Polaris and Deal Star

Discussion draft · December 11, 2026 · [Polaris planning thread](codex://threads/01a224ef-ea4c-7b43-b757-d7c2bb98955e)

## Decision

Use Polaris to test the [DEVL-280 application framework](WORKFLOW_APPLICATION_PLAN.md). The first deliverable is an approved brief that remains identifiable from selection through review. The second is a single governed planning call that survives a restart. Expand to coding only after those two work. Prove reuse by running the same approval and evidence lifecycle on a document checklist.

Keep the seven stages as ways to navigate the product. They are not seven sequential execution states. An operator can inspect a skill while a run is blocked, and repair can start a new attempt without repeating intake.

## What the pilot proves

Baseline inspected at Devlish `fb3377b` and Polaris `ccf5c2a`. The [workflow](https://github.com/adubinsky/polaris/blob/ccf5c2a/workflows/jira-review/workflow.dvl) already decides which actions are legal. It binds attempts to a base and head, rejects stale attempts, blocks unknown outcomes, and requires a passing test verdict and review of that head. [Polaris tests](https://github.com/adubinsky/polaris/blob/ccf5c2a/tests/jira-review.test.mjs) exercise those rules. It checks submitted references and verdicts. It cannot independently establish who ran a test or who reviewed it.

The [run desk](https://github.com/adubinsky/polaris/blob/ccf5c2a/server/run-desk.mjs#L884-L987) owns draft revisions, Q&A, plan freshness, and approval. Selection flattens spec, criteria, and skill hashes into acceptance text. Review compares the saved text against the spec alone or spec plus criteria. With a nonempty spec and a selected skill, an unchanged brief can therefore be rejected as edited. This is a code-reading finding to reproduce in a regression test. The review event also takes the reviewer's name from the client.

The thread reports that DEVL-281 was tested before its plan was generated. Preserve that chronology. Use it as a historical fixture, leave its pending review alone, and pick a fresh issue to prove prospective approval. Its reported branch commit was unavailable in this checkout.

## Seven stages and acceptance tests

| Stage | What must change | Proof |
| --- | --- | --- |
| Work intake | Polaris imports a person-selected Starport issue, source version, spec, resolved answers and any blocking questions. Devlish accepts a versioned work item with a separate run ID. | Jira changes before approval force refresh. An ordinary comment stays commentary. Two runs on one issue retain distinct history. |
| Skill definition | Give each skill a contract for inputs, outputs, evidence, required effects, limits and tests. Include dependencies and planning instructions in its immutable identity. | A changed import or instruction invalidates the previous selection even if the entry file is unchanged. |
| Discovery and installation | Display available, selected, installed and permitted separately. Resolve installed releases through operator trust and admission. | An uninstalled skill can inform a plan but cannot execute. A revoked or mismatched release is blocked. |
| Execution and authority | A Devlish transition requests work. The host persists that request with the new state. An admitted effectful session performs only authorized work. | Crash before dispatch, after dispatch and before result commit. No duplicate coding attempt. Unknown outcomes require reconciliation. |
| Deal process placement | Polaris maps Jira and repository facts. Deal Star maps tenant, deal, checklist entry and document versions. Both use the same run protocol. | A revised document invalidates prior evidence just as a changed PR head does. No Git fields required for a checklist. |
| Evaluation and release | Bind each criterion to evidence, artifact version, producer and verdict. Derive the reviewer from authenticated context. Keep acceptance separate from merge, deployment or checklist publication. | Missing required evidence, changed artifact, unauthorized reviewer or stale decision fails. A new attempt preserves prior decisions. |
| Observability and repair | Expose a permission-filtered timeline of transitions, pending work, costs, failures, images, Q&A and repair actions. Correlate Starport/Sentry reports with a run and release. | An operator can explain a blocked run and reconcile it after restart without exposing private transcripts or rerunning effects. |

## Delivery order

### 1. Make approval portable

Start with a failing Polaris test for the selected-skill comparison above. Define a versioned JSON contract before proposing syntax. Give each approved brief an immutable identity over source version, spec, material answers, ordered plan, criterion IDs, skill digests, target and base version. Capture the target before final approval or require a separate authorization when it becomes known. Retain the exact approved content alongside its digest. Separate subsequent commentary from scope changes.

Devlish should validate the event and resulting state against the admitted contract, including direct API requests. The host supplies the authenticated actor, role, tenant and trusted time. Devlish rules decide whether that actor may approve this revision. Have the TypeScript UI consume available actions and structured rejection reasons. Keep the current approval UI during migration. Existing runs retain their original evidence and rules.

**Exit test.** Approve a brief with two skills, restart, submit evidence and accept the unchanged result. Alter one criterion, skill, target or base and demonstrate that the old approval cannot authorize it. Repeat via the verified API without the desk.

### 2. Close the gap between decision and action

[Workflow storage](../crates/devlish_core/src/verified_serve/workflow_state.rs) takes a directory-wide lock, checks revision and release, then saves a response-only decision. [Tests](../crates/devlish_core/tests/verified_run.rs#L1712) cover restart, stale events, refusal of other effects and a log without a state commit. Preserve that restriction. Never hold the store lock during a model, network or worker call.

Persist a pending request and next state atomically. Assign a stable operation ID across retries and separate session IDs per attempt. Bind requests to run, revision, approved inputs, release and budget. Dispatch through the existing verified host with a separately admitted, narrowly scoped release. Record the outcome before returning a correlated result event. Deduplicate deliveries. If dispatch may have succeeded, query the recorded operation or ask for reconciliation before retrying. A session log alone cannot prove that state advanced.

Begin with a read-only OpenAI plan proposal against a frozen brief. [Verified routing](../crates/devlish_llm/src/governed.rs#L51) admits OpenRouter and JEV here. The desk's logged-in Codex CLI is outside this path. Add the approved OpenAI route through the existing model effect with bounded structured output and no worker authority. A malformed response remains a failed proposal. Qualify coding separately against the [tool launch gaps](TOOL_LAUNCH_QUALIFICATION.md). Require an isolated workspace, restricted operations, cancellation, time and cost ceilings, and attributable result evidence. Keep coding operator-driven until qualified.

### 3. Prove reuse before scaling

Use one checklist skill, document completeness, against a frozen document set. Replace commit identity with document-set identity and test logs with cited page evidence. Deal Star owns placement and access. Polaris owns engineering policy. Devlish owns common contract validation, transitions, effect accounting, receipts and recovery. A second domain should require no new executable, scheduler, approval store or domain-specific keyword.

Test concurrent runs, overlapping edits, lost responses, revocation and upgrades. Replace the global lock with per-run concurrency control when introducing parallel dispatch. Demonstrate that unrelated runs progress while same-revision writers conflict. Provide a way to finish an old pinned run under still-valid admission or explicitly migrate it with an audited decision. Never silently rebind it to the newest release.

### Parallel track for installation

[Signed installation](SIGNED_APPLICATION_PACKAGING.md) exists. Provisioning trust, requirements, admission state and service credentials remains operator work. Package the bootstrap and application for ordinary Mac installation, use platform publisher verification for distribution and OS credential storage for local pairing. Keep release authorization independent of the downloaded payload. A clean Mac should open the desk, identify publisher and requested capabilities, pair without copying a token, and report actionable recovery steps for an expired credential or rejected upgrade. Test with an in-flight run.

## Language investment

- **Use today** — Records, shape tests, branching, collection helpers, typed errors and modules can express the first rules. Keep Jira, PRs, documents and approval semantics in application programs.
- **Build in the server first** — Enforce versioned request, response, event and state contracts. Bind routes to admitted workflows, narrow policy per feature, and derive clients from the same contracts. Verify the DEVL-281 checker branch before duplicating it.
- **Prioritize within DEVL-130** — Deterministic record encoding, nested validation with field paths, schema-aware comparisons, timestamps and durations. Keep cryptographic trust and credentials in the host. Add helpers only where the two applications show repeated work.
- **Discuss after both pilots** — Named record types, exhaustive event handling and scoped reusable functions if manual shape checks and flat callback bindings remain a recurring source of defects. Any agreed syntax change needs parser, VM, reference, grammar and conformance tests together.

## Documentation corrections

The [application contract](WORKFLOW_APPLICATION_CONTRACT.md#what-the-current-runtime-already-does) omits the optional verified workflow endpoint. Generic workflow IDs still do not provide a named multi-workflow application registry. The [grammar](LANGUAGE_GRAMMAR.ebnf#L290) omits the inputs section accepted by the [parser](../crates/devlish_core/src/lib.rs#L2653). The [reference](LANGUAGE_REFERENCE.md#L923) correctly describes inputs as lint hints and triggers as metadata. Neither supplies runtime validation or scheduling. Treat the older [gap inventory](DEVLISH_LANGUAGE_GAPS.md) as historical.
