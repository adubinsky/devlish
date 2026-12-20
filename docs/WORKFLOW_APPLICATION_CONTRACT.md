# Devlish application contract

Status: Step 1 of [DEVL-280](https://dealstar.atlassian.net/browse/DEVL-280), 2026-10-26. This is the framework contract and capability audit required by `docs/WORKFLOW_APPLICATION_PLAN.md` before a generator, framework programs, or a `dvl_server` move. The static checker implements the convention-v1 checks described below. The application lifecycle and serving model remain targets.

Convention version is `1`. `devlish.toml` remains non-executable metadata. Framework behavior stays in Devlish. The host admits programs, enforces policy and budgets, and records effects. A Devlish program does not approve itself, choose its own profile, or start a second executor.

## Application model

Checking, building, route registration, and client generation share one model:

```text
convention          "1"
name                application name from devlish.toml
version             application version from devlish.toml
environment         "development" or "production"
routes              list of method, path, workflow id
workflows           list of id, entry, optional narrowing policy
policy              operator policy path
limits              budget path
frontend            "vite", "external", or "none"
```

A route points at a workflow id. It does not store a source path chosen by an HTTP caller. Duplicate workflow ids and duplicate method/path pairs are errors. A file under `workflows/` is not executable over HTTP until `config/routes.dvl` exposes it.

Configuration precedence, once a program can read it, is:

1. `config/environments/<environment>.dvl` overrides `config/application.dvl`.
2. Process environment supplies secret values named by `.env.example`. Values are not written into generated files, journals, or frontend assets.
3. `policies/limits.json` is the only budget file. A workflow cannot raise it.

`policies/application.dvl` is the operator policy. `workflows/<feature>/policy.dvl` may only narrow it. The host enforces that composition. The workflow does not load the operator policy as a file it can rewrite.

## File roles

| Path | Role | Executes |
| --- | --- | --- |
| `devlish.toml` | Identity and `convention = "1"` | No |
| `application.dvl` | Returns the application model | Yes, after admission |
| `boot.dvl` | Ordered startup checks | Yes, after admission |
| `lifecycle.dvl` | Names the development and production entry points | Yes, after admission |
| `config/application.dvl` | Settings, policy path, budget path, frontend mode | Read by the admitted application |
| `config/environments/*.dvl` | Environment overrides | Read by the admitted application |
| `config/routes.dvl` | Explicit public routes | Read by the admitted application |
| `policies/application.dvl` | Operator policy | Host policy input, not a workflow |
| `policies/limits.json` | Instruction and effect budgets | Host budget input |
| `workflows/<feature>/workflow.toml` | Stable id and entry-point name | No |
| `workflows/<feature>/main.dvl` | Feature program | Yes, after the route is admitted |
| `workflows/<feature>/*.schema.json` | Request and response contracts | Checked, not executed |
| `frontend/` | Vite by default, or an external app left untouched | Node, not Devlish |

Shared framework programs (`project.dvl`, `configuration.dvl`, `registry.dvl`, `contracts.dvl`, `policy.dvl`, `build.dvl`, `generate.dvl`) ship with the toolchain. Generated applications do not keep a private copy. That split is not implemented. No `.dvl` template is generated until language authoring is explicitly approved.

## What the current runtime already does

These facts come from the current compiler, VM, and `dvl_server`. They are the base the framework has to use.

- `devlish new` creates `main.dvl`, `examples/sample.dvl`, `lib/`, `documents/`, a name/version `devlish.toml`, `.gitignore`, and a README. It refuses an existing directory. It does not create routes, policy, budgets, a frontend, or `convention`.
- `Import` inlines a relative Devlish file at compile time and searches the project root, `devlish/`, and `lib/` when `devlish.toml` is present. Directory grouping is not a namespace.
- `Read JSON` reads a JSON file through the host. `Check if ... exists`, `Get file info`, directory listing, and globbing are host effects. They run only inside an admitted program that declares the permission.
- `Try` / `Otherwise`, typed `error "kind" saying "message"`, and `schedule of` can represent a failed check and an ordered boot list. A schedule does not start work by itself.
- `devlish validate` checks one source file. `devlish serve` loads `serve.json` in the host and runs each named route through `service_run`. A route policy starts a fresh journal. Policy is optional. This is not signed admission.
- `devlish serve-verified` admits an operator-selected profile and serves health plus `/v1/run`. It does not load named routes. Its response uses `responses` and `session_id`. The current `dvl_server` frontend expects `response`.
- The current proof application, `/Users/admin/code/dvl_server`, has `devlish.toml` with name, version, and description only. `serve.json` exposes `POST /ec-report` from `app/controllers/ec_report.dvl` with `policies/ec_report.dvl`. `app/controllers/classify.dvl` and `app/views/summary.dvl` are not registered. `capabilities/` and `devlish.lock` are specification examples, not enforced admission. The frontend is Vite. Journals and `tmp/irs_appendix.xlsx` are runtime data, not source.

## Capability gaps

These block a Devlish framework program from owning the behavior. They are not permission to implement that behavior in Rust instead.

| Need | Current support | Gap |
| --- | --- | --- |
| Return the application model from `application.dvl` | A program can build a record and `Respond with` it | No admitted entry point is wired to boot, check, or serve. `Respond` is an effect, not a static manifest. |
| Configuration precedence | JSON read and record operations exist | No environment-variable effect. No TOML reader. `.dvl` settings are programs, so reading them means compiling and running them. |
| Feature discovery | `file_list` and `file_glob` exist as permitted effects | Static checking must not execute the application to discover it. Import does not scan a directory. |
| Route registration | Host parses `serve.json` and maps a path to a source file | No host operation lets an admitted program register a listener or select a route. Verified serve has no named routes. |
| Contract validation | JSON read exists | No JSON Schema evaluator. The host checker inspects schema structure. Devlish has no user-defined schema type. |
| Policy composition | One optional policy path per legacy route | The host does not load an application policy and a narrowing workflow policy together. A workflow must not be able to replace the application policy. |
| Build and generate | `devlish compile` is a host command | No compile or admit effect. Adding one inside a program would create a second executor. Build orchestration has to call the existing compiler from the host. |
| Lifecycle | The host process is the server | No reload, port, or process effect. `threading` and `subprocess` stay deferred. `devlish dev` and `devlish start` have to remain host commands over already admitted artifacts. |
| Frontend client | Vite app with handwritten `api.ts` | No generator from the application model. The verified response envelope does not match the frontend. |

Language extensions are not required for the directory convention, `convention = "1"`, JSON budgets, or a host `devlish check` that reads files and compiles sources without running effects. They are required before `application.dvl` can see environment values or before a program can compile, admit, or serve another program. Those extensions need an explicit discussion. Do not fill them by moving boot, routing, or lifecycle into a Rust application framework.

## Checking a project

Run `devlish check [directory]` from the normal CLI. The directory defaults to the current directory. The checker reads the application and compiles sources in memory. A successful check exits with status 0. A failed check writes a diagnostic to stderr and exits with status 1.

- `devlish.toml` exists and `convention` is `"1"`.
- Required paths exist and stay inside the project after symlink resolution.
- Workflow ids and method/path pairs are unique.
- Route workflow ids match `workflows/<id>/workflow.toml`.
- Policy, budget, entry, and schema paths resolve and are not absolute or `..` escapes.
- `policies/limits.json` is the known budget shape.
- Feature `.dvl` sources compile with `validate`. Compilation failure is a check failure.

The checker reads each immediate feature directory under `workflows/`. Its `workflow.toml` requires string fields `id` (the directory name) and `entry`. Optional `input_schema` and `output_schema` default to `input.schema.json` and `output.schema.json`. These paths and optional `policy` are relative to the feature directory. Application, boot, lifecycle, configuration, operator policy and all feature Devlish sources must compile. On-disk imports and modules must resolve inside the project. The bundled standard library is available.

Settings and routes use existing Devlish literal declarations so the host can inspect them without a VM. Settings files return a record. The required development and production overrides can be empty. The `policy` and `limits` settings, when supplied, name the fixed operator files above. The checker uses the runtime's `instruction_limit` and `effect_budget` parser.

In `config/routes.dvl`, assign each literal route record to a name and finish with `Respond with list of` followed by the route names. Each record has string fields `method` (uppercase), `path` (an absolute URL path), and `workflow` (a declared id). An empty file exposes zero routes. The checker reads the parsed declarations without invoking `Respond`.

Schema checks accept JSON objects and booleans and inspect the shape of common keywords such as `type`, `properties`, `required` and `items`. The ordinary application check does not evaluate payloads or retrieve external schemas. For Check Document Completeness, use the [static skill contract check](DEVL-283-skill-mapping.md) to validate input and retained output files.

Checking the existing `~/code/dvl_server` checkout exits with status 1 and reports `devlish.toml: expected convention = "1"`. Its file mapping still needs agreement. Do not overwrite it with `devlish new`. Do not treat `capabilities/` or `devlish.lock` as admission.

Generated `.dvl` entry points and the shared framework programs still wait for language-authoring approval. Verified named routes, policy composition, and the `dvl_server` move stay on steps 3 and 6 of the plan.
