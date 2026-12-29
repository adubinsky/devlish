# Devlish workflow application plan

Status: Current build priority, 2026-10-26. Jira epic [DEVL-280](https://dealstar.atlassian.net/browse/DEVL-280). This is step 1 in `docs/DOCUMENTATION.md`. The framework contract and capability audit are in `docs/WORKFLOW_APPLICATION_CONTRACT.md`. The next code slice is `devlish check` for convention version 1. Generated `.dvl` templates, verified named routes, and the `dvl_server` move stay behind the approvals named in that contract. `dvl_workflow` skills and numbered example programs stay paused until this server works. Language extensions still need an explicit discussion before they are added. Do not migrate `dvl_server` until the file mapping in step 6 is agreed.

Improve the existing `devlish new` command into a standard application generator. Organize applications by workflow feature, with shared startup, configuration and policy conventions. Use the existing `/Users/admin/code/dvl_server` application to prove the conventions; do not create another application to avoid its integration problems.

`devlish new` should produce a complete, opinionated application with a Vite frontend by default. The frontend can be replaced or connected to an existing frontend without changing the backend application contract. Node tooling handles frontend dependencies, compilation and development. Devlish owns workflow compilation, verified execution, policy, effect budgets and records.

The primary deliverable is an application framework written in Devlish with established program structure and lifecycle. A folder generator alone is insufficient. As with Rails, every application should have the same places for boot configuration, environments, routing, features, policy, tests and deployment, and those files must actually control framework behavior. The previous draft overemphasized frontend choice and workflow grouping while leaving this backend framework implicit.

## Backend framework and application files

The backend application framework and its core program files are Devlish. This applies to application assembly, project configuration, boot, registration, routing, contracts, policy, builds, generators and lifecycle behavior. Rust remains the existing compiler, VM and governed host infrastructure underneath. Do not introduce a Rust application-framework layer or generated Rust application files.

Proposed standard Devlish framework programs, with their packaging and exact interfaces still to be designed:

```text
application.dvl             application assembly
project.dvl                 project conventions and manifest interpretation
configuration.dvl           settings and environment precedence
boot.dvl                    application startup sequence
registry.dvl                feature discovery and registration
routes.dvl                  route declarations and selection
contracts.dvl               request and response validation
policy.dvl                  application policy and feature restrictions
build.dvl                   application build orchestration
generate.dvl                application and feature generation
lifecycle.dvl               development reload and production lifecycle
```

Reusable framework programs should ship with Devlish; generated applications receive conventional Devlish entry/configuration files and feature programs rather than maintaining a private copy of every framework internal. Determining the shared-library versus generated-file split is part of the design. Both sides are Devlish code.

The generated application has concrete files, with defaults and documented semantics:

- `devlish.toml`: existing project marker, application identity and convention version. Non-executable metadata can remain TOML or JSON.
- `application.dvl`, `boot.dvl`, and `lifecycle.dvl`: application composition, startup and lifecycle entry points using the shared Devlish framework.
- `config/application.dvl`: application settings, policy and budget references, state locations and frontend integration.
- `config/environments/development.dvl` and `production.dvl`: environment-specific configuration using the same framework conventions.
- `config/routes.dvl`: explicit public route-to-workflow registration.
- `policies/application.dvl` and `policies/limits.json`: operator-selected policy and execution budgets enforced by the runtime.
- `workflows/<feature>/`: Devlish feature entry point, contracts, fixtures, tests and optional narrowing policy; non-executable feature metadata can remain in `workflow.toml`.
- `deploy/`: standard deployment configuration for the existing runtime.
- `.env.example`, `.gitignore` and `README.md`: required configuration names, excluded runtime state and standard lifecycle commands.

The existing host establishes admission and recording before executing framework programs. The admitted Devlish framework orchestrates the application through governed host operations. It cannot approve itself, bypass policy or run an alternate executor. Application boot, route selection and lifecycle decisions belong in Devlish; the host supplies and enforces the underlying primitives.

This is a target architecture, not a claim that today's Devlish can already implement every framework operation. Before implementation, map each program's needs to current grammar, composition and governed host effects. Identify missing operations and discuss any language extensions explicitly. Do not fill a language gap by quietly moving framework logic into Rust.

The generator, checker, builder and lifecycle programs share one application model expressed in Devlish. Changing a conventional application file must change checked framework behavior without handwritten infrastructure glue.

## Evidence from the current files

- `crates/devlish_core/src/main.rs:1176` implements `run_new`. It creates `main.dvl`, `examples/sample.dvl`, `lib/`, `documents/`, a name/version `devlish.toml`, `.gitignore`, and a README. It refuses an existing target directory. It has no application route, frontend, policy, budget, deployment or convention-version setup. Its README directs users to `devlish-core run`.
- `/Users/admin/code/dvl_server/devlish.toml` describes an application, but its wiring lives elsewhere. `serve.json` registers only `POST /ec-report`, pointing to `app/controllers/ec_report.dvl` and `policies/ec_report.dvl`. `classify.dvl` and `app/views/summary.dvl` also exist but are not registered there.
- That application's frontend is vanilla TypeScript and Vite, not Next. `frontend/src/main.ts` contains the form and startup behavior, `api.ts` holds handwritten request/envelope types and fetch calls, and `report.ts` renders the response. Vite configuration repeats the API paths and hardcodes the backend address.
- Workflow concerns are scattered among `app/controllers`, `policies`, `lib`, `package`, and frontend files. The energy report downloads into a fixed `tmp/irs_appendix.xlsx`; any future concurrent execution needs isolated storage before that path is safe to reuse across runs.
- `crates/devlish_core/src/serve.rs` loads named routes from `serve.json`. A named route with a policy creates a fresh journal and invokes `service_run` with that policy. This is distinct from signed admission. Policy is optional in the legacy route configuration.
- `crates/devlish_core/src/verified_serve.rs` admits an operator-selected profile at startup and again for each request. It supports authenticated health and `/v1/run`, with a caller-provided session ID and input. It does not load the application's named routes. Its response uses `responses` and `session_id`, whereas the frontend expects `response`.
- `crates/devlish_core/src/lib.rs:971` resolves imports relative to the source, then project root, `devlish/`, `lib/`, and configured search paths. A workflow folder can use explicit relative imports without new language syntax. Directory grouping itself does not create a language namespace.
- `crates/devlish_core/tests/app_modes.rs` covers legacy named routing and separate governed harness behavior. There is no identified `new` generator test in the core integration tests. New generator behavior needs focused coverage.
- The application's `capabilities/` and `devlish.lock` are explicitly described as specification examples. They must not be presented as enforced dependency admission.

## Proposed convention

Use `workflows/<feature>/` as the server feature boundary. Each folder owns its entry point, contract, fixtures, tests and optional additional restrictions. Keep shared operator policy at the root. A feature cannot grant itself permissions by adding a policy file.

Proposed layout, not an implemented manifest or discovery API:

```text
devlish.toml                 application identity and convention version
application.dvl             application composition
boot.dvl                    application startup
lifecycle.dvl               application lifecycle and reload
config/
  application.dvl           application configuration
  routes.dvl                explicit route-to-workflow registration
  environments/
    development.dvl
    production.dvl
policies/
  application.dvl           operator-owned application policy
  limits.json               application execution budgets
workflows/
  ec-report/
    workflow.toml           stable ID, entry point, contract references
    main.dvl                existing report workflow after migration approval
    input.schema.json
    output.schema.json
    policy.dvl              optional additional restrictions
    fixtures/
    tests/
  classify/
    ...
lib/                        genuinely shared Devlish code
frontend/                   Vite by default; replaceable or externally supplied
  src/features/ec-report/  feature-specific UI, API binding and tests
  src/shared/               shared presentation and transport
tests/                      application integration tests
deploy/                     standard existing-runtime deployment configuration
.env.example                configuration names without secret values
dist/                       generated immutable build output
.devlish/                   local runtime state, excluded from version control
```

Keep the frontend in its own framework project. For Next, use its standard `app/` route files as thin entry points importing `src/features/<feature>/` components. For Vite, use its existing entry file. Do not force Next-specific page or layout names into Devlish workflow directories.

Discovery should use one deterministic application model shared by checking, building, route registration and client generation. Workflow descriptors define features; `config/routes.dvl` explicitly exposes selected features. Reject duplicate workflow IDs and method/path pairs. Finding a file must not automatically make it executable over HTTP. Generated route tables and clients are derived outputs, not additional manually maintained registries.

The folder convention alone does not require a parser extension. Implementing the framework in Devlish requires a separate capability audit, especially composition, route registration, compilation and lifecycle host operations. JSON Schema contracts remain a proposal, not a claim of an existing Devlish user-defined type system.

## Delivery sequence

1. Establish the Devlish framework contract and capability gaps.
   Design the shared Devlish programs and generated application entry points above. Specify their composition, configuration precedence, feature and route registration, output directories and versioning. Check each responsibility against the current compiler, VM, host effects and tests. Document missing language/library/host support before implementation and discuss language extensions separately. Keep trusted runtime enforcement in the existing host; keep framework behavior in Devlish.

2. Improve `devlish new` and add static project checking.
   Generate the concrete backend application files above and a connected Vite frontend by default. Support an existing frontend through an explicit integration mode that leaves its files intact; replacing the UI must preserve the backend conventions. Keep refusal to overwrite an existing application directory; support planning/dry-run output and safe cleanup of only newly created files on failure. Backend checking and building must not depend on Node when the frontend is managed separately. A proposed `devlish check` validates all manifests, paths, contracts, sources, policies and configuration references without running effects or acquiring authority. Any generated `.dvl` or `.dvt` template requires explicit language-authoring approval before implementation.

3. Close the verified application routing gap.
   Implement application route selection in the Devlish framework, connected to the existing approved server path through governed host operations. Bind each exposed workflow to operator-admitted artifacts and policy/budget commitments. Neither an HTTP caller nor a frontend chooses source paths, providers or profiles. Missing admission fails before execution; never fall back to legacy source execution. Define and test policy composition: an application prohibition remains binding, and workflow restrictions can only narrow it. Begin with explicit per-workflow profiles if that is smaller than a general package resolver. Do not invent local self-signing to make startup convenient.

4. Make frontend integration a documented contract.
   Normalize workflow result and error envelopes, health behavior, correlation IDs and authenticated transport. Generate TypeScript clients from the same checked workflow contracts, with runtime response validation at the boundary. Keep operator tokens and vendor credentials out of browser bundles. Define a same-origin authenticated gateway or equivalent deployment boundary; a Next route handler may proxy requests but must not execute workflows or call providers. Preserve Vite for the existing app first; add an optional Next adapter against the same API afterward.

5. Add predictable build and lifecycle commands.
   Implement build and lifecycle orchestration in the shared Devlish framework and conventional application entry points. Inventory the required host operations against current runtime support before authoring it. Extend only the existing governed host-effect path where needed, and discuss any necessary language extensions separately.
   Proposed `devlish build` creates compiled workflows, contract/route metadata and policy/budget commitments with deterministic hashes. Resolve the actual import closure so ambient `DEVLISH_PATH` or user libraries cannot silently alter a release. Frontend builds remain framework-native. Proposed `devlish dev` and `devlish start` select the existing governed host and validate operator setup; they are not new execution engines or arbitrary-command wrappers. Development reload must rebuild and re-admit changed execution artifacts. Invalid changes must be visible and must never silently widen authority. Production starts the already built, admitted output without source compilation.

6. Migrate dvl_server in place and prove the convention.
   First produce a file mapping and comparison of public routes and responses. Move the energy report and classify sources into workflow features only after language-authoring/move approval. Preserve `/ec-report` during the migration. Move feature UI into `frontend/src/features/ec-report`, preserving Vite and its current behavior. Keep the unused summary view explicitly optional. Replace handwritten route/client wiring with generated outputs. Preserve journals and user data; do not treat them as build debris. Audit the fixed download path and any verified-host effect support needed by this workflow before claiming deployment parity. Migration is complete only when the existing UI uses the admitted application route and denied effects are demonstrably blocked and recorded.

## Acceptance checks

- Generator: concrete backend files with consumed defaults, connected Vite frontend, existing-frontend integration without rewriting its files, deterministic inventory, invalid names, unknown flags, existing destination, partial failure and frontend dependency version/lockfile consistency.
- Framework: core framework programs and generated backend program files are Devlish, with no parallel Rust implementation of application behavior; the same application model drives check/build/start; configuration precedence is deterministic; readiness follows successful boot validation; backend operations work independently of frontend tooling.
- Project checker: missing entry point or policy, malformed schema, duplicate IDs/routes, traversal and symlink escapes, nested working directories and configuration precedence.
- Build: import-closure completeness, repeatable output, altered source/policy/budget/route metadata invalidating the release, no credentials or journals in deployable output.
- Runtime: unadmitted artifact rejection, caller inability to select source/profile, application-policy denial despite a permissive workflow policy, budget exhaustion, recorder failure, unchanged authentication and no automatic rerun after delivery failure.
- Frontend: generated contract compatibility, malformed responses, failed requests, session correlation and absence of privileged credentials in assets.
- Existing app: equivalent energy-report inputs/results under controlled test fixtures; no real external calls required for routine tests. Synthetic providers and signing fixtures belong only in automated tests. Verify isolation before enabling concurrent report runs.
- Before implementation commits: install `scripts/install_git_hooks.sh`, run `python3 scripts/check_execution_boundary.py`, `python3 -m unittest discover -s scripts/tests`, and the affected Rust/frontend tests. Keep the execution-boundary inventory intact.

## Documentation corrections to include

The language-gap document labels itself historical but still lists no REPL, missing regex/average support, and older Ruby/JavaScript compilation paths. Do not convert those claims into this project's backlog. The practical language reference still recommends role-based `app/devlish/rules` and `definitions` paths, while the server architecture prescribes controllers/models/views; update authoring guidance once the workflow convention is agreed.

The dvl_server README broadly says legacy serve has no executable policy, although current named routes can supply policy and recording. Correct that distinction without implying signed admission. Its promotion instructions also understate the work: verified serve has a different API and no named-route loading. “Same files remotely” is not yet an end-to-end deployment workflow.

## Scope decisions for discussion

Recommended first slice: the Devlish framework contract and capability audit, followed by concrete Devlish backend files, generator and static check, with Vite as the default frontend and existing-frontend integration supported. Then verified route integration and lifecycle/build automation. The first slice is foundation work; the full application framework is complete only when those generated files drive boot, routing, build and deployment end to end. A Next adapter is a later frontend choice. Capability package ecosystems, native AOT, durable conversational sessions and new language module semantics are separate work.

Use `workflows/` rather than `controllers/` as the primary feature convention within this opinionated backend framework. Default to Vite; support replacing it or attaching an existing frontend. Keep a separate, explicit adoption/migration operation for existing application directories instead of making `new` overwrite them. Automated upgrade migrations can follow once a real second convention version exists.

## Discussion and framework references

The related chat, “Branch · Node Server Structure Overview,” specifies workflow features, top-level startup/policy, replaceable frontend tooling and Rails-like generators. It proposed commands and conventions rather than describing shipped behavior. This plan refines that discussion against the local files.

- [Shared discussion](https://chatgpt.com/share/e/6ade11ee-09c0-83ea-b02a-365abde3298e)
- [Next project structure](https://nextjs.org/docs/app/getting-started/project-structure): route file conventions and colocation; does not mandate a Devlish backend layout.
- [Nest modules](https://docs.nestjs.com/modules): feature grouping informs this proposal, without introducing Nest as a backend dependency.
- [Current application behavior](APPLICATION.md), [server architecture](SERVER_HARNESS_ARCHITECTURE.md), [capability specification](CAPABILITY_PACKAGES.md), [language gaps](DEVLISH_LANGUAGE_GAPS.md).
