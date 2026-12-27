# __label__: a WordPerch AI provider plugin

{{opening}}

## What runs today

An AI provider plugin lets WordPerch run its reading tasks (explain a passage, answer a question about it) on another
model. WordPerch (called **core** below) keeps the reader's consent, the spoiler fence, grounding and receipts: a
provider sees one passage at a time, only after the owner's grant and the reader's choice, and every draft it returns
must quote that passage word for word.

**No WordPerch server runs an AI provider of this kind.** To bring an AI vendor's own program, make an `agent-harness`
plugin instead: the server runs those today.
As generated, this plugin does exactly three things: it installs, it starts, and it logs one line saying so. No model is
called and no passage reaches it, even when the owner approves `text:read`. Say so plainly; never promise an owner more
than the server does.

Use this kind only to reserve the id and the manifest. To write study questions and chapter summaries on your own model
today, make an `assistant` plugin instead.

The world a provider will export is `provider-plugin` in WordPerch's `plugins/wit/provider.wit`. Only WordPerch's own
tests host it, and it may still change. `plugins/samples/hello-provider-contract` in the WordPerch repository implements
it.

| File | What it is | Change it? |
|---|---|---|
| `src/lib.rs` | The plugin: `start` logs that it is installed and contributes nothing. | Only if the server starts running this kind. |
| `plugin.json` | The manifest that owners approve, packed into the package. `text:read` tells the owner passages are sent. | Yes: author, description, and `network:` hosts if the model is remote. |
| `Cargo.toml` | The crate. | Only to add a dependency. |

## Build, pack and check

{{build}}

## Forbidden

Review catches most of these. Never write code that does them:

{{forbidden}}
- **Reaching hosts outside the manifest.** The `http` import goes only to hosts listed as `network:` permissions, over
  https, with no credentials in the address. Redirects aren't followed. Nothing is downloaded and run, and no telemetry is
  sent.
- **Mixing up readers.** Never keep one reader's passages or answers and serve them to another.
- **Ungrounded drafts.** Never return a draft whose quote isn't in the passage word for word, and never repeat the
  passage or the model's output in an error.

## Limits

{{limits}}

## Sign and install

{{install}}

## Checklist

Each line names the test or check that fails when the rule is broken.

- [ ] The plugin starts and logs that it is installed (`it_starts_and_says_so`).
- [ ] plugin.json passes the kit's check and declares `text:read` (`the_manifest_passes_the_kits_check`).
{{checks}}

Beyond the tests, check these yourself:

- [ ] The description says where passages go, and `network:` names only the model's hosts, if any.
- [ ] The author is named.
