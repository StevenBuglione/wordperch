# __label__: a WordPerch reading assistant plugin

{{opening}}

## What runs today

A reading assistant writes study questions and chapter summaries about a passage, on a model of the plugin's choosing.
WordPerch (called **core** below) keeps the reader's consent, the spoiler fence, grounding and receipts. It passes the
assistant one passage at a time, only what the reader has reached, after the owner's grant, and checks every quote
against the passage again.

This kind **runs today**. Once the owner approves `text:read` and `storage`, the assistant `__name__` is listed among
the reading providers, and its page appears in each reader's Settings → Plugins. As generated it answers on
`StandInModel`, which quotes the passage's first sentence, so the plugin works end to end before the real model is
wired in.

| File | What it is | Change it? |
|---|---|---|
| `src/assistant.rs` | The assistant: questions and summaries from a `Model`, with every quote checked against the passage. `StandInModel` is the placeholder model. | Yes: write a `Model` for the real model and use it in `src/lib.rs`. |
| `src/views.rs` | A page in Settings → Plugins: each reader's own study choices, in reader storage. | Yes: the choices your assistant needs. |
| `src/lib.rs` | The plugin: `start` declares the assistant and the page; the other methods answer the server's calls. | When you add an assistant, a view or an action. |
| `plugin.json` | The manifest that owners approve, packed into the package. | Yes: author, description, and `network:` hosts if the model is remote. |
| `Cargo.toml` | The crate. | Only to add a dependency. |

## Steps

1. **Write the model client.** Implement `Model` for the real model. Reach it with the SDK's `http::post` (or
   `http::get`), which the server makes for the plugin: https only, to hosts the owner granted as `network:<host>`.
   Add that permission to plugin.json. If the model runs anywhere but the owner's server, declare
   `Destination::Remote` in `start`, so owners and readers see that passages leave the server.
2. **Keep the rules** in "The contract" below. The tests in `src/assistant.rs` check them against a steerable stand-in;
   keep them passing and add one for each new failure your client can meet. Record the model's answers for tests with
   `TestHost::with_answer`; never call a real model from a test.
3. **Adjust the page** in `src/views.rs` and the actions `start` declares. [Plugin UI as data](https://github.com/StevenBuglione/wordperch/blob/main/docs/v2.0/platform/plugin-ui.md)
   lists the parts and limits.
4. **Fill in plugin.json**: `author`, a `description` that says where passages go, and the exact `network:` hosts.
5. Build, pack and check as below.

## The contract

- **Quote exactly.** Every question and summary carries a quote copied from the passage word for word. Refuse a reply
  whose quote isn't in the passage (`grounded`): the server would drop it anyway.
- **Be honest about readiness.** `assistant_ready` says whether the model answers right now. Core treats an
  assistant that isn't ready as unavailable instead of calling it.
- **Fail without the passage.** An error never repeats the passage, the model's output or a credential.
- **Answer only your own ids.** A call for another assistant id fails.
- **Keep each reader's data theirs.** Use `reader_storage` for anything a reader chooses; it keeps rows under
  `reader/<reader id>/` (`reader/owner/` for the owner). Plain `storage` is shared by every reader.

## Build, pack and check

{{build}}

## Forbidden

Review catches most of these. Never write code that does them:

{{forbidden}}
- **Reaching hosts outside the manifest.** The `http` import goes only to hosts listed as `network:` permissions, over
  https, with no credentials in the address. Redirects aren't followed. Nothing is downloaded and run, and no telemetry is
  sent.
- **Mixing up readers.** Never keep one reader's passages, choices or answers where another reader's call can read
  them.
- **Ungrounded answers.** Never return a question or summary whose quote isn't in the passage word for word.

## Limits

{{limits}}

## Sign and install

{{install}}

## Checklist

Each line names the test or check that fails when the rule is broken.

- [ ] The server's own call path gets a question that quotes the passage, and only for this assistant's id
      (`the_server_gets_a_question_that_quotes_the_passage`).
- [ ] The SDK's contract tests pass (`reading_assistant_contract`).
- [ ] Questions and summaries quote the passage exactly (`a_study_question_and_a_summary_quote_the_passage_exactly`).
- [ ] An unreachable model is not ready and its failure doesn't repeat the passage
      (`an_unreachable_model_is_not_ready_and_fails_without_the_passage`).
- [ ] An invented quote or a reply that isn't an object is refused
      (`an_invented_quote_or_a_reply_that_isnt_an_object_is_refused`).
- [ ] The page keeps to the view catalog's limits (`the_page_keeps_to_the_catalogs_limits`), and each reader's and the
      owner's choices stay their own (`each_readers_choices_stay_theirs`, `the_owner_has_choices_of_their_own`).
- [ ] plugin.json passes the kit's check and asks for `text:read` and `storage` (`the_manifest_passes_the_kits_check`).
{{checks}}

Beyond the tests, check these yourself:

- [ ] `StandInModel` is gone from `src/lib.rs`, and the declared destination says where passages go.
- [ ] The description says where passages go, and `network:` names only the model's hosts, if any.
- [ ] The author is named.
