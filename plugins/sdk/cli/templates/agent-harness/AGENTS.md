# __label__: a WordPerch agent harness plugin

{{opening}}

## What runs today

An agent harness plugin lets WordPerch answer reading tasks with an AI vendor's **own program**, such as a command-line
agent. It has two parts:

- **`harness` in `plugin.json`** says which program to run, where the vendor publishes it, and what it may reach.
  WordPerch downloads it, checks it, builds a sandbox image from it and starts it.
- **The translator in `src/lib.rs`** turns WordPerch's request into the lines the program reads, and the lines it prints
  into WordPerch's answer. It is a state machine. It has no files, network, clock or log.

This kind **runs today**. WordPerch's own OpenCode, Codex and Claude connections are harness plugins. As generated, the
tests pass against a pretend program, but no real program is behind the addresses in `plugin.json`. Put yours there.

| File | What it is | Change it? |
|---|---|---|
| `src/lib.rs` | The translator. | Yes: your program's messages. |
| `src/stand_in.rs` | A pretend program for the tests. | Yes: make it answer as your program does. |
| `plugin.json` | What owners read and approve, and how the program is supplied and started. | Yes: all of `harness` and `data`. |
| `Cargo.toml` | The crate. | Only to add a dependency. |

## The vendor's rules come first

Run the vendor's own, unmodified program, and let the reader sign in with the program's own sign-in. Never write a
replacement client, never ask for a password or a token, and never copy sign-in files. Read the vendor's terms and put
their address in `terms`. Owners see it before they approve, and they are told that WordPerch hasn't reviewed the
program and that following the terms is their responsibility.

## Steps

1. **Find how the program answers one request without a terminal.** It should read the request on standard input and
   print JSON lines. Turn off its own tools, its saved history and its own updates.
2. **If it speaks the Agent Client Protocol**, delete the translator and use the SDK's:
   `wordperch_harness::translator!(wordperch_harness::acp::Acp);`
   `Acp` expects the model and instructions in the program's own settings. For a program that takes them in the protocol,
   wrap `Acp::over_the_protocol` instead: it sends the instructions first, picks and confirms the model, lists models and
   refuses to start in a mode you don't name. [`wordperch-plugins/plugins/wordperch-antigravity`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wordperch-antigravity) does this.
3. **Fill in `harness.task`**: `arguments` starts the program. `$model`, `$instructions` and `$schema` are filled in. Put
   an argument that may be missing in a list of its own, such as `["--model", "$model"]`.
   **Connect WordPerch's tools.** Every task must get them, or the plugin is refused. Put `$toolsUrl` and `$toolsToken`
   where the program reads its MCP servers: in `arguments`, or in a message built from `task.tools`. The server is
   Streamable HTTP and wants the header `Authorization: Bearer <token>`. Allow those tools without asking anyone, and call
   `replies.used_tool` with a name from `task.tools.names` when the program uses one.
4. **List every message you send** in `protocol.lines`. WordPerch ends the session on any other. `$text` stands for the
   request's text, `$number` for a number and `$id` for a message id. A name that ends in `?` may be left out.
   Send `task.prompt` whole. WordPerch keeps the conversation, and the prompt holds it, so a reader can change models
   between two messages and the next one carries on. Never resume a session the program saved itself.
5. **Fill in `harness.supply`**:
   - `downloads`: the vendor's own https address and the file's SHA-256 (or `sha512`, if the vendor publishes only that), for `linux/amd64`, `linux/arm64` or both. The
     sandbox image holds nothing else, so a program that isn't static also needs `libraries`.
   - `archiveMember`: the program's file name, if the download is a `.tar.gz`.
   - `hosts`: every host the program needs, and no other. It can't reach anything else.
   - `tasks`: `ask` wants prose. `explain`, `quiz`, `recap`, `xray` and `word` want JSON that fits `task.schema`. Offer
     them only if the program can hold an answer to a schema.
   - `signIn`: `NONE`, `PASTE_CODE` (the program prints an address, and the reader pastes a code back) or `DEVICE_CODE`
     (the program prints an address and a short code). Both name the `arguments` and the `host` of the sign-in page. Add
     `signOut`, and `harness.account` with a command that says who is signed in.
   - `files`: JSON files WordPerch writes into the reader's folder before each start, such as the program's own settings.
     Use them to turn off the program's tools and extra spending.
   - `disclosure`: what a reader must read and agree to before connecting, and whether they must be an adult. WordPerch
     shows it, keeps the agreement and asks again when the text changes.
   - `thinking`, in `harness.task`: what the program shows of its thinking. `FULL` is the model's own thinking, `SUMMARY` a
     summary the vendor writes, `STEPS` none. Needs `"apiMinor": 3`. With `FULL` or `SUMMARY`, set `reasoning: true` in
     `support()` and pass each piece on with `replies.reasoning(text, last)` as it arrives, unchanged. Never write thinking
     yourself, and never call a summary `FULL`.
   To let readers choose a model, add `harness.models`, which starts the program and lists them. `sha512`, `files`,
   `disclosure` and `models` need `"apiMinor": 2`.
6. **Fill in `data`**: what is sent, to whom, what is kept, and who pays.
7. Build, pack and check as below.

## The contract

`agent_harness_contract!` in `src/lib.rs` runs the SDK's contract tests against `src/stand_in.rs`. They check that:

- `plugin.json` and `support()` promise the same operations and tasks.
- Every task gets a whole answer, and streams if it says so.
- Only listed messages are sent.
- The program gets the address and token of WordPerch's tools, can use them, and fails if it uses any other tool.
- The program gets the whole prompt, which holds the conversation so far.
- A program that ends early, or prints something unreadable, is a failure and never an answer.
- Stopping ends the session as cancelled, and nothing but the end follows it.
- The program shows its thinking if, and only if, `plugin.json` and `support()` say so. Make the stand-in think if yours does.
- The account check, if there is one, says who is signed in.
- The model list, if there is one, has a name for each model.

## Build, pack and check

{{build}}

## Forbidden

Review catches most of these. Never write code that does them:

{{forbidden}}
- **Getting around the vendor.** No unofficial endpoints, copied credentials or changed programs.
- **Repeating what the program said in a failure.** `because("...")` takes your own short words. The program's text may
  hold the reader's address or a passage.
- **Hiding a failure.** Never finish with an empty or partial answer.

## Limits

The server holds a harness plugin to these. Breaking one ends that session, not the server:

- **The translator**: 16 MiB, and a short time for each line. Each session starts afresh.
- **The program**: the `limits` you declare, up to 2048 MiB and 256 processes. It runs as an ordinary user with a
  read-only system, its own `/profile` folder for each reader, `/tmp`, and only the hosts you list.
- **An answer**: 3 minutes.
- **Package**: 64 MiB; the manifest section 64 KiB. A harness plugin has no settings, storage or permissions.

## Sign and install

{{install}}

After approving the plugin, the owner also accepts the program's terms under **Admin → AI and X-Ray → AI program downloads**. Only then does
WordPerch download it.

## Checklist

Each line names the test or check that fails when the rule is broken.

- [ ] The SDK's contract tests pass (`agent_harness_contract`).
{{checks}}

Beyond the tests, check these yourself:

- [ ] `src/stand_in.rs` answers as the real program does. Record its real output once and compare.
- [ ] The SHA-256 is of the file the vendor publishes, and the version is the one the program prints.
- [ ] The program works with only the hosts you list, and with its own tools off.
- [ ] The author is named.
