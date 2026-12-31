# Random Countdown short

This read-only Devlish workflow returns one video in the selected Countdown workspace. All statuses are eligible, including published videos. A short is a video whose detail record has `writing_mode: "short"`. Topic subtype, estimated runtime and the presence of a script are independent fields.

## Run

Build the native runtime with `cargo build --release --locked --manifest-path crates/devlish_core/Cargo.toml`. Compile both workflow.dvl and policy.dvl with that runtime, using `devlish-core compile FILE --target bytecode --output OUTPUT`. Package those outputs, the runtime, catalog.json, permissions.json and containment.json using the repository's [signed application procedure](../../docs/SIGNED_APPLICATION_PACKAGING.md). The release policy ID is `countdown.random_short`, version `1.0.0`. Use `countdown-random-short` as the application name. Signing and admission require the deployment operator's existing authority.

Configure a personal token from Countdown → Profile → Model connections, preferably for a read-only member. The verified host resolves `COUNTDOWN_CODEX_TOKEN` first, then `COUNTDOWN_API_TOKEN`. Set `COUNTDOWN_WORKSPACE` to select a workspace slug, or omit it to use the API's first accessible workspace. With an operator credential directory, supply these as individual private files there. With environment-backed verified credentials, inject them into the host environment. On macOS an existing Countdown Studio credential can be loaded for an environment-backed host with the following command, executed with shell tracing off:

```sh
export COUNTDOWN_API_TOKEN="$(security find-generic-password -s countdown-api-token -w)"
```

After installation, run the named application:

```sh
"$DEPLOYMENT/devlish-commands/countdown-random-short" --input '{}'
```

The JSON object contains id, title, link, writing_mode, subtype, runtime, status, batch and hook. The link opens in the Countdown web app and requires membership in the video's workspace.

## How selection works

The production origin is fixed. The host fetches GET /api/videos in pages with limit 100, advancing offset by the number received until it reaches total. It checks counts and unique IDs, shuffles all candidates uniformly, then reads GET /api/videos/:slug with video_id until a short appears. For a stable candidate set each short is equally likely to occur first in a uniform permutation. The Rails index returns kept videos and omits writing_mode. The detail serializer distinguishes short, long and legacy null. Passing subtype=short to the index silently ignores the filter.

An empty eligible set, unavailable record, unknown format, inconsistent page, non-200 response or authentication failure fails the invocation. No partial selection is returned. Offset pagination has no cross-request snapshot, so concurrent edits can change the population between requests. In the worst case the picker reads every detail record. The adapter sends only authenticated GETs to Countdown and rejects redirects.

The workflow's first service instruction puts its result in r0 in the current compiler. A workflow test exercises that binding and the response policy together.

## Scheduled ChatGPT access

Host the signed application on an always-available service. Expose a read-only remote MCP tool such as get_random_short through an authenticated HTTPS gateway that calls POST /v1/run on the private verified service and returns its approved response. Bind the authenticated caller to their own Countdown credentials and workspace. Keep server credentials and the private runtime endpoint behind the gateway. The existing Countdown /mcp catalog does not automatically register a local Devlish workflow.

Connect the remote app in the target ChatGPT workspace, verify the tool is available to that specific scheduled runtime, then test an unattended read using the scheduling account. Availability and permissions depend on the plan and workspace. A successful interactive call alone does not verify scheduled access. See [Connecting custom MCP servers](https://help.openai.com/en/articles/12584461-connecting-custom-mcp-servers-in-chatgpt) and [Scheduled tasks](https://help.openai.com/en/articles/10291617-scheduled-tasks-in-chatgpt).

## Tests

From the repository root:

```sh
cargo test --locked --manifest-path crates/devlish_core/Cargo.toml --bin devlish-core countdown::
cargo test --locked --manifest-path crates/devlish_core/Cargo.toml --test countdown_workflow
```

An opt-in production read is available using the same credentials. Run the first test command with filter countdown::tests::production_read and append `-- --ignored --nocapture`.
