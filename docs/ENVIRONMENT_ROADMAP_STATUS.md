# Environment Roadmap Status

Tracks Approach C (outbound-LLM focus) implementation against the plan.

Last updated: 2026-09-20. Build order as of 2026-10-25 is the application server, then the Python-parity standard library, then a security re-review (`docs/DOCUMENTATION.md`). The remaining rows below are not the current queue.

## Shipped in this pass

### Shared service layer
- `devlish_core::service` — structured `service_compile` / `service_run` / `service_lint`
- MCP `compile` / `run` / `lint` call the shared service

### Outbound LLM harness (Jira DEVL-208)
- English: `Send <prompt> to the model and save as <name>` (+ optional model string, `expecting json`)
- Permission: `Call language models`
- VM opcode `LLM_COMPLETE` + `HostEffects::llm_complete`
- Crate `crates/devlish_llm` — Anthropic / OpenAI / OpenRouter / Ollama + `~/.devlish/config.toml`
- CLI: `devlish harness run|resume|init-config`
- Sessions under `~/.devlish/sessions/`
- Children: DEVL-209 .. DEVL-214
- DEVL-214: ReplayHost unit coverage for `llm_complete` / `clock_now` / `random_draw`; legacy live smoke runner removed; live checks require governed admission (OpenAI/OpenRouter)

### HTTP daemon
- `devlish serve --bind 127.0.0.1:7420 [--log-level info|debug|error]`
- Routes: `/v1/health`, `/v1/compile`, `/v1/run`, `/v1/validate`, `/v1/lint`, `/v1/harness/sessions`, resume
- Auth: `DEVLISH_SERVE_TOKEN` bearer
- Caller guide: `docs/SERVE_QUICKSTART.md`

### Logging (DEVL-109)
- `--log-level` / `DEVLISH_LOG` / `--quiet` (= error)
- Debug: HTTP body previews, LLM prompt sizes, VM instruction events

### Language Tier-0 partial (DEVL-138 / DEVL-139)
- `Read the current unix time as <name>` → `CLOCK_NOW` (journaled)
- `Draw a random number [between low and high] as <name>` → `RANDOM_DRAW` (journaled)
- Permissions: `Current time`, `Randomness`

## Remaining language cut

| Ticket | Status | Notes |
|--------|--------|-------|
| DEVL-136 L6 arithmetic | Done in tree; close in Jira | modulo / // / ** |
| DEVL-135 L5 bytes | Done in tree; close in Jira | tagged bytes, UTF-8 and hex codecs |
| DEVL-137 L7 bitwise | Done in tree; close in Jira | `bitwise and/or/xor/not`, shifts |
| DEVL-140 L10 formatting | Done in tree; close in Jira | `format` alignment, width, grouping, precision |
| DEVL-141 L11 iterators | Done in tree; close in Jira | bounded eager `count` / `repeat` / `cycle` |
| DEVL-142 L12 typed errors | Done in tree; close in Jira | `error "kind" saying "message"`; string Fail unchanged |
| DEVL-186 L13 concurrency | Done in tree; close in Jira | ordered `schedule of`; no parallel spawn |
| DEVL-143..157 Tier-1 | In progress | math constants shipped; json placeholder; rest follow PYTHON_STDLIB_PARITY_PLAN |
| DEVL-177..190 | Deferred | Effect-gated tourist modules |
| DEVL-201..207 | Open | Reliability bugs — next pass |

## Example

`examples/outbound_classify/` — classify a support note via `Send prompt to the model`.
