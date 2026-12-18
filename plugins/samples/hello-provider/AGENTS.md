# Hello Provider: a WordPerch AI provider plugin

> **Retired: the Java plugin system.** This JAR sample and its guide are for plugin API 1, which the WebAssembly host
> replaced in [#269](https://github.com/StevenBuglione/wordperch/issues/269). They stay for the rollback to the Kotlin
> server until M10 removes them. Build new plugins with `tools/plugin-kit/new`, which makes a WebAssembly plugin with
> its own guide; this sample's WebAssembly version is `plugins/samples-rs/hello-provider`.

This guide is for the coding agent building this plugin. Follow it from top to bottom. It was written by
`tools/plugin-kit/new provider hello-provider` ([#110](https://github.com/StevenBuglione/wordperch/issues/110)), and the
folder you are in already builds and passes its contract:

```bash
./gradlew :plugins:samples:hello-provider:test
```

Run that after every change. Use `tools/dev/gradlew` on the NixOS workstation. When it passes, the provider does what
WordPerch needs from an AI provider. When it fails, the message names the rule.

## What this plugin is

An AI provider runs reading tasks for one reader at a time: Explain, Ask, X-Ray, Word, recaps and quizzes. WordPerch
(called **core** below) chooses and fences the passages. It also checks the owner's grants, the reader's consent and
limits, runs at most one task per reader, checks every draft and writes the receipt. The provider sends the passages
to its model and returns a draft grounded in them. It never sees the library, the database or another reader.

| File | What it is | Change it? |
|---|---|---|
| `src/main/kotlin/.../HelloProviderModel.kt` | The one call the provider makes to its model. `FirstSentence` needs no service. | Write a client that implements it. |
| `src/main/kotlin/.../HelloProviderProvider.kt` | The `IntelligenceProvider`: its declaration and `run`. | Yes: tasks, prompts, parsing. |
| `src/main/kotlin/.../HelloProviderPlugin.kt` | The entry point that `main` in plugin.json names. | Rarely. |
| `src/main/resources/META-INF/wordperch/plugin.json` | The manifest that owners approve. | Yes: author, description, permissions. |
| `src/test/kotlin/.../StandInModel.kt` | A stand-in for the model that can also go offline or stall. | Make it answer as the real model does. |
| `src/test/kotlin/.../HelloProviderContractTest.kt` | Runs `ProviderContract` against the provider and the stand-in. | Never weaken it. Add tests beside it. |

## Steps

1. **Decide where the text goes and who pays.** A model on the owner's own machine is `Destination.LOCAL`, with
   recipient and payer `local`. A hosted service is `Destination.REMOTE`, with that service as recipient, and readers
   are asked for consent. Write `DECLARATION.disclosure` in plain, true sentences. Readers see it on consent screens.
2. **Choose the account model.** The template is `AccountModel.NONE`. If each reader brings their own account, use
   `READER_SIGN_IN`, implement `ReaderAccounts`, and return it from `accounts`. The contract then tests sign-in,
   sign-out and that each reader uses only their own account. Use `READER_KEY` if each reader pastes a key that core
   keeps in their vault, or `HOUSEHOLD_KEY` for one owner key. For a provider whose sign-in is an OAuth device code,
   declare its endpoints in `deviceSignIn`. Core then runs the sign-in and keeps the tokens.
3. **Write the model client.** Add a class that implements `HelloProviderModel` and calls the model over HTTPS, only to
   the hosts in plugin.json's `network:` permissions. Throw `java.io.IOException` when it can't be reached. Keep
   `FirstSentence` for tests and demos.
4. **Make the stand-in match** the real model's reply shape. Use synthetic text only.
5. **Declare only the tasks you return.** For each task in `DECLARATION.tasks`, `run` must return its draft:
   `Draft.Explanation` for explain, `Draft.Answer` for ask, `Draft.Entity` for xray, `Draft.Definition` for word, and
   `Draft.StudySet` for recap and quiz. Anything undeclared is refused before the model is called.
6. **Run the contract** (`./gradlew :plugins:samples:hello-provider:test`) until it passes.
7. **Fill in plugin.json**: `author`, a `description` that says where passages go, and the exact `network:` hosts.
   Then run `tools/plugin-kit/check plugins/samples/hello-provider`.
8. **Build the JAR** with `./gradlew :plugins:samples:hello-provider:jar`, then sign and install it as described below.

## The contract

`IntelligenceProvider` and everything it uses live in `plugins/api/src/main/kotlin/wordperch/plugin/api/Intelligence.kt`.
The plan is `docs/v2.0/intelligence/provider-plugins.md`. In short:

- **Grounding.** Every quote and piece of evidence is copied exactly from a passage in the request, and every
  citation names one of them. Core runs `Grounding.check` on every draft and refuses what fails it. The template runs
  it first, so an invented quote fails here as `ProviderProblem.FAILED`.
- **Declared tasks only.** A task outside `declaration.tasks`, or a format the provider doesn't return, is refused
  with `ProviderProblem.UNSUPPORTED` before anything is sent.
- **Cancellation.** When core cancels the call, stop the model request and rethrow `CancellationException`. The
  provider must stay usable for the next task.
- **Failures.** Throw `ProviderFailure` with a `ProviderProblem`, such as `UNAVAILABLE`, `SIGNED_OUT`, `QUOTA`,
  `CREDIT` or `FAILED`. Its detail never carries passage text, model output, a code or a credential.
- **Usage.** Return the model's name in `Usage`, and token counts when the model reports them. Set `estimated` when
  you guessed them. Receipts show this to the reader.
- **Hosts.** A provider that sends passages off this server lists every host it contacts in `declaration.hosts`, and
  reports the ones it reached in `Usage.destinations`.
- **The stand-in.** The contract (`plugins/testing/provider-contract`) steers the stand-in: it counts what reached the
  model, makes it answer with a quote that isn't in the passage, takes it offline, and drops a reply. Keep
  `StandInModel` able to do each one. If a real model can't be steered that way, waive the check in the subject's
  `waived` with the reason, and expect review to ask about it.

## Forbidden

The contract and review catch most of these. Never write code that does them:

- **Logging or returning a secret.** Never log, print or put in a failure a key, a token, a sign-in code, a passage
  or the model's output.
- **Reaching hosts outside the manifest.** Network access goes only to hosts listed as `network:` permissions. No
  redirects to other hosts. Nothing is downloaded and run, and no telemetry is sent.
- **Sending more than the request.** Send only the request's passages and question. Never send the reader's ID, the
  book's title or anything from another request. Never keep passages after the task ends.
- **Inventing citations.** Never make up a quote. Return less rather than something the passages don't say.
- **Using real data in tests.** Real accounts, real keys, real books and live model calls are forbidden in tests.
- **Running agent programs on the host.** A provider that wraps a command-line agent runs it only in the managed
  container core builds from a `HarnessRecipe`, never as a process on the server.

## Sign and install

- **Where it runs today.** The server runs built-in AI providers today. Registering a provider from a plugin waits
  for provider registration ([#191](https://github.com/StevenBuglione/wordperch/issues/191), and the Wasm host,
  [#94](https://github.com/StevenBuglione/wordperch/issues/94)). Until then the plugin installs and starts, and the
  contract proves the provider. To serve readers on today's server, build a reading assistant instead
  (`tools/plugin-kit/new assistant <name>`).
- **For your own server:** in WordPerch, open Admin → Plugins and upload `build/libs/hello-provider.jar`. The owner approves
  its permissions before it starts.
- **Through a registry** ([#95](https://github.com/StevenBuglione/wordperch/issues/95)), the owner adds a registry's
  index URL and trusts its publisher key. To publish:
  1. Make a key once with `java tools/plugins/SignPluginPackage.java keygen publisher.key`. Keep `publisher.key`
     outside the repository; never commit it.
  2. Sign the JAR with `java tools/plugins/SignPluginPackage.java sign publisher.key build/libs/hello-provider.jar`. It
     prints the entry's `package` (`url`, `sha256`, `size`) and `signature` (`key`, `ed25519`). The signature is over
     `wordperch-plugin-package-v1:<sha256 in hex>`.
  3. Add an entry to the index (`"format": "wordperch-registry-1"`) with the same `id`, `version` and `permissions`
     as plugin.json, plus `name`, `description` and `publisher`. Set `"pluginApi": {"min": "1.13"}`, matching
     plugin.json's `api` and `apiMinor`.

  The server refuses a package whose hash, signature, id, version or permissions differ from the entry. It also
  refuses one that needs a newer plugin API than it has. `docs/v2.0/platform/plugin-publishing.md` has the full
  format.
- **A plugin an agent builds is the owner's responsibility.** Say so in the description if you publish it.

## Checklist

The contract suite enforces these. Each line names the test that fails when the rule is broken.

- [ ] The declaration is complete and consistent: valid id, tasks and disclosure; reader accounts exactly when each reader has one (`theDeclarationIsCompleteAndConsistent`).
- [ ] The stand-in drives every steered check, or the subject waives it with a reason (`everySteeredCheckIsDrivenOrWaived`).
- [ ] An undeclared task or another model is refused before anything is sent (`anUndeclaredTaskIsRefusedBeforeAnythingRuns`, `aModelTheProviderDoesNotServeIsRefusedBeforeAnythingRuns`).
- [ ] A model that can't write the format is sent nothing (`anUpstreamThatCannotWriteTheFormatSendsNothing`).
- [ ] With reader accounts: a signed-out reader runs nothing, and each reader uses only their own account (`aSignedOutReaderRunsNothing`, `eachReaderUsesOnlyTheirOwnAccount`). A malformed or refused code never connects and is never repeated (`aSecondLineOrRefusedCodeNeverConnectsAndIsNeverRepeated`).
- [ ] An explanation cites the passage exactly (`anExplanationCitesThePassage`).
- [ ] Each declared format comes back as its own draft, grounded in the passage (`eachDeclaredFormatIsGroundedInThePassage`).
- [ ] An answer with a quote that isn't in the passage fails (`anUngroundedAnswerFails`).
- [ ] A reply cut off after sending ends the task and is never sent again (`anInterruptedReplyIsNeverRetried`).
- [ ] Usage names the model, a reference reported at most once, and only declared hosts (`usageIsReportedForTheReceipt`).
- [ ] The reader's spend bound holds: refused with `QUOTA` and nothing sent, or no dearer than the bound (`theReadersSpendBoundHolds`).
- [ ] With reader accounts, a key or sign-in revoked at the provider runs no task (`aRevokedAccountRunsNoTask`).
- [ ] Cancelling stops the task and leaves the provider usable (`cancellingStopsTheTaskAndLeavesTheProviderUsable`).
- [ ] No failure repeats the passage, and no code, key or token reaches a log, a failure or a result (`failuresCarryNoTextOrSecret`, checked after every test).
- [ ] plugin.json passes `tools/plugin-kit/check` (`ManifestTest`).

Beyond the suite, check these yourself:

- [ ] An unreachable model is `UNAVAILABLE` and repeats no passage, and an ungrounded reply is refused (`HelloProviderFailureTest`).
- [ ] The disclosure and the plugin description say truthfully where passages go and who pays.
