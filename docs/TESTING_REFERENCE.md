# Devlish Testing Reference

Last updated: 2026-10-11
Status: Historical scenario-test design; not implemented by the current native CLI.

The scenario format below describes an earlier testing design. The current native
CLI does not implement `devlish test` or execute `.dvt` files. Do not create an
alternate runner to make these historical examples executable.

Current application checks execute `.dvl` programs through the existing governed
harness with operator-selected policy and limits; use assertions within those
programs, compare their output, and inspect the durable decision log. See
[governed harness execution](APPLICATION.md#governed-harness-execution). Runtime
and boundary regressions use the [Cargo/Python suites](AUDIT_HARNESS_CI.md).

## File Type

Use `.dvt` files for Devlish-native tests.

Example:

```text
Scenario "routes approved reviews"
When I run "../03_branch_and_route.dvl"
Then run should succeed
Then review_status should equal "approved"
Then the route should be "approved_queue"
```

The historical `devlish test` invocation is unavailable in the native CLI.
The following sections document that scenario design, not current CLI support.

## Historical Structure

Each test file contains one or more `Scenario` or `Test` blocks.

Supported top-level lines:
- `Scenario "title"`
- `Test "title"`

## Historical Given Steps

Load input for an inline program or provide external fixtures:

```text
Given document from "../data/review_packet.txt"
```

```text
Given this document:
  review status: approved.
  claims queue: claims_review_queue.
```

## Historical When Steps

Run an existing Devlish program file:

```text
When I run "../04_send_email_output.dvl"
```

Run a class-style Devlish file by invoking a method with JSON arguments:

```text
When I run "../01_payroll_calculator.dvl" method "calculate_wages" with [40, 25]
```

Run an inline Devlish program:

```text
When I run:
  Set review_status to review status of document
  If review_status equals "approved"
    Respond with:
      queue: "approved_queue"
      value: document
  Otherwise
    Respond with:
      queue: "manual_review_queue"
      value: document
```

## Historical Then Steps

Run status:

```text
Then run should succeed
Then run should fail
```

Variable equality:

```text
Then review_status should equal "approved"
Then liability_cap should equal 1500000
Then working_copy should equal document
```

Return-value assertions:

```text
Then return value should equal 1000
Then return value should equal "catch_up"
```

Route assertions:

```text
Then the route should be "approved_queue"
```

Document check assertions:

```text
Then check for "payment terms" should pass
Then check for "governing law" should pass
```

Validation assertions:

```text
Then validation for liability_cap should pass
Then validation for payment_terms should pass
```

Service argument assertions:

```text
Then service "NotificationService" action "send_email" should have to "approvals_team"
Then service "NotificationService" action "send_email" should have template "review_complete"
Then service "MessagingService" action "send_message" should have to "claims_review_queue"
```

## Historical Scope

The first test harness targeted the early tutorial subset:
- loading
- extraction
- validation
- branching
- routing
- service outputs
- binding
- class-style method invocation and return values

It is intended to validate lesson programs and early LLM-authored examples in
Devlish terms.

## CLI log levels (DEVL-109)

When cross-checking failures across `compile` / `run` / `serve`, dial verbosity
with:

```bash
devlish run program.dvl --log-level debug
DEVLISH_LOG=info devlish serve --bind 127.0.0.1:7420
devlish run program.dvl --quiet   # same as --log-level error
```

| Level | What you get |
|-------|----------------|
| `error` | Failures only |
| `info` (default) | Phase progress, HTTP `METHOD path -> status`, LLM completion summaries |
| `debug` | VM instruction events, HTTP body previews, LLM prompt sizes |

JSON event lines on stderr include a `"level"` field; human lines use
`[error]` / `[info]` / `[debug]` prefixes. The legacy live-model smoke runner has been removed. Live checks require
verified admission and governed effects. See `docs/JEV_PROVIDER.md`.

## Historical Limitations

The current harness does not yet support:
- nested scenario groups
- rich collection assertions
- snapshot assertions
- custom matchers
- trigger assertions
- full semantic diffing

Those can be added as the Devlish IR and semantic layers expand.
