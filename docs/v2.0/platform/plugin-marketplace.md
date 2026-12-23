# Plugin marketplace

**Decision record · December 22, 2026 · [#316](https://github.com/StevenBuglione/wordperch/issues/316).** An admin opens Plugins, sees what WordPerch has reviewed and installs it, with no address or key to paste. An AI goes from its maker's terms to sign-in with one button. This record covers the shelf, the install flow, updates, going back, the block list and the upgrade. [WordPerch's public list](plugin-list.md) adds newer versions once it's published, and [plugin registries](plugin-registry.md) are the optional third source.

## The shelf

The server works without asking anyone for its plugins. It ships a **shelf**: a read-only folder of reviewed packages beside the program.

- **Where.** `share/wordperch/shelf` beside the installed server. `WORDPERCH_SHELF_DIR` names another folder. `tools/dev/stack.py` and the integration scripts point it at [`plugins/shelf`](../../../plugins/shelf). Nix builds the folder as `wordperch-plugin-shelf` and links it into the server package.
- **What's in it.** `shelf.json` lists each item's package, category, icon, name and plain words. `blocked.json` is the block list. The packages are the `.wasm` files.
- **What makes a package reviewed.** Its SHA-256 has to be in the list built into the server ([`reviewed.rs`](../../../crates/plugins/src/reviewed.rs)). A file changed on disk is left out and logged. The folder can't vouch for itself.
- **Adding an item** takes its package, its line in the reviewed list and its entry in `shelf.json`. An entry with `"offByDefault": true` stays hidden until the operator names its id in `WORDPERCH_SHELF_ENABLED` (comma-separated). Antigravity is the only such entry. It brings its own [`supply`](harness-contract.md), so its page shows the terms from its package before anything is installed.
- **Shelf first.** The marketplace lists the shelf, then [WordPerch's public list](plugin-list.md) once a key for it is in the build, then each registry the owner added. If several offer the same id, the shelf's is used, unless WordPerch's list has a newer version of it. Items from an added registry say that WordPerch hasn't reviewed them, unless one of WordPerch's own keys signed them.

The Claude, Codex and OpenCode connectors are on the shelf and no longer in the server binary. A new server has none installed. Kavita stays built in, and so does the format WordPerch speaks to an owner's own [voice service](voice-agents.md), so **Voices** is empty until a voice plugin is published.

## Installing an AI

`POST /admin/marketplace/{id}/get` carries what the admin saw: the version, its permissions and, for an AI, the address of the maker's terms. A mismatch is refused, so nobody accepts terms or permissions they weren't shown. The server then runs named steps:

1. **Add the plugin.** The connector is copied from the shelf and goes through the host's normal install and approval.
2. **Download the program** from its maker, with bytes received and, once the maker says it, the total.
3. **Prepare** the sandbox image.
4. **Check** that it works.
5. **Sign in.** The admin who asked gets a notification.

Steps 2 to 4 are the [recipe](agent-recipes.md) and [image](agent-runtime.md#recipe-images) code from before, unchanged. Every rule from [#310](https://github.com/StevenBuglione/wordperch/issues/310) stands: the maker's own unmodified program, each reader's own sign-in, the sandbox and WordPerch's required tools. Without a working sandbox an AI can't be installed.

- **Cancelling** stops the download and withdraws the terms approval, so trying again asks for them again. The plugin stays, shown as not finished, with Try again and Remove.
- **A failure** keeps the steps and a plain reason, with Try again. The technical reasons stay in the server log and in Sandbox details.
- **A restart** in the middle continues where it can, or shows the install as stopped.
- **Installing is the switch.** Get turns the AI on for the readers it may serve: every reader for Claude and OpenRouter, and only the admin who installs it for ChatGPT. An admin who has no reading account becomes ChatGPT's user the first time they open it in their own reader. `WORDPERCH_AI_PROVIDERS` isn't needed.
- **Removing an AI** asks whether to keep or delete its sign-ins (`signIns=keep|delete`). Delete removes every reader's volume and vault entry for it. If the sandbox can't be reached, the removal is refused rather than claiming the sign-ins are gone.

## Upgrading

On its first start after the upgrade, a server turns every AI it already uses into an installed, approved plugin from the shelf. An AI is in use if `WORDPERCH_AI_PROVIDERS` lists it, its switch is on, a reader is signed in to it, or its program is installed. Nothing is downloaded, nobody signs in again, and sign-ins, volumes, images, preferences and model choices aren't touched.

- Each connector is settled once. The server remembers that, so one the admin later removes doesn't come back.
- A missing or unreadable shelf changes nothing. It's logged, and the next start tries again.
- `WORDPERCH_AI_PROVIDERS` still counts on the start that first sees it. After that the installed plugin decides, so **taking an AI out of the setting no longer turns it off**. Turn it off or remove it under Plugins.

## Updates and going back

Plugins and AI programs share one page and the same rules.

- **Check before replacing.** A new plugin version has to load, pass its contract check and finish its migrations. A new program has to pass its image check. If one fails, the version before keeps running and the page says why.
- **Asking for more waits.** A new permission, address, data recipient or payer, or new terms, waits for the admin. The current version keeps working. **Not now** puts that version off.
- **Go back** restores the version before with what it was allowed, and records the version it left. That version is never installed again by itself. The admin can still choose it.
- **Custom plugins never update themselves**, whether uploaded or from a registry the owner added.

### Automatic updates

The earlier decision was "Not now: every update is the owner's action". The reason was that a stolen signing key could otherwise push code. It changed because updates by hand mean most servers stay on old versions, and because each part of the risk now has its own limit: only reviewed items, nothing that asks for more, a check before replacing, going back, and a block list.

The job exists and is **off**. One switch on the Updates page turns it on, and `AUTOMATIC_BY_DEFAULT` in [`versions.rs`](../../../crates/plugins/src/versions.rs) holds the default. It runs between 1 and 6 in the server's own time zone, only after 45 minutes in which nobody read and no AI worked. A version that fails isn't tried again until the server restarts or a newer one arrives.

This also covers AI programs. They used to update once a day; now a working program is replaced only by the admin or with this switch on. `WORDPERCH_AGENT_UPDATES=manual` still turns off the daily check.

**Before it can be on by default**, these have to exist. [What exists now](plugin-list.md#automatic-updates) is kept with the public list; none is finished:

- a hosted registry that WordPerch runs, for plugins and for recipes. Until then a new version arrives only with a new server;
- WordPerch's signing key in the build (`WORDPERCH_KEYS` is empty). [Who holds it, its backup and its replacement](plugin-list.md) are decided;
- a practised way to publish a signed block list;
- the owner's decision.

## Block list

`blocked.json` names signing keys, package digests and versions that must not run, each with a plain reason, under a serial number.

- **Signed like a registry.** A list from the shelf has to carry a cosign signature by one of WordPerch's keys. There are none yet, so the server accepts only the unsigned, empty list whose bytes match the copy built into it. WordPerch's own list is published [the same way](plugin-list.md#blocking-something) and reaches every plugin.
- **An added registry** can publish its own list as the tag `blocked`, signed with the keys the owner added for it. It reaches only that registry's plugins. The server looks every six hours.
- **Never older.** A list with a lower serial than the last one seen is refused, as is a different list with the same serial. The one exception is a list by [the key that takes over](plugin-list.md#rules-a-server-follows-for-keys-and-numbers) from a blocked or retired one.
- **What it does.** A blocked version can't be installed or go back into use. An installed one is stopped, keeps its data and says why. In the plugins API it stays `DISABLED` with a `blocked` text, because released apps don't know a new status.

## API

All of it needs a server admin. Script keys can't use it.

| Request | What it does |
| --- | --- |
| `GET /admin/marketplace` | Every item with its state and progress, and the lists that couldn't be read |
| `POST /admin/marketplace/{id}/get` | Installs, retries, updates or approves an item |
| `POST /admin/marketplace/{id}/cancel` | Stops an install |
| `DELETE /admin/marketplace/{id}?signIns=keep\|delete` | Removes an item |
| `GET`, `PUT`, `POST /admin/plugin-updates` | Lists updates, sets the switch, updates everything that asks for nothing new |
| `POST /admin/plugin-updates/{plugin\|program}/{id}/update\|later\|back` | Updates one, puts it off, or goes back |

Migrations V97 and V98 hold the previous version, the admin's choices, recent changes, installs under way and the block lists seen. V120 holds the number and key of the newest signed lists.

## In the app

`apps/flutter/lib/reader/market` has the pages, drawn for a phone: Plugins, an item with its install steps, Plugin updates, and Custom plugins for uploads, the developer switch and added registries. On a phone, Custom plugins is under [Your server → Advanced](phone-settings.md) and lists only what still waits for approval, because allowed plugins are managed under Plugins. A plugin from the admin's own file is approved with `adminPluginApprove`, since no shelf or registry offers it. On other displays the same plain list sits above the earlier Plugins screen. Settings → Intelligence offers an admin the AIs that aren't installed yet and continues into sign-in. A reader is told to ask the person who runs the server.

A [store build](store-compliance.md#the-store-build) has none of the installing parts.

## Verification

All with stand-in vendors, synthetic packages and keys, a fake container engine and sealed homes. No vendor program, account or hosted registry was used.

- [`crates/plugins/tests/market.rs`](../../../crates/plugins/tests/market.rs): the shelf, exact approval, updates, going back, custom plugins, block lists and adoption.
- [`crates/http/src/api/marketplace/tests`](../../../crates/http/src/api/marketplace/tests): the install steps, cancelling, failures, removal, program updates, the overnight round, and an upgrade that starts from earlier data.
- [`apps/flutter/test/marketplace_test.dart`](../../../apps/flutter/test/marketplace_test.dart) and [`store_build_test.dart`](../../../apps/flutter/test/store_build_test.dart): what each state offers, and the store build.
