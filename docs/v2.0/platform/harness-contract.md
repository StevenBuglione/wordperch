# Agent harness contract

**Decision record for the first step of [#310](https://github.com/StevenBuglione/wordperch/issues/310), part of [#308](https://github.com/StevenBuglione/wordperch/issues/308).**

A harness plugin adds an agent program, such as Claude Code, Codex or OpenCode, without changing the server. It has a
**recipe**, which describes the vendor's program and its sandbox, and a **translator**, which turns WordPerch's
requests into the program's messages and the program's replies into WordPerch's events. This page records whether the
translator can be a WebAssembly component, measured with the hardest case, Codex live voice. It then proposes the
contract. No provider has moved to it.

## Decision

**The translator is a WebAssembly component, with one instance for each session.** On December 21, 2026 it took 2.4
times as long as the same code compiled natively, but that is 5.0 µs instead of 2.1 µs for the median message. With 32
live conversations, 99% of messages took under 35 µs. The shortest audio frame in our tests lasts 20,000 µs, so 99%
of messages use less than 0.2% of it. No frame finished after the next one was due.

- **A broken translator ends only its own session.** One that traps, loops, fills its memory or returns too much is
  dropped, and WordPerch gives a plain failure. Other sessions carry on.
- **Late audio is dropped twice**: by the translator, and by WordPerch from the answer's number.
- **This settles speed and isolation, not trust.** The sandbox limits a translator too, but it isn't enough on its own
  to run a plugin WordPerch didn't write. See [What doesn't fit](#what-doesnt-fit), item 1.

## Measurements

The prototype is [`plugins/fixtures/codex-voice`](../../../plugins/fixtures/codex-voice), a 144 KB component that speaks
the App Server's voice protocol both ways. [`crates/plugins/src/harness.rs`](../../../crates/plugins/src/harness.rs)
hosts it. Only tests and the benchmark use that host. The whole comparison is one command, which takes about a minute
after the build:

```bash
WP_RUST_BACKEND=llvm tools/dev/cargo bench -p wordperch-server --bench harness_translator
```

**Machine and build.** AMD Ryzen 9 5900X (12 cores, 24 threads), Linux 6.18.59, wasmtime 51.0.2. The host used the
release profile (fat LTO) and the development shell's nightly LLVM toolchain. The guest was built by
`plugins/fixtures/build`, optimised for size like every plugin. Other builds shared the machine, with a load average
between 7 and 24.

**Method.** The same translator source is compiled into the benchmark and into the component, so the difference is
Wasm. Both get the same two-minute synthetic conversation: audio both ways, receipts, words, interruptions with late
audio, typed questions and a proposed action. A first pass checks that both give identical replies for 9,643 messages.

### One session, message by message

| Audio in each message | Native p50 | p95 | p99 | max | Wasm p50 | p95 | p99 | max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 20 ms | 2.1 µs | 2.6 µs | 2.8 µs | 12 µs | 5.0 µs | 8.5 µs | 12 µs | 79 µs |
| 100 ms | 4.4 µs | 6.7 µs | 12 µs | 15 µs | 9.9 µs | 17 µs | 32 µs | 45 µs |
| 500 ms, the most the adapter accepts | 16 µs | 28 µs | 35 µs | 53 µs | 30 µs | 73 µs | 137 µs | 155 µs |
| One line of 1 MB, the longest accepted | 0.50 ms | 0.51 ms | 0.51 ms | 0.53 ms | 0.90 ms | 1.16 ms | 1.49 ms | 1.94 ms |

The microphone direction is the slowest, at 6.4 µs (p50) and 13 µs (p99) for 20 ms of audio in Wasm.

The frame periods to compare with are 20 ms and 40 ms in the server's voice tests, about 85 ms in the browser at 48 kHz
and 100 ms on iPhone and Android.

### 32 live sessions

Each session gets a frame both ways every 20 ms. "Frame done" counts from the tick, so it includes the timer, which is
only accurate to about a millisecond.

| Run | Message p50 | p95 | p99 | max | Frame done p99 | max | Processor time |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Native, 24 threads | 2.6 µs | 6.8 µs | 9.4 µs | 84 µs | 1.94 ms | 3.08 ms | 0.22 s in 8 s |
| Wasm, 24 threads | 8.9 µs | 27 µs | 35 µs | 0.83 ms | 4.47 ms | 8.36 ms | 0.58 s in 8 s |
| Native, 2 threads | 4.7 µs | 12 µs | 16 µs | 0.26 ms | 2.92 ms | 8.14 ms | 0.21 s in 5 s |
| Wasm, 2 threads | 7.6 µs | 24 µs | 28 µs | 1.09 ms | 3.05 ms | 10.67 ms | 0.33 s in 5 s |
| Wasm, 2 threads, beside a translator that loops | 7.0 µs | 23 µs | 27 µs | 0.10 ms | 2.06 ms | 7.30 ms | 4.19 s in 5 s |

No frame missed its period in any run. Working flat out, 32 sessions handled 1.8 million messages a second in Wasm and
4.2 million natively. One session handled 249,000 and 489,000.

### Against today's adapter

Here the real `codex::realtime::Realtime` and the Wasm session each drive a stand-in App Server through the container
process pipe. The time runs from sending 20 ms of audio to hearing the stand-in's reply, with 32 sessions, in two rounds
each.

| | p50 | p95 | p99 | max |
| --- | --- | --- | --- | --- |
| Today's adapter | 58 and 61 µs | 102 and 103 µs | 145 and 148 µs | 2.94 and 5.15 ms |
| Wasm translator | 95 and 95 µs | 133 and 149 µs | 169 and 252 µs | 1.30 and 4.21 ms |

Under a load average near 40, an earlier run had the two within 30 µs of each other at the median.

### Starting and memory

| | Native | Wasm |
| --- | --- | --- |
| Create the engine and compile, once per plugin | None | 146 ms (up to 259 ms under load) |
| First session, opened and started | Not measured | 0.18 ms (3.4 ms under load) |
| Open another session, p50 / p99 / max | 1.2 / 1.4 / 6.7 µs | 33 / 55 / 485 µs |
| Memory for each session after 20 s of talk | Too little to measure | 88 KiB resident, 1,152 KiB of linear memory |

A 1 MB line grows the linear memory to 3.9 MB, against a limit of 16 MB.

### Reliability

[`crates/plugins/tests/harness_contract.rs`](../../../crates/plugins/tests/harness_contract.rs) uses
[`harness-lab`](../../../plugins/fixtures/harness-lab), a translator that misbehaves on request.

| The translator | Result |
| --- | --- |
| Traps, or grows past 16 MB | "The harness plugin stopped working" |
| Loops | "The harness plugin took too long", after 1 billion units of fuel or 2 seconds. The largest line needs 29 million. |
| Returns more than 4 MB, or its program prints a line over 1 MB | "The harness plugin or its program sent too much at once" |
| Keeps sending a stopped answer | WordPerch drops it by number |
| Sends more after `ended` | Ignored |
| Imports anything | Refused when loaded |

The tests found one problem in the host. With a single worker thread, a looping component that only yields keeps Tokio
from serving timers, and another session got one message through while it ran. The harness host now rests for a
millisecond between slices, and the test passes on one thread. The hosts in `running.rs` and `library_provider.rs`
yield without resting, so they may have the same problem. That hasn't been tested.

## The proposed contract

The contract is [`plugins/wit/harness.wit`](../../../plugins/wit/harness.wit), the `harness-plugin` world. It is a
proposal: the server registers no harness from a plugin, and the SDK doesn't carry it yet.

```wit
world harness-plugin {
    export harness;    // and no imports
}

describe: func() -> support;
open: func(operation: operation) -> list<output>;
handle: func(input: input) -> list<output>;
```

- **The translator is a state machine.** WordPerch starts the program, gives each line it prints to `handle`, and does
  what the returned list says, in order. The component has no imports: no network, files, clock, settings, log or
  randomness.
- **One instance serves one session.** It keeps the conversation's state in its own memory and is dropped at the end.
- **WordPerch keeps the time limits.** The translator has no clock. Today's Codex adapter gives each App Server call 30
  seconds. Under the contract, WordPerch limits the start, the task and the end instead.
- **WordPerch owns the command line.** Each operation's arguments are recipe data. The translator never sees them.

### What it covers

| The ticket asks for | In the contract |
| --- | --- |
| What the program supports | `support`, from `describe`: operations, task names, streaming, reasoning, model choice, images, tool route and voice actions. The manifest declares the same, and the narrower of the two holds. A plugin with only a recipe has just the manifest. |
| Starting a request | `open` with `account`, `models`, `task` or `conversation`. |
| Streaming | `answer`, `reasoning`, `heard` and `audio` outputs. Each answer has a number. |
| Cancelling and ending | The `stop` input, then `ended`. WordPerch kills the container if `ended` doesn't come in time. |
| Interrupting live voice | The `interrupt` input. WordPerch then drops that answer's words and audio by its number, whatever the translator does. |
| Sign-in, status and sign-out | Status is the `account` operation. Sign-in and sign-out are recipe data that WordPerch carries out ([below](#sign-in)). |
| Usage and failures | `usage`, `reference` and ten `problem` categories. WordPerch adds the plugin's id, so no code names a provider. |
| WordPerch's tools | `tools`, already limited to the task's allowlist: an MCP address with a token placeholder, or calls relayed as `tool-call` and `tool-result`. |
| Voice actions | `proposed`, which carries an action's name and the finished turn. WordPerch's own gate still checks both. |

WordPerch still chooses and fences the passages, writes the prompts, checks quotes, applies consent and spending
limits, and writes the receipt. None of these has a place in the contract.

### Sign-in

WordPerch runs sign-in itself, from data in the recipe. The translator isn't loaded for it.

| Recipe field | Claude | Codex |
| --- | --- | --- |
| Sign-in command | `auth login --claudeai` | `login --device-auth` |
| Address to show, with its allowed hosts | `https://claude.ai/oauth/authorize?…` | A page on `openai.com` or `chatgpt.com` |
| One-time code to show | None | A pattern for the device code |
| The reader pastes a code | Yes, 8 to 2,048 printable characters | No |
| "Turned off in your account" pattern | None | The device-code setting |
| Sign-out command | `auth logout`, confirmed by the status command | None. WordPerch deletes its copy. |
| Where the sign-in lives | The reader's volume | `auth.json`, sealed in the vault |

WordPerch checks the address against the recipe's hosts, shows it, writes a pasted code to the program and moves the
sign-in between the volume or vault and the container. The translator gets no sign-in output, no pasted code and no
file. OpenCode's sign-in is an OpenRouter key or OAuth, which WordPerch handles without the program.

### Three programs on the contract

| Behavior today | On the contract |
| --- | --- |
| **Claude**: prompt on standard input, then end of input | `write`, then `close-input` |
| Checks the first event: exact version, no tools, no MCP servers, no API key | The translator checks it and ends with `not-allowed` or `account`. The version ships in the same plugin. |
| Structured output, tool bookkeeping, permission denials | `finished` with the JSON, or `not-allowed` |
| `<synthetic>` model means signed out | `signed-out` |
| `auth status --json` | `account` |
| Models are three fixed names | `models` |
| **Codex Explain**: JSON events, usage, thread id | `reasoning`, `finished`, `usage`, `reference` |
| Any item other than a message or reasoning fails | `not-allowed` |
| Models read from `models_cache.json` | `models`, with the file's text passed in by WordPerch |
| **Codex voice**: the App Server handshake | `write` and `line` until `started`. The prototype does this. |
| Audio, typed text, transcripts | `audio` and `text` in, `heard`, `answer` and `audio` out |
| `account/read` during the handshake | Inside the translator. The reply describes the account. The stand-in's holds no token. The real one hasn't been checked. |
| **OpenCode**: ACP `initialize`, `session/new`, `session/prompt` | `write`. One shared translator can serve any program that speaks ACP itself. |
| `session/update` pieces | `answer`, `reasoning` |
| `session/request_permission` is rejected and the task fails | `write` the rejection, then `not-allowed` |
| Any tool call fails the task | `not-allowed` |
| `session/cancel` | `stop`, then `write` |

### What doesn't fit

1. **The contract alone can't limit tools or protect the sign-in.** App Server and ACP take their sandbox, tools and MCP
   servers from messages, such as `thread/start` and `session/new`, and the translator writes those. A hostile
   translator could ask the program to use its own shell, read its own sign-in file and print it, and the text would
   come back as a `line`. The translator can't send it anywhere itself, but it could show it as an answer or have the
   program send it to an allowed host. The recipe's command line reduces this for Codex
   (`features.shell_tool=false`), but we haven't checked whether a message can override it. Before a plugin WordPerch
   didn't write may run, WordPerch needs:
   - a list in the recipe of the methods the translator may write, with fixed values for the sandbox, tools and MCP
     fields, which WordPerch checks on every line
   - a check that stops any line that contains the stored sign-in's secrets
   - a token for each task on WordPerch's MCP server, which refuses tools outside the allowlist
2. **OpenCode's usage, cost and generation id come from the key relay**, not the program. So does the difference between
   "busy" and "outcome unknown". The relay, the reader's key, the free-models rule and spending limits belong to the
   OpenRouter account rather than to a harness. They stay in the server until a separate decision.
3. **OpenCode is configured by an environment variable** that holds the model and the relay's address. The recipe needs a
   template with values WordPerch fills in.
4. **Claude's refreshed sign-in** is written back by a launcher WordPerch wraps around the program. It stays in the
   server, and the recipe only says that the program needs it.
5. **Isolation checks move into the plugin.** The checks on Claude's first event are WordPerch's today. In a translator
   they become the plugin's word about itself, so the sandbox and allowed hosts must be enough without them.
6. **Codex says nothing about an interruption.** Today's adapter only mutes on the server, and the prototype also sends
   nothing. Codex keeps generating the stopped answer. Late audio is told apart by its `itemId`. If Codex leaves that
   out, audio that arrives after the reader's next question can't be told from the new answer.
7. **Today's voice can play late audio.** From reading `voice/session.rs`, the server unmutes at the reader's next question without checking which answer
   the audio belongs to. The contract's answer numbers fix this, but it isn't fixed in today's adapter.
8. **Proposed actions from Codex are a guess.** Today's adapter ignores them. The prototype reads a `handoff_request`
   item whose shape is from memory of the Codex source and hasn't been checked against 0.177.4.
9. **Sign-in transcripts.** Today a failed sign-in keeps a redacted transcript for the owner. That stays with WordPerch.

### Names that must leave the shared types

| Where | Names |
| --- | --- |
| `crates/intelligence-api/src/providers.rs` | `Identity::{Claude, OpenRouter, ChatGpt}`, their task lists, and the `claude_`, `openrouter_` and `codex_` failure codes |
| `crates/intelligence-api/src/lib.rs`, `providers/{accounts,codex}.rs` | The `CodexProvider` and `OpenRouterList` host types and `voice()` returning one |
| `crates/intelligence-api/src/{gate,catalog,contract,preferences,settings,voice}.rs`, `voice/session.rs`, `tasks/problems.rs`, `rules/ask/compose.rs` | Unavailable codes, labels, the metered provider, free-model preferences, operator and reader switches, and the words readers see |
| `crates/contract/src/types/{voice,providers}.rs`, `types/me/{reader,ai_models,ai_tasks,ai_connections}.rs`, `types/admin/server.rs` | `codex_voice_*` and `codex_operator_only` codes, `official_codex_cli`, and the `claudeReaders`, `codexOperator`, `codexVoice` and `readerOpenCode` settings. These are public API, so they need a compatible replacement. |
| `crates/accounts-api/src/vault.rs` | The `OPENROUTER`, `OPENAI` and `CODEX` slots. A slot per plugin id must keep the stored `intelligence/codex` rows, so readers stay signed in. |
| `crates/agents/src/{recipes,host}.rs` | The three recipes and their archive variables |
| `crates/http/src/api/{ai,ai_accounts,voice}.rs`, `hosts.rs` | Provider types and routes |

`crates/intelligence` also names providers outside their own folders, for example in `wiring.rs`, `catalog.rs`,
`consents.rs` and `voice/session.rs`. That code goes as each provider moves.

## Limits of this evidence

- **A stand-in, not Codex.** No account, network, microphone or vendor program was used. The message shapes come from
  today's adapter and its tests. Real timing, audio chunk sizes, `itemId` values and handoffs are unchecked.
- **Voice only.** Claude, Codex Explain and OpenCode are mapped on paper. Their parts of the contract compile but no
  translator uses them.
- **One fast desktop**, shared with other builds. Two worker threads imitate a small server's thread count, not its
  slower processor.
- **Not the shipping toolchain.** The release package uses stable Rust.
- **No soak test.** The longest conversation was two minutes of messages, sent without waiting.
- **The pipe is a Unix socket to a fake engine**, not Podman. The network to the device isn't included. Either would add
  the same delay to both sides.
- **No imports is tested. Tools and sign-in files aren't**, for the reason in
  [What doesn't fit](#what-doesnt-fit), item 1.

## Next

1. Merge the capability fields with the shared declaration from
   [#309](https://github.com/StevenBuglione/wordperch/issues/309), then put the world in the SDK with contract tests and
   a sample program.
2. Add the method list and the secret check from [What doesn't fit](#what-doesnt-fit), with tests that a translator can't
   reach a sign-in file or enable a tool the task doesn't allow.
3. Move OpenCode first. It covers the shared ACP translator and has the most parts that stay in the server. Then Codex,
   then Claude.
