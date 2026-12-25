# __label__: a WordPerch reading-aloud plugin

{{opening}}

## What runs today

A reading-aloud plugin turns one passage at a time into audio with a speech service. The owner enters the service's
address and key; the server attaches the key to each request, so the plugin never sees it. WordPerch plays the audio as it
arrives and keeps the reader's place.

This kind **runs today**. As generated it speaks the common `v1/audio/speech` API, which many speech services offer:
install it, enter an address, and it reads aloud. Change it only if your service differs.

| File | What it is | Change it? |
|---|---|---|
| `src/speech.rs` | The service's requests and answers: voices, speech and refusals. | Yes: your service's paths, fields and error codes. |
| `src/lib.rs` | The plugin: `voices` and `speak`, with the owner's settings. | When you add a setting. |
| `plugin.json` | What owners read and approve: permissions, the service's paths, and what is sent where. | Yes: author, description, `service` and `data`. |
| `Cargo.toml` | The crate. | Only to add a dependency. |

## Steps

1. **Learn your service's API** from its documentation: how it lists voices, how it takes text, and how it refuses.
2. **Write the requests** in `src/speech.rs`. List every path you call under `service.paths` in plugin.json; the server
   refuses any other. For a service with a live connection, use `service::connect` and return its messages.
3. **Record your service's answers** in the tests in `src/lib.rs`: its voices and its audio in `speaking`, and each of its
   refusals. Never call a real service from a test.
4. **Fill in plugin.json.** `data` is what readers see before they choose the plugin: what is sent, to whom, what is kept
   and who pays.
5. Build, pack and check as below.

## The contract

`reading_aloud_contract!` in `src/lib.rs` runs the SDK's contract tests on the answers you recorded. They check that:

- `voices` offers at least one voice, each with its own id and a name.
- `speak` sends the passage unchanged with the chosen voice, at any speed from 50% to 200% and up to 4000 characters.
- A refusal keeps its meaning: a rejected key, no credit, a busy service (with its wait) and a service that is down.
- Only audio is played, never an error page, and a reading cut short is a failure.
- The passage is never logged, stored or repeated in a failure.

## When each word is spoken

Optional. If your service says when it speaks each word, WordPerch can mark the word being read:

1. Return `true` from `Reading::tells_words`, and from `Reading::words` the words that became known with the last part.
   `WordPlaces` finds each of the service's words in `SpeechRequest::text`. Leave out a word it can't find.
2. Export with `export!(YourPlugin, word_times)`, and run `reading_aloud_contract!(speaking, word_times)` on a recorded
   answer that has times.

Never guess a time. The server measures the sound and leaves out a word that can't be right. It can't measure FLAC. The
WordPerch repository's `plugins/samples/hello-voice` shows all of it.

## Build, pack and check

{{build}}

## Forbidden

Review catches most of these. Never write code that does them:

{{forbidden}}
- **Keeping the text.** Never log, store or repeat the passage.
- **Sending the text anywhere else.** Only the service the owner entered receives it.

## Limits

{{limits}}
- **Reading aloud**: one passage is at most 4000 characters. Return each part of the audio as it arrives.

## Sign and install

{{install}}

## Checklist

Each line names the test or check that fails when the rule is broken.

- [ ] The SDK's contract tests pass (`reading_aloud_contract`).
- [ ] Each of your service's refusals says what the reader can do (`each_refusal_says_what_the_reader_can_do_about_it`).
- [ ] An answer that isn't audio is never played (`an_answer_that_is_not_audio_is_never_played`).
{{checks}}

Beyond the tests, check these yourself:

- [ ] `data` in plugin.json is true for your service: what is sent, where, what is kept and who pays.
- [ ] `service.paths` lists only the paths the plugin calls.
- [ ] The author is named.
