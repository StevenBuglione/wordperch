# Agent harness contract

**Part of [#310](https://github.com/StevenBuglione/wordperch/issues/310) and
[#308](https://github.com/StevenBuglione/wordperch/issues/308).** The contract runs today. OpenCode, Codex and Claude use
it, and a plugin can bring another program without a change to the server.

A harness plugin has a **recipe**, which describes the vendor's program and its sandbox, and a **translator**, which
turns WordPerch's requests into the program's messages and the program's replies into WordPerch's events. To write one,
start with `wordperch-plugin new agent-harness <name>` ([developer kit](plugin-kit.md)) and
[`plugins/samples/hello-agent`](../../../plugins/samples/hello-agent), a sample that needs no account.

This page has the contract first, then the measurements that settled its shape.

## The contract

[`plugins/wit/harness.wit`](../../../plugins/wit/harness.wit) holds the `harness-plugin` world:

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
- **One instance serves one session.** It keeps the session's state in its own memory and is dropped at the end.
- **WordPerch keeps the time limits** and ends the container if the program doesn't stop.
- **WordPerch owns the command line.** Each operation's arguments are in `plugin.json`. The translator never sees them.
- **WordPerch still does the rest.** It chooses and fences the passages, writes the prompts, checks quotes, applies
  consent and spending limits, and writes the receipt.

| Part | Where |
| --- | --- |
| Types the server uses | [`crates/harness-api`](../../../crates/harness-api) |
| Loading and limiting a translator | [`crates/plugins/src/harness.rs`](../../../crates/plugins/src/harness.rs) |
| Running a session, and the checks on each line | [`crates/providers/src/harness.rs`](../../../crates/providers/src/harness.rs) |
| Programs from any plugin | [`crates/providers/src/plugged.rs`](../../../crates/providers/src/plugged.rs) |
| SDK, its contract tests and the shared Agent Client Protocol translator | [`plugins/sdk/harness`](../../../plugins/sdk/harness) |
| WordPerch's own translators | [`wordperch-plugins/plugins`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins) |

### The `harness` section of `plugin.json`

- **`task`, `conversation` and `account`** each hold the `arguments` that start the program and the `protocol` it
  speaks. `account` is the command that says who is signed in.
- **`protocol`** lists what the translator may write:
  - `NOTHING`: no input at all.
  - `PROMPT`: the request's text, once, then the end of input.
  - `LINES`: JSON messages. Each must match one of the listed shapes, in which `$text`, `$action`, `$number`, `$id`, `$refusal` and `$allowance`
    are the only parts that may vary, and `?` marks a field that may be left out. Sandbox, tool and MCP fields are
    fixed values here.
- **`supply`** is for a program WordPerch doesn't ship a recipe for: its name, vendor and terms, the vendor's https
  download and SHA-256 or SHA-512 for each processor, the hosts it may reach, its limits, the tasks it offers and how
  readers sign in. Claude, Codex and OpenCode have no `supply`. Their [recipes](agent-recipes.md) are signed separately.
  Since plugin API 2.2 (`"apiMinor": 2`) it may also have:
  - `files`: JSON files WordPerch writes into the reader's volume before each sign-in, model list and answer, such as the
    program's settings. The program can't keep a change to them between runs.
  - `disclosure`: what the reader must read and agree to before connecting, whether they must be 18 or older, and where
    they remove the program's access. See [agreements](#agreements).
- **`models`**, also since 2.2, starts the program to list the models the signed-in reader may choose, with their real
  names. The list is kept for 12 hours per reader and forgotten at sign-out. Without it, readers can't choose a model for
  a `supply` program.

### Allowing one of WordPerch's tools

Since plugin API 2.4 (`"apiMinor": 4`), a `LINES` shape may hold `$allowance`, for a program that asks before it runs
each tool. It stands for the program's own "allow once" choice, and the server fills in the check itself:

- the request is an ACP `session/request_permission` the program just made, and the reply has its id;
- its `toolCall` names a tool WordPerch offered for this task, as `mcp_<server>_<tool>`, or as `call_mcp_tool` with that
  `ServerName` and `ToolName` in `rawInput`. A title is never read;
- the request offers exactly one `allow_once` choice, and it is the one chosen. "Always allow" is never sent.

Each request can be allowed once. Any other line with `$allowance` is refused like a line the manifest doesn't list, so a
faulty translator can't let a program run a tool of its own.

### Keeping tool results whole

Some programs cut a long tool result before their model sees it. Since plugin API 2.6 (`"apiMinor": 6`), `toolResultBytes`
names the longest result, in bytes, that the program passes on whole, from 4,096 to 1,000,000. `get_chapter` then hands a
chapter over in pieces that fit, counted after JSON escaping, and `recap` keeps its excerpts short enough. For every
program, a chapter with more pieces lists in `rest` where they start, so a model can ask for all of them in one step.

### A program that speaks first

Since plugin API 2.7 (`"apiMinor": 7`), `opens` says that a typed line sent right after the voice has started is answered
aloud, before the reader has said anything. It needs a `conversation` and doesn't go with a `terminal`, which takes no
typed line. WordPerch uses it to [open a call with a recap](voice-agents.md#a-conversation-with-a-purpose). Without it the
reader speaks first.

### Showing what the program is thinking

Since plugin API 2.3 (`"apiMinor": 3`), `task` and `conversation` may each say in `thinking` what the program shows of its
thinking ([#218](https://github.com/StevenBuglione/wordperch/issues/218)):

| `thinking` | Meaning | What the reader's app is told |
| --- | --- | --- |
| `FULL` | The model's own thinking | `source: "raw"` |
| `SUMMARY` | A summary the provider writes | `source: "summary"` |
| `STEPS` | No words, only the tools it used | Only the steps |

The translator sends it as `reasoning` pieces while the program works, with `last` at the end of a block, and `support()`
says `reasoning: true`. In a conversation, thinking belongs to the work behind a spoken question. It counts only between
`work` started and `work` finished, and WordPerch drops it at any other time and after an interruption. The steps need
nothing from the plugin: WordPerch reports them itself when its tools are called.

- **Say only what is true.** Pass on what the program documents as thinking or as a summary of it, unchanged. Never write
  it yourself. A summary declared as `FULL` tells the reader something false.
- **A plugin built before 2.3 keeps working.** A task whose `support()` says `reasoning` counts as `FULL`, as before. A
  conversation counts as `STEPS`. [`crates/plugins/tests/kept_packages.rs`](../../../crates/plugins/tests/kept_packages.rs)
  runs two packages that were built with the 2.2 kit.
- **After Stop, send nothing but the end.** The contract tests feed the rest of the program's lines after a stop.
- **What the reader sees is checked first.** See [thinking and the reader's place](../intelligence/ai-tasks.md#thinking-and-the-readers-place).

What WordPerch's own plugins declare, and where the message shapes come from:

| Program | Form | Source |
| --- | --- | --- |
| Claude Code | `SUMMARY`, tasks | `stream_event` lines with `thinking_delta`, from Claude Code's [headless](https://code.claude.com/docs/en/headless) and streaming pages. The API documents a thinking block as a summary, or as empty. The plugin starts the program with `--include-partial-messages`. From 2.1.312 on, the server adds `--thinking-display summarized`, because newer models otherwise send thinking without its words. The plugin's setting `showThinkingSummaries` is documented for interactive sessions only. Redacted and empty thinking is ignored. |
| Codex | `SUMMARY`, tasks and voice | The `reasoning` item of `codex exec --json`, whole, and `item/reasoning/summaryTextDelta` of the app server, in pieces, both from Codex 0.180.0's source. `item/reasoning/textDelta` is the raw reasoning and is never passed on. |
| Antigravity | `SUMMARY`, tasks | `agent_thought_chunk` of the Agent Client Protocol. Google documents what its models return as thought summaries. |
| OpenCode | Not declared, so `FULL` | `agent_thought_chunk`, which the protocol calls the agent's internal reasoning |

**No real program has shown its thinking yet.** In the live chats of December 26, 2026 Claude Code 2.1.337 thought and
sent empty text, before the server added the option. ChatGPT didn't think at all. The next live run the owner approves
has to confirm that the text arrives, and that it is what the table says.

**Why the server adds Claude's option, not the plugin.** A plugin's arguments can't depend on the program's version, and a
program refuses an option it doesn't know. The server knows the version it is about to start
([`session.rs`](../../../crates/providers/src/claude/session.rs)). A plugin that names the option itself keeps its own value.

**What it costs.** Anthropic says the setting changes neither what the model generates nor what is billed. It also says an
answer starts sooner when the words are left out, and gives no figure. Claude Sonnet 5.6 and Opus 5.6 send a summary only
once that stretch of thinking has ended.

### A program that talks only in its terminal

Some programs offer live voice only inside their own terminal screen, on the sound device of the machine they run on. A
harness with a `terminal` part and a `supply` runs its `conversation` under WordPerch's
[terminal helper](../../../tools/dev/opencode/terminal). The helper is the container's first process. It gives the
unmodified program a terminal and a sound device, and exchanges JSON lines with the translator.

| Field | Meaning |
| --- | --- |
| `keys` | The only text that can be typed, by name. `start` and `stop` are required. No message can carry other text. Only `start` may hold Enter: WordPerch types Escape for `stop` and drops any other key with Enter, because Enter can approve a prompt. |
| `status` | The command the program runs when its state changes, and where that JSON has the state, version, permission question and transcript path. Nothing else in it leaves the container. |
| `phrases` | Exact words on the screen, only for what the status doesn't say: voice started, stopped or refused |
| `pages` | Screens the program may show before it's ready, such as a welcome page, with their exact words and the one key that ends each. At most one has a `box`, which belongs to [`supply.question`](#a-question-the-vendor-asks). |
| `record`, `play` | The sound tools the program starts. The helper answers to those names, takes any rate and resamples to 24 kHz. |
| `patienceSeconds` | How long to wait for the program before giving up with a plain message |
| `environment`, `files`, `rules` | What a conversation adds to the program's surroundings. The files get `$toolsUrl` and `$toolsToken`, and are put back when the conversation ends. Since plugin API 2.4 (`"apiMinor": 4`) a field whose whole value is `$voice` gets the picked voice, and is left out when there is none. |

The version in the status must be the one in `supply`. Another version ends the conversation. While the program speaks,
its microphone is silent. The reader interrupts by tapping. A permission it asks for is refused
with Escape, and the conversation goes on. If the prompt stays, the program is ended.

**Guarding a program's tools.** Since plugin API 2.5 (`"apiMinor": 5`) a plugin can put hooks into the program's own settings through `files`. The helper answers
three commands: `wordperch-guard` before a request to the model, `wordperch-allow` before a tool and `wordperch-used` after
one. The last two take the JSON pointer of the tool's name and the names that may run. Every other name is refused. When a
plugin's files hold `wordperch-allow`, the server also makes the helper check that the hooks were loaded before it presses
`start`, and that they ran before a tool did. The reply format is Antigravity CLI's, and so are the log line and the
folders the server passes on, in `crates/providers/src/harness/starting.rs`. A second program needs its own.

**A state a start passes through.** A program may report `authenticating` for a moment at every start, while it reads its
saved sign-in. The server, not the plugin, decides when that means signed out, because a translator has no clock. It keeps
the state from the translator and passes it on only when it has lasted 15 seconds, or when the program never gets ready
while it is in it. The installed helper gives up after `patienceSeconds` of a still screen, which can come first. During a
talk the state ends nothing by itself: the translator hears of it when voice ends. Any other unknown state is waited for
in the same way as before, until the helper gives up. A plugin may list `authenticating` as signed out.

**The pause before a key.** The server waits three seconds after the program is ready before it presses `start`. A program
may learn only after its sign-in whether the account has live voice, and an earlier command could be refused.

If the program still answers `live_mode_unavailable`, the server closes it and starts it once more, with a pause of seven
seconds. The log then shows the steps of both starts. A second refusal, or any other, ends the start. The pause has to stay
under `patienceSeconds`, because the helper gives up on a screen that stays still that long before the key is pressed.

**What the log shows.** Every start writes its steps to the server's log with the seconds since the program started, as
`a step of a terminal's voice`: each state, page, key press, voice on, microphone and speaker opened, the reader's first
sound, the first words and the program's first sound. A failure is the last step. Only names are written, never the
program's report, its screen or the conversation. A state that isn't a plain name is logged as `unnamed`.

The server adds the refusals it knows to the manifest's `phrases.refused` and logs them as `failed refused` with a name:
`account_or_plan`, `location`, `live_mode_unavailable`, `no_language_server`, `microphone`, `speaker` or `conversation_not_started`. They are
`SENTENCES` in `crates/providers/src/harness/starting.rs`. A plugin can list its own, which are logged as `other_words`.

The SDK's `Call<T: Talker>` is the translator for this format. A plugin adds only what the program's states and
transcript lines mean.

`ownerOnly` limits a program's voice to one account. It has a `reason`, shown beside the switch, and one to eight
`points` to agree to. The server refuses everyone except the reader who turned it on with
`PUT /api/v2/admin/voice/owner/{agent}`, records which points were agreed to and turns the voice off if they change.

### How a new helper reaches an installed program

The helper ships with the server and is copied into the program's image,
whose label records its checksum. When a server starts and its own helper has another checksum, it builds the image again
from the vendor's file it already verified. It downloads that same file again only if the saved one is gone. The admin does
nothing, and Claude's launcher is brought the same way.

- The program's version, download and plugin must be the installed ones. If a newer version waits for the admin, the helper
  comes with that update.
- If someone is using the program, the server tries again every 15 minutes. A running talk or chat keeps its image.
- The new image must pass its check first. If it fails, the working image stays, and the server tries again a day later or
  at its next start.
- Sign-ins, answers to the vendor and voice permissions aren't in the image, so they stay.
- An admin who went back to the image before keeps it until they choose **Update**.
- With `WORDPERCH_AGENT_UPDATES=manual` nothing is rebuilt by itself. **Update** brings the helper.

### How much of the plan is used

Some programs say how full the signed-in plan is. A translator can pass that on with a second, optional interface, [`plugins/wit/plan.wit`](../../../plugins/wit/plan.wit):

```wit
reported: func() -> option<allowance>;    // percent used, and when that limit starts over
```

- **It stays optional.** The server looks for `plan` beside `harness` when a session starts. A plugin without it loads and answers as before, and a server that doesn't know it ignores it. So it needs no newer `apiMinor`.
- **It is asked once**, when a session ends. A translator reports the fullest limit the program named, or nothing.
- **What it does.** The number is kept with the answer's task. From 80 percent, [notes that write themselves](../intelligence/notebook.md#how-much-it-may-use) rest until that limit starts over, for a day at most. Nothing the reader asks for is held back.

Only Claude's plugin has it, since 1.1.3. Claude's program names the share in `rate_limit_event`. ChatGPT's program said nothing about limits in the notes trial.

### Agreements

A disclosure is enforced by the server, not the screen. Until the reader agrees, the account shows as signed out, and a
sign-in and every task are refused with `<provider>_agreement_required`. `POST /api/v2/me/ai/{provider}/agreement` takes
the `version` the reader was shown, which is the SHA-256 of the program's name, vendor and disclosure, and `adult`. An
older version is refused with `agreement_changed`, and a missing `adult` with `adults_only` where it is needed. The answer
is kept in `reader_ai_agreement`. A changed disclosure asks again, and a confirmed sign-out deletes the answer. A TV can't
agree for a reader.

### A question the vendor asks

Some programs ask something on their own first screen, such as whether the vendor may use the conversations. The answer
is the reader's. `supply.question` holds what the page says, its links, and the choice with a sentence about where it
applies. WordPerch shows it after the sign-in with the choice off. `POST /api/v2/me/ai/{provider}/answer` keeps the
answer in `reader_ai_answer`, and voice is refused with `voice_question_waiting` until there is one.

The helper then answers the program's page with exactly that answer. It checks the page's words, makes the box match,
checks that nothing else changed and that the button has the focus, and reads the box again right before it presses the
button. If any of this can't be confirmed, or a screen isn't in `pages`, the start ends within seconds. The reader gets a
plain message, and the server's log gets the page's name and the check that failed, never what the screen showed.

A button with the focus may lose its brackets: Antigravity shows `[Done]` as ` Done ` in reverse. So the server tells the
helper to look for `button` and `others` by the word inside the brackets. If the focus can't be confirmed, a newer helper
also reports what each key changed, and the server logs it as `after down box-changed other-signed`. The names are `box`,
`other` and `button`, with `gone`, `changed` or `signed`. Until an installed program has
[the newer helper](#how-a-new-helper-reaches-an-installed-program), it logs only the failed check.

| State | Meaning |
| --- | --- |
| `waiting` | Not answered in WordPerch |
| `given` | Answered. It is passed on at the first conversation and can still be changed. |
| `passed` | The program took it. WordPerch can't change it any more. |
| `elsewhere` | The program became ready without asking, because the account already holds an answer. WordPerch shows no choice of its own. |

Signing out deletes the answer. So does restoring a backup, because an older answer could be a yes that was taken back.
A changed page or question asks again.

### WordPerch's tools and the conversation

Since contract revision 2, two things are required of every agent harness:

- **It connects WordPerch's tools.** `task.tools` holds the address, the token and the names of WordPerch's
  [tools for the turn](mcp.md#chat-turns-215). `harness.task` must pass `$toolsUrl` and `$toolsToken` to the program, in
  its arguments or in a message. A manifest that doesn't is refused.
- **It passes the whole prompt on.** WordPerch owns each conversation. Every turn starts a fresh program and gives it the
  book, the conversation so far with the model that wrote each answer, the passages, and the new message. No program
  resumes a session of its own, so changing models between two messages loses nothing. Long conversations keep the first
  message and the newest ones. The prompt says how many are left out, and `read_conversation` reads them.
  A chat about a book also gets [what the reader's other chats about it settled](../intelligence/book-space.md).

A program with a voice can have the agent of the same thread work [behind it](../intelligence/live-show.md). It then gets
the same tools and the conversation so far, and must stop the agent's turn when WordPerch says the reader interrupted.

The contract tests in the SDK check both, for WordPerch's own Claude, Codex and OpenCode plugins too.

The program reaches the tools through a small bridge container on its own internal network. The bridge passes each call to
the server over standard input and output, so no agent gets a route to the server.

### Which of the program's lines are accepted

A translator refuses any line that could mean a tool WordPerch didn't allow. It accepts a form only once we know what it means. These forms came from the first live chats, on December 23, 2026 ([#227](https://github.com/StevenBuglione/wordperch/issues/227)). The stand-ins now send them too.

| Program | Form | Why it is accepted | What stays refused |
|---|---|---|---|
| Claude Code 2.1.337 | A `user` line marked `isSynthetic`, with text parts only and no parent tool | The model may answer in words before it calls `StructuredOutput`. Claude Code then sends this line. WordPerch ignores its words. | The same line without the mark, inside another tool, or with any other part |
| Claude Code | `tool_progress` for a call already made | Claude Code documents it as a sign that a tool is still running | Progress for a call WordPerch hasn't seen |
| Claude Code | `system` and `rate_limit_event` lines after the result | They carry no answer. The rule for `system` lines is the same as before the result. | Anything else after the result |
| Codex 0.180.0 | `tool_call` named `exec`, started and then completed with the same id | Code Mode runs a script, and the script calls WordPerch's tools. Each of those calls still arrives as an `mcp_tool_call` of its own. | Any other `tool_call`, a completion without its start, or a second start |
| Codex 0.180.0 | `tool_call` named `wait`, completed, after an `exec` | Code Mode's other half. The model calls it when a script takes longer than ten seconds. | A `wait` with no script before it |

**What Codex's `exec` can hide.** This comes from [Codex's source at `rust-v0.180.0`](https://github.com/openai/codex/tree/rust-v0.180.0/codex-rs). No live test checked it.

- `codex exec` starts a `tool_call` named `exec` only for Code Mode's own tool (`event_processor_with_jsonl_output.rs`). Codex reserves the names `exec` and `wait` while Code Mode is on (`spec_plan.rs`). Its shell tool is called `exec_command`, and a command that runs shows up as `command_execution`.
- The script runs in a bare V8 engine without files, network or processes. It can only call the tools Codex offers it.
- A shell command, a file change, an image, a web search or another server's tool gets a line of its own even inside a script, and WordPerch refuses it.
- A few of Codex's own tools get no line of their own inside a script, such as goals and reading another server's resources. So the plugin turns off apps, plugins, goals, image viewing and image generation as well as the shell. As far as we found, what can still run unseen is reading Codex's bundled skill files, the clock and the resources of WordPerch's own server.
- App Server has no item for the script, so live voice sees only the calls inside it. Its rules didn't change.

**When a line is refused.** The server's log names the program and the form, such as `user/text` or `tool_call/view_image`. A name that isn't a plain identifier is logged as `unnamed`, and a tool name Codex isn't known to use as `another`, so WordPerch's own plugins never put the program's words in the log. Look for "an answer ended early". The activity records never keep the sentence itself, because another plugin could write anything in it. They keep the name the server finds for it in a list, and which setting was open when Claude started with more than WordPerch allows. See [Diagnostics](diagnostics.md).

### What stops a hostile translator

App Server and the Agent Client Protocol take their sandbox, tools and MCP servers from messages, and the translator
writes those. So the server doesn't rely on it:

| Attempt | Result |
| --- | --- |
| Write a message the manifest doesn't list, or change a fixed field | The session ends before the program sees it |
| Use one of WordPerch's tools | Allowed on every task, and reported with `used-tool`. |
| Use any other tool | The task fails. |
| Reach the network or a file | Impossible. The component has no imports. |
| Add a host, memory, a process or a volume | Impossible. They come from the manifest the owner approved. |
| Start another file | The SHA-256 is checked when the image is built, and the image again before each start |
| Show a stored sign-in | For Codex, whose sign-in WordPerch holds, a line that contains it ends the session. See the limit below. |

[`crates/server/tests/harness_plugin.rs`](../../../crates/server/tests/harness_plugin.rs) runs the sample from
installation to answer, and tests these limits with a stand-in for Podman.
[`crates/plugins/tests/harness_contract.rs`](../../../crates/plugins/tests/harness_contract.rs) has the translator that
misbehaves on request.

### Where WordPerch's own connectors are

The Claude, Codex and OpenCode translators ship as reviewed packages on the [shelf](plugin-marketplace.md#the-shelf), not in the server binary. One runs only while its plugin is installed and on.

### Who may add a program

- A plugin WordPerch didn't sign runs only while the owner's **developer plugins** setting is on. Turning it off stops
  the program at once.
- The owner approves the plugin after seeing the program, its vendor, its download addresses and its hosts. The program
  is downloaded only after the owner also accepts the vendor's terms, under **Admin → AI and X-Ray → AI program
  downloads**.
- Both places say that WordPerch hasn't reviewed the program and that the owner is responsible for following the
  vendor's terms. Readers see that it isn't reviewed before they consent.
- Private books, consent, spoiler limits and the sandbox are the same as for WordPerch's own programs.

### Sign-in

WordPerch runs the program's own sign-in, from data in the manifest or recipe. The translator isn't loaded for it.

| | Claude | Codex | A plugin's program |
| --- | --- | --- | --- |
| Command | `auth login --claudeai` | `login --device-auth` | `signIn.arguments` |
| Address to show | On Anthropic's hosts | On `openai.com` or `chatgpt.com` | On `signIn.host` only |
| How it finishes | The reader pastes a code | The reader enters a short code there | `PASTE_CODE`, `DEVICE_CODE` or `NONE` |
| Where the sign-in lives | The reader's volume | `auth.json`, sealed in the vault | The reader's volume |

OpenCode's sign-in is an OpenRouter key or OAuth, which WordPerch handles without the program.

### What stays in the server

- **OpenCode's usage, cost and generation id** come from the key relay, not the program. The relay, the reader's key, the
  free-models rule and spending limits belong to the OpenRouter account.
- **Claude's refreshed sign-in** is written back by a launcher WordPerch wraps around the program.
- **Failure codes for the three existing providers**, such as `claude_signed_out`, stay in the public API because
  released apps know them. They are made in one place,
  [`providers/codes.rs`](../../../crates/providers-api/src/codes.rs). Any other program gets a general code.
- **The switches for the three existing providers** keep their names in the settings API for the same reason.

### Limits

- **A plugin's program holds its own sign-in**, in a volume only that reader's sessions use. WordPerch doesn't know the
  secret, so it can't look for it in a line. The translator can't send it anywhere, and an answer is shown only to that
  reader, but the program itself can reach the hosts the owner approved.
- **Readers can't choose a model** for a plugin's program yet.
- **A program that isn't static needs its libraries listed** in the manifest, with their checksums.
- **Codex says nothing about an interruption.** It keeps generating the stopped answer. WordPerch drops late words and
  audio by the answer's number ([measurements](voice-agents.md#stopping-an-answer)). If Codex leaves out `itemId`, an
  answer that hadn't started when the reader stopped it can't be told from the next one.
- **No vendor's program has run through this in a test.** The tests use stand-ins that need no account. The real programs
  need the owner's approval ([#310](https://github.com/StevenBuglione/wordperch/issues/310)).

## Why the translator is WebAssembly

**The translator is a WebAssembly component, with one instance for each session.** On December 21, 2026 it took 2.4
times as long as the same code compiled natively, but that is 5.0 µs instead of 2.1 µs for the median message. With 32
live conversations, 99% of messages took under 35 µs. The shortest audio frame in our tests lasts 20,000 µs, so 99%
of messages use less than 0.2% of it. No frame finished after the next one was due.

- **A broken translator ends only its own session.** One that traps, loops, fills its memory or returns too much is
  dropped, and WordPerch gives a plain failure. Other sessions carry on.
- **Late audio is dropped twice**: by the translator, and by WordPerch from the answer's number.
- **This settles speed and isolation, not trust.** For that, see
  [What stops a hostile translator](#what-stops-a-hostile-translator).

## Measurements

These were taken with a prototype, a 144 KB component that spoke the Codex App Server's voice protocol both ways. Its
code is now part of [`wordperch-plugins/plugins/wordperch-codex`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wordperch-codex). The
benchmark compared it with the native adapter, so it was removed with that adapter. It is in the history at
`895b04ee0`, as `crates/server/benches/harness_translator`.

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

### Against the native adapter it replaced

Here the real `codex::realtime::Realtime` and the Wasm session each drive a stand-in App Server through the container
process pipe. The time runs from sending 20 ms of audio to hearing the stand-in's reply, with 32 sessions, in two rounds
each.

| | p50 | p95 | p99 | max |
| --- | --- | --- | --- | --- |
| Native adapter | 58 and 61 µs | 102 and 103 µs | 145 and 148 µs | 2.94 and 5.15 ms |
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

## Limits of this evidence

- **A stand-in, not Codex.** No account, network, microphone or vendor program was used. The message shapes come from
  the native adapter and its tests. Real timing, audio chunk sizes, `itemId` values and handoffs are unchecked.
- **Voice only.** It has the smallest and most frequent messages. The other programs weren't timed.
- **One fast desktop**, shared with other builds. Two worker threads imitate a small server's thread count, not its
  slower processor.
- **Not the shipping toolchain.** The release package uses stable Rust.
- **No soak test.** The longest conversation was two minutes of messages, sent without waiting.
- **The pipe is a Unix socket to a fake engine**, not Podman. The network to the device isn't included. Either would add
  the same delay to both sides.
