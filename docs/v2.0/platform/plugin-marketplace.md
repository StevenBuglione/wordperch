# Plugin marketplace

**Decision record · December 22, 2026 · [#316](https://github.com/StevenBuglione/wordperch/issues/316).** An admin opens Plugins, sees what WordPerch has reviewed and installs it, with no address or key to paste. An AI goes from its maker's terms to sign-in with one button. This record covers the shelf, the install flow, updates, going back, the block list and the upgrade. [Plugin registries](plugin-registry.md) are the second, optional source.

## The shelf

The server ships a read-only [offline shelf](plugin-collection.md) of reviewed packages. WordPerch Plugins owns their source. An administrator can add signed catalogs separately. No public production channel has been enabled.

- **Where.** `share/wordperch/shelf` beside the installed server. `WORDPERCH_SHELF_DIR` names another folder. `tools/dev/stack.py` and the integration scripts point it at [`plugins/shelf`](../../../plugins/shelf). Nix builds the folder as `wordperch-plugin-shelf` and links it into the server package.
- **What's in it.** `shelf.json` lists each item's package, category, icon, name and plain words. `blocked.json` is the block list. The packages are the `.wasm` files.
- **What makes a package reviewed.** Its SHA-256 has to be in the list built into the server ([`reviewed.rs`](../../../crates/plugins/src/reviewed.rs)). A file changed on disk is left out and logged. The folder can't vouch for itself.
- **Adding an item** starts in the independent collection. Review the package, source pin, listing, block list and hash ledger together. An entry with `"offByDefault": true` stays hidden until the operator names its id in `WORDPERCH_SHELF_ENABLED` (comma-separated). Antigravity is the only such entry. It brings its own [`supply`](harness-contract.md), so its page shows the terms from its package before anything is installed.
- **Shelf first.** The marketplace lists the shelf, then each registry the owner added. If both offer the same id, the shelf's is used. Items from an added registry say that WordPerch hasn't reviewed them, unless one of WordPerch's own keys signed them.

No plugin is in the server binary. The AI connectors, [Kavita](kavita-component.md), [S3 storage](backup-storage.md), [music files](background-music.md) and the connector for an owner's own [voice service](voice-agents.md) are all on the shelf, and a new server has none of them installed. [The plugin kit](plugin-kit.md#every-plugin-is-on-the-plugins-page) has the rule and the checks behind it.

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

## What was part of the server before

Kavita, S3 storage and the voice service connector used to be compiled in, where nobody could see or remove them ([#349](https://github.com/StevenBuglione/wordperch/issues/349)). On its first start after the upgrade, a server installs and turns on each one it uses, with the permissions the built-in one had.

| Plugin | In use if |
| --- | --- |
| Kavita | `WORDPERCH_KAVITA_URL` is set, or the server has a first library or any other Kavita library |
| S3 storage | Copies elsewhere is set up |
| Your own voice service | A voice service is saved under Live voice |

- Nothing moves. The library's address and keys, each reader's account, the storage's details, its recovery key and the voice service's address and key stay where they were, sealed as before.
- It needs no internet, because the packages come from the shelf beside the server. If the shelf is missing, nothing changes and the next start tries again.
- Each one is settled once, as `plugins.adopt.<id>` in `server_setting`. A plugin the admin removes later stays removed, and one that wasn't in use is only offered. Music files use the same record, written by their [migration](extension-points.md#moving-a-part-of-the-server-into-a-plugin).

## After a restore

A backup holds which plugins were on, what they were allowed and their settings, but not their packages. Restoring one, from a page or with `wordperch backup restore`, works the same way:

- At the next start, every plugin that was on comes back from the shelf with the permissions it needs. A backup from before Kavita and the voice service were plugins has no record of them, so the server looks at what it uses, as after an [upgrade](#what-was-part-of-the-server-before).
- **A plugin this server doesn't have never stops the restore.** All data and settings are kept. The restore names the plugins to install, and the Plugins page lists them first with `missing: true` and what to do: install it from the shelf or a registry, or add its file under Custom plugins. One that is on the shelf at a later start comes back by itself. **Remove** takes it off the list and asks whether to keep its settings.
- **Restoring from S3 on an empty server** needs the S3 plugin first. `storagePlugin` says so, and **Copy backups to storage** offers to install it. It stays installed after the restore, even if the backup is older than the plugin.
- No backup holds the address and keys of the storage itself, so that two servers never write to the same copies. Until it is set up again, the Backups page says that nothing is being copied and offers **Set up copying again** (`storageLost`), and the restore command says so too.

A server without its shelf can't put anything back, so one can't be released: the Nix build runs `wordperch plugins shelf`, which fails unless every plugin that build knows is there and reviewed, and the household and Preview tools check the shelf again.

## Offered where it's needed

The page that needs a plugin offers it as its first step. **Copy backups to storage**, **Add Kavita** and the voice service's form show what the plugin can see, install it or turn it on, and continue. The server says which plugin a page lacks in `storagePlugin` (backups) and `plugin` (libraries, library kinds and the voice service), with its state and any problem.

## Turning off and removing

An item's `stops` says what stops and what is kept, by kind of plugin ([`kinds.rs`](../../../crates/plugins/src/kinds.rs)). The app shows it before turning a plugin off or removing it. The two questions then differ: turning off keeps the plugin installed and one tap brings it back, while removing takes it off the server, so carrying on means installing it again. `keeps` is true when the plugin has settings, keys or data of its own. Only then does **Remove** also ask whether to delete them. Removing a plugin never deletes books, reading progress, copies elsewhere, recovery keys or saved connection details.

## Updates and going back

Plugins and AI programs share one page and the same rules. **An AI is one item with one name.** Its plugin and the program it runs share one row, one **Update** with one progress bar, and one line under Recent updates. The name is the shelf's, such as ChatGPT or OpenRouter / API keys, also for changes recorded earlier as Codex or OpenCode. The row carries the plugin's versions, or the program's when only the program changed. The program updates first and the plugin follows. If either part fails, the other goes back, the row says why and offers **Try again**, and the version before keeps running. A plugin that names its own program version goes first, because its program is known only once it runs.

**A plugin and the program it brings are approved together.** The program's image carries the digest of the plugin it was built for, and only that plugin may run it. So every change of such a plugin ends with its image prepared again, even when the program's version is the same: an update, a night's update, going back, a file or a registry. An update isn't finished until the program can answer. It uses the download the server already has while the checksum is the same. If the program can't be prepared, the earlier plugin comes back with its working image. While an image doesn't match its plugin, the page says that the program has to be prepared again and offers **Try again**. It never calls it installed. Terms that changed are shown before the plugin updates, and nothing changes until the admin accepts them. A plugin that brings no program skips all of this.

- **Check before replacing.** A new plugin version has to load, pass its contract check and finish its migrations. A new program has to pass its image check. If one fails, the version before keeps running and the page says why.
- **Asking for more waits.** A new permission, address, data recipient or payer, or new terms, waits for the admin. The current version keeps working. **Not now** puts that version off.
- **Go back** restores the version before with what it was allowed, and records the version it left. That version is never installed again by itself. The admin can still choose it. For an AI it covers what changed: both parts if they updated together, otherwise only the one that did. Only an AI's newest change can be undone, and only while the server still has every version it needs, so plugin and program always match.
- **Custom plugins never update themselves**, whether uploaded or from a registry the owner added.

### Automatic updates

The earlier decision was "Not now: every update is the owner's action". The reason was that a stolen signing key could otherwise push code. It changed because updates by hand mean most servers stay on old versions, and because each part of the risk now has its own limit: only reviewed items, nothing that asks for more, a check before replacing, going back, and a block list.

The job exists and is **off**. One switch on the Updates page turns it on, and `AUTOMATIC_BY_DEFAULT` in [`versions.rs`](../../../crates/plugins/src/versions.rs) holds the default. It runs between 1 and 6 in the server's own time zone, only after 45 minutes in which nobody read and no AI worked. A version that fails isn't tried again until the server restarts or a newer one arrives.

This also covers AI programs. They used to update once a day; now a working program is replaced only by the admin or with this switch on. `WORDPERCH_AGENT_UPDATES=manual` still turns off the daily check.

**Before it can be on by default**, these have to exist. None does today:

- a hosted registry that WordPerch runs, for plugins and for recipes. Today a new version arrives only with a new server;
- WordPerch's signing key in the build (`WORDPERCH_KEYS` is empty), with a decision about who holds it, where its backup is and how it's replaced;
- a practised way to publish a signed block list;
- the owner's decision.

## Block list

`blocked.json` names signing keys, package digests and versions that must not run, each with a plain reason, under a serial number.

- **Signed like a registry.** A list from the shelf has to carry a cosign signature by one of WordPerch's keys. There are none yet, so the server accepts only the unsigned, empty list whose bytes match the copy built into it.
- **An added registry** can publish its own list as the tag `blocked`, signed with the keys the owner added for it. It reaches only that registry's plugins. The server looks every six hours.
- **Never older.** A list with a lower serial than the last one seen is refused, as is a different list with the same serial.
- **What it does.** A blocked version can't be installed or go back into use. An installed one is stopped, keeps its data and says why. In the plugins API it stays `DISABLED` with a `blocked` text, because released apps don't know a new status.

## API

All of it needs a server admin. Script keys can't use it.

| Request | What it does |
| --- | --- |
| `GET /admin/marketplace` | Every item with its state and progress, and the registries that couldn't be read |
| `POST /admin/marketplace/{id}/get` | Installs, retries, updates or approves an item |
| `POST /admin/marketplace/{id}/cancel` | Stops an install |
| `DELETE /admin/marketplace/{id}?signIns=keep\|delete` | Removes an item |
| `GET`, `PUT`, `POST /admin/plugin-updates` | Lists updates, sets the switch, updates everything that asks for nothing new |
| `POST /admin/plugin-updates/{plugin\|program}/{id}/update\|later\|back` | Updates one, puts it off, or goes back |

Migrations V97 and V98 hold the previous version, the admin's choices, recent changes, installs under way and the block lists seen.

## In the app

`apps/flutter/lib/reader/market` has the pages, drawn for a phone: Plugins, an item with its install steps, Plugin updates, and Custom plugins for uploads, the developer switch and added registries. An installed plugin is listed once, under Installed. On a phone, Custom plugins is under [Your server → Advanced](phone-settings.md) and lists only what still waits for approval, because allowed plugins are managed under Plugins. A plugin from the admin's own file is approved with `adminPluginApprove`, since no shelf or registry offers it. On other displays the same plain list sits above the earlier Plugins screen. Settings → Intelligence offers an admin the AIs that aren't installed yet and continues into sign-in. A reader is told to ask the person who runs the server.

A [store build](store-compliance.md#the-store-build) has none of the installing parts.

## Verification

All with stand-in vendors, synthetic packages and keys, a fake container engine and sealed homes. No vendor program, account or hosted registry was used.

- [`crates/plugins/tests/market.rs`](../../../crates/plugins/tests/market.rs): the shelf, exact approval, updates, going back, custom plugins, block lists and adoption.
- [`every_kind.rs`](../../../crates/http/src/api/marketplace/tests/every_kind.rs): one plugin of every kind runs, is listed, and can be turned off and removed. [`installed_plugins.rs`](../../../crates/architecture/tests/installed_plugins.rs): no crate embeds a package or makes one run except through the installed plugins, and every folder under `plugins` is on the shelf or is a sample, fixture or part of the kit.
- [`parts.rs`](../../../crates/http/src/api/marketplace/tests/parts.rs) and [`restores/plugin.rs`](../../../crates/server/tests/restores/plugin.rs): the move for each former part, with its settings and keys unchanged, and what happens while it is off or removed. [`restores/upgraded.rs`](../../../crates/server/tests/restores/upgraded.rs) rehearses the upgrade with an older server; run it as [Kavita's page](kavita-component.md#isolated-verification) says.
- [`plugin_pages_test.dart`](../../../apps/flutter/test/plugin_pages_test.dart): setting up S3 storage from Backups, turning it off, and a library whose plugin is off.
- [`crates/http/src/api/marketplace/tests`](../../../crates/http/src/api/marketplace/tests): the install steps, cancelling, failures, removal, program updates, an AI's plugin and program updating and going back together, the overnight round, and an upgrade that starts from earlier data.
- [`crates/architecture/tests/names.rs`](../../../crates/architecture/tests/names.rs): no text for people says Codex or OpenCode, apart from the listed exceptions.
- [`apps/flutter/test/marketplace_test.dart`](../../../apps/flutter/test/marketplace_test.dart) and [`store_build_test.dart`](../../../apps/flutter/test/store_build_test.dart): what each state offers, and the store build.

## Reviewing an exact release

An owner can inspect the source and channel on the plugin page. For a package with release metadata the final sheet names the publisher, program, permissions and additions, each permission in words (`pluginMay`). A package that didn't come with the server also shows its signing key, when it has one, and its fingerprint. Cancel sends no install request. Studio uses synthetic Stump metadata. Store builds omit installation and private registry credential management.

The reader echoes the opaque receipt from the listing or update. The server recomputes it from the source identity, signer, listing, permissions and immutable package descriptor. An approval cannot transfer to a different source, signer or package, even at the same version. On a conflict, refresh and review the new offer. A bundled package uses its file hash. Clients from before this change can still use the bundled shelf. Registry marketplace installations require a fresh receipt. An owner using the separate low-level registry API is authorizing that direct operation.

Registry installations record their intent before activation. On the next marketplace scan or install, a pending origin is committed only if the installed file has the expected hash and the original registry is still present. A previous version or missing package does not acquire that origin. Completed origins can be displayed offline. No credential is included in receipts or pending records. Program preparation keeps its existing cancellation and failure handling. Going back uses the local retained version and preserves reader data.

Run the marketplace and registry tests, including an interrupted database write and a substitution at the same version. The Flutter store tests open the actual plugin page at each Studio preset, cancel, then approve the original release. Remote focus uses simulated directional keys.
