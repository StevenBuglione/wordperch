# Hello Assistant: a WordPerch reading assistant plugin

This guide is for the coding agent building this plugin. Follow it from top to bottom. It was written by
`tools/plugin-kit/new assistant hello-assistant` ([#110](https://github.com/StevenBuglione/wordperch/issues/110)), and the
folder you are in already builds, passes its contract and runs on today's server:

```bash
./gradlew :plugins:samples:hello-assistant:test
```

Run that after every change. Use `tools/dev/gradlew` on the NixOS workstation. When it passes, the assistant does
what WordPerch needs. When it fails, the message names the rule.

## What this plugin is

A reading assistant writes study questions and chapter summaries for passages of a book, on a model the owner
chooses. WordPerch (called **core** below) runs it like any AI provider. Core picks the passage, checks the owner's
grant and, for a remote model, the reader's consent. It checks every quote against the passage again and writes the
receipt. The assistant sees one passage at a time. It never sees the reader, the rest of the book or the library.

| File | What it is | Change it? |
|---|---|---|
| `src/main/kotlin/.../HelloAssistantModel.kt` | The one call the assistant makes to its model. `FirstSentence` needs no service. | Write a client that implements it. |
| `src/main/kotlin/.../HelloAssistantAssistant.kt` | The `ReadingAssistant`: prompts, parsing and the quote check. | Yes: prompts and destination. |
| `src/main/kotlin/.../HelloAssistantPlugin.kt` | The entry point. It adds the assistant to the server's reading assistants. | When you add settings. |
| `src/main/resources/META-INF/wordperch/plugin.json` | The manifest that owners approve. | Yes: author, description, permissions, settings. |
| `src/test/kotlin/.../StandInModel.kt` | A stand-in for the model that can also go offline or stall. | Make it answer as the real model does. |
| `src/test/kotlin/.../HelloAssistantContractTest.kt` | Runs `ReadingAssistantContract` against the assistant and the stand-in. | Never weaken it. Add tests beside it. |

## Steps

1. **Choose the model and where it runs.** A model on the owner's own machine is `Destination.LOCAL`. A hosted
   service is `Destination.REMOTE`, and readers are asked for consent before any passage is sent.
2. **Add settings** for what the owner must enter, such as the model server's address or an API key. Declare them
   in plugin.json's `settings`, giving a key `"type": "SECRET"`. Read them in `HelloAssistantPlugin.start` with
   `context.settings["key"]`. Never put a key in code or in plugin.json.
3. **Write the model client.** Add a class that implements `HelloAssistantModel` and calls the model over HTTPS, only to
   the hosts in plugin.json's `network:` permissions. Throw `java.io.IOException` when it can't be reached. Then
   construct it in `HelloAssistantPlugin.start` in place of `FirstSentence`.
4. **Make the stand-in match** the real model's reply shape. Use synthetic text only.
5. **Run the contract** (`./gradlew :plugins:samples:hello-assistant:test`) until it passes.
6. **Fill in plugin.json**: `author`, a `description` that says where passages go, `text:read`, and the exact
   `network:` hosts. Then run `tools/plugin-kit/check plugins/samples/hello-assistant`.
7. **Build the JAR** with `./gradlew :plugins:samples:hello-assistant:jar`, then sign and install it as described below.

## The contract

`ReadingAssistant` lives in `plugins/api/src/main/kotlin/wordperch/plugin/api/Extensions.kt`. The server adapts it to
the AI provider contract in `services/server/.../plugins/PluginProviders.kt`. In short:

- **Grounding.** Every quote is copied exactly from the passage. Core drops a question or summary whose quote isn't
  in the passage word for word. The template refuses it first, so the reader never sees an invented citation.
- **An id and model the server accepts.** `id` is 1 to 40 lowercase letters, digits and dashes. `model` is 1 to 80
  letters, digits and `_.:-`. The server ignores an assistant that breaks either rule.
- **An honest `ready()`.** It answers false when the model can't be reached, and never throws.
- **Cancellation.** When core cancels a call, stop the model request and rethrow `CancellationException`. The
  assistant must stay usable.
- **Failures.** Throw an exception whose message never carries the passage, the model's output or a key. Core shows
  the reader a plain "unavailable".

## Forbidden

The contract and review catch most of these. Never write code that does them:

- **Logging or returning a secret.** Never log, print or put in an exception a key, a token, a passage or the
  model's output.
- **Reaching hosts outside the manifest.** Network access goes only to hosts listed as `network:` permissions. No
  redirects to other hosts. Nothing is downloaded and run, and no telemetry is sent.
- **Keeping or reusing text.** Never keep passages after a call, and never let one call's passage reach another's
  answer. Several readers may call at once.
- **Inventing citations.** Never make up a quote. Return less rather than something the passage doesn't say.
- **Using real data in tests.** Real accounts, real keys, real books and live model calls are forbidden in tests.

## Sign and install

- **For your own server, today:** in WordPerch, open Admin → Plugins and upload `build/libs/hello-assistant.jar`. The owner
  sees `text:read` and any `network:` hosts, approves them, and fills in the settings. The assistant then appears
  among the reading providers, and each reader's use of it follows the owner's per-provider grants.
- **Through a registry** ([#95](https://github.com/StevenBuglione/wordperch/issues/95)), the owner adds a registry's
  index URL and trusts its publisher key. To publish:
  1. Make a key once with `java tools/plugins/SignPluginPackage.java keygen publisher.key`. Keep `publisher.key`
     outside the repository; never commit it.
  2. Sign the JAR with `java tools/plugins/SignPluginPackage.java sign publisher.key build/libs/hello-assistant.jar`. It
     prints the entry's `package` (`url`, `sha256`, `size`) and `signature` (`key`, `ed25519`). The signature is over
     `wordperch-plugin-package-v1:<sha256 in hex>`.
  3. Add an entry to the index (`"format": "wordperch-registry-1"`) with the same `id`, `version` and `permissions`
     as plugin.json, plus `name`, `description` and `publisher`. Set `"pluginApi": {"min": "1.7"}`, matching
     plugin.json's `api` and `apiMinor`.

  The server refuses a package whose hash, signature, id, version or permissions differ from the entry. It also
  refuses one that needs a newer plugin API than it has. `docs/v2.0/platform/plugin-publishing.md` has the full
  format. A registry plugin serves a reader only once
  that reader turns it on.
- **A plugin an agent builds is the owner's responsibility.** Say so in the description if you publish it.

## Checklist

The contract suite enforces these. Each line names the test that fails when the rule is broken.

- [ ] The id and model are ones the server accepts (`theIdAndModelAreOnesTheServerAccepts`).
- [ ] A study question quotes the passage exactly (`aStudyQuestionQuotesThePassageExactly`).
- [ ] A chapter summary quotes the passage exactly, in each language asked for (`aChapterSummaryQuotesThePassageExactly`).
- [ ] An unreachable service is not ready, and fails without repeating the passage (`anUnreachableServiceIsNotReadyAndFailsWithoutThePassage`).
- [ ] Cancelling stops the call and leaves the assistant usable (`cancellingStopsTheCallAndLeavesTheAssistantUsable`).
- [ ] Calls at the same time never mix their passages (`eachCallIsIndependent`).
- [ ] plugin.json passes `tools/plugin-kit/check` (`ManifestTest`).

Beyond the suite, check these yourself:

- [ ] The destination, the description and the `network:` hosts say truthfully where passages go.
- [ ] Keys are `SECRET` settings, never in code.
