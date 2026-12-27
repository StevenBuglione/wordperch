# Extension points

**Decision record for [#106](https://github.com/StevenBuglione/wordperch/issues/106). December 14, 2026. Updated for plugin
API 2, WebAssembly components ([#269](https://github.com/StevenBuglione/wordperch/issues/269)), December 18, 2026.** It extends the
[core boundary](core-boundary.md) record (#88) with every place a plugin or an agent can extend WordPerch today, as the
code stands. For each one it says what it may and may not touch, and the test that holds it to that. Slots that are planned but not built are listed at the end, with what has to happen first.

## Three kinds of extension

| Kind | What it does | Built today |
|---|---|---|
| **Providers** | Supply a capability that core calls: a library, an AI model, metadata, a reading assistant. | Library and AI providers are contracts with compiled-in implementations. Metadata sources and reading assistants load from plugin packages, which are WebAssembly components. |
| **Hooks** | React to a reader's events. | Plugin hooks, as one target of readers' [automations](automations.md). |
| **Contributions** | Add UI or an API to the apps. | Views as data ([Plugin UI as data](plugin-ui.md)) and plugin endpoints. |

Three surfaces sit beside the plugin API: readers' own AI agents over [MCP](mcp.md) (#109), scripts with scoped
[API keys](api-keys.md) (#149), and the signed [plugin registry](plugin-registry.md) (#95) that decides which plugins a
reader gets.

## Rules every extension point shares

The plugin host is `crates/plugins`. Its tests are in `crates/plugins/tests`.

| Rule | Where it is enforced | Test |
|---|---|---|
| A plugin runs only after the owner approves exactly the permissions its version asks for, and an update asking for more waits for a fresh approval. | `Host::approve`, the registry's install | `tests/host.rs` `a_plugin_waits_for_the_owners_approval_then_runs`; `tests/registry.rs` `updates_go_up_from_the_same_registry_only` |
| A contribution needs the extension point's permissions, checked when the plugin contributes it. | `contributions::check` | `tests/host.rs` `start_failures_and_refused_contributions_leave_the_plugin_failed` |
| A registry plugin reaches only the readers who turned it on; a directly installed one reaches every reader. | `registry::Registries::gate` | `tests/registry.rs` `readers_turn_registry_plugins_on_and_the_gate_follows`; `tests/hooks.rs` `hooks_follow_the_readers_choice_and_the_running_plugin` |
| A plugin reaches nothing but the host's imports, each checked against its grant, and each call is held to fuel, a deadline and a memory cap in an instance of its caller's own. A trap stays in that instance. | `package::read` (imports only from `wordperch:plugin/*`), `imports`, `running::Running` | `tests/limits.rs`, `tests/host.rs` `packages_reaching_beyond_the_plugin_api_are_refused` |
| Storage is per plugin and needs `storage`. Keys are 1 to 200 characters, values up to a million. | `imports` | `tests/limits.rs` `storage_rows_have_their_layout_and_readers_keep_their_own`, `ungranted_imports_trap_and_the_library_answers_as_the_caller_sees_it` |
| Network access is https to the hosts named by `network:` grants only: no credentials in the address, no redirects followed, requests up to 1 MiB, answers up to 4 MiB, 30 seconds. | `http` | `tests/limits.rs` `http_goes_only_through_the_seam_and_under_the_rules` |
| Upgrades and removals happen while the server runs; calls in progress finish on the old version. | `Host` | `tests/host.rs` `upgrade_and_uninstall_need_no_restart_and_calls_in_progress_finish` |
| Readers' data survives an uninstall unless the owner deletes it. | the registry's uninstall | `tests/registry.rs` |

**What isolation does.** A plugin is a WebAssembly component in wasmtime with no WASI: it has no file, socket,
environment or clock of its own, only the host's imports, so the rules above bind every plugin. Owners still approve
each permission, and registries are still signed.

## The extension points

### Plugin packages

Each is an export of `plugins/wit/plugin.wit` in plugin API 2.0.

| Extension point | May | May not | Tests |
|---|---|---|---|
| `metadata` | Offer candidates for a book's metadata from its title, with `library:read`, to readers it serves (#95). At most 5 candidates from each source, within 15 seconds. | See the reader, the book's text or anything but its title. Change the catalog: the owner picks a suggestion. | `tests/limits.rs` (the grant). The suggestions route has no client yet (see below). |
| `assistants` | Answer about a passage, with `text:read`. Core wraps it as an AI provider, so the same grants, spoiler fence, grounding check and receipts apply. | Read past the passage it is given, or answer without quoting it. | `tests/samples.rs` `hello_assistant_quotes_the_passage_and_keeps_each_readers_choices` |
| `endpoints` | Serve JSON under `/api/v2/plugins/{id}/api/…` to the owner, readers or a paired TV, with the caller's role and reader id. Bodies up to 1 MiB, 30 seconds. Changes need the app's origin. | Answer a reader when its access is `owner`. Register the same method and path twice. | The conformance suite's plugin scenarios (`crates/conformance/src/suite/plugins.rs`, `plugin_access.rs`) |
| `views` | Contribute data trees from the closed catalog to Home (TV), Settings, a book's Details and the reader's More menu. Run its own declared actions on the server. | Ship code, HTML or a web view. Name an undeclared action. Exceed the [limits](plugin-ui.md#limits). Show a reader an owner-only view. See a book's title without `library:read`. | See [Plugin UI as data](plugin-ui.md#proof) |
| `hooks` | Receive the reader events the owner granted with `events:<kind>`, once a reader adds the hook as an automation. | Receive an event kind it wasn't granted, a private book's text, more than the capped quote, or another reader's events. | `tests/hooks.rs` `a_plugin_hook_is_an_automation_like_any_other`, `hooks_follow_the_readers_choice_and_the_running_plugin`; `tests/limits.rs` `hooks_take_events_and_say_why_they_could_not` |
| `schedules` | Run on a schedule the plugin declares, with no caller. | Run after the plugin stops. | `tests/host.rs` `schedules_tick_and_stop_with_the_plugin` |

### Provider contracts

These are versioned with the plugin API. Libraries, [agent programs](harness-contract.md), [voice agents](voice-agents.md)
and reading aloud load from plugins. The AI provider contract of [#96](https://github.com/StevenBuglione/wordperch/issues/96) runs only in the server.

| Contract | May | May not | Tests |
|---|---|---|---|
| Library provider (`wordperch_library_provider_api::provider::LibraryProvider`) | Supply a reader's sections, books, content and progress, through the reader's own library account. | Show an account anything outside its own view, ignore the account's download right, write progress it didn't declare, or fail with codes outside the contract. | The contract kit `wordperch_testkit::library`, run for Kavita, in-memory and Hello Library providers ([Library provider contract](library-provider.md#verification)) |
| AI providers (`wordperch_providers`) and their declaration | Run the tasks it declares, for readers the owner granted, on each reader's own account, with drafts grounded in the passage. Reach only the hosts it declares. Declare its branding and where its models come from, and list its models. | List a model it doesn't serve, have core load its logo or colors, run an undeclared task or another model, send to an upstream that can't write the format, run for a signed-out or revoked reader, use another reader's account, return an ungrounded draft, retry an interrupted reply, exceed the reader's spend bound, report an undeclared host, let a code or key reach a log, or sign in anywhere but its declared host. A subject must drive each check that steers its stand-in, or waive it with a reason. | The provider contract kit `wordperch_testkit::provider` ([checklist](../intelligence/provider-plugins.md#adding-a-provider-71)), run on each provider in `crates/intelligence/tests/provider_contract.rs` |
| Speech, transcription and image description | Speech, transcription and image description providers (`wordperch_testkit::provider::modality`), each declaring one task with exactly its modalities. Audio and images arrive only in a request built from the reader's own choice. | Declare another modality shape, make images, take live voice (that stays the conversation's), send what it doesn't support, or repeat text in a failure. Slots for #104 and #72; nothing registers them yet. | The modality contracts against their stand-ins (`wordperch_testkit::provider::modality`) |
| [Voice agents](voice-agents.md) (`wordperch_voice_api::VoiceAgent`) | Hold a live conversation about one passage, through a harness's own voice, the owner's voice service or a `voice-agent` plugin. Declare languages, voices, typed questions and the actions they may propose. | Reach the network or see the service's key, write a message the manifest doesn't describe, hear anything outside a listening window, get a private book or an unread passage, have a stopped answer played, or carry out an action. Core takes an action only if it was offered, for a finished turn, once. | `voice_agent_checks!` for Codex Talk, the owner's service and `hello-talk` in `crates/server/tests/intelligence_voice`; the SDK's `wordperch_harness::checks` in each plugin |
| [Background music](background-music.md) (`wordperch_music_api::Source`) | Stream music to a reader's device, or control another player, for readers the owner chose. Declare artwork, metadata, each control and destinations separately. | Learn what is being read, start music without that reader's action, move it to another destination, use one another reader holds, or be asked for something it didn't declare. | `music_contract!`, run for the Music files plugin (`crates/plugins/tests/music_files.rs`) and for others (`crates/plugins/tests/music.rs`) |
| [Backup storage](backup-storage.md) (`wordperch_backup_storage_api::Storage`) | Store, read, list and delete the encrypted files WordPerch asks about, whole or in parts. | See what is in a file, the owner's address, bucket or key, touch another file, decide when to copy or what to delete, or ask for any other permission. | `wordperch_backup_storage_api::contract`, run for the S3 plugin and in memory; `backup_storage_contract!` in the SDK |
| [Outside sources](outside-sources.md) (`wordperch_sources_api::source::Source`) | Say which identifiers of people or books it reads and what it supplies, build the address to ask, and read the reply. | Send a request itself, see its key, reach a host the admin didn't agree to, learn anything about a reader, choose which record is right, or show a picture without a licence that allows it. | `facts_contract!` in the SDK; `crates/plugins/tests/facts.rs`; `crates/sources/src/tests.rs` |

### Beside the plugin API

| Surface | Version | May | May not | Tests |
|---|---|---|---|---|
| MCP for readers' agents (#109) | MCP 2025-11-25, 2025-06-18 and 2025-03-26 | 11 read tools over the reader's own library, notes and shelves. With the token's change switch, it adds notes, bookmarks and collections, moves books in and out of collections, and starts a quiz. | Use the owner's AI accounts, see books outside the reader's libraries or age limit, read past what the reader has read, take more than 2,000 characters a passage, 6,000 a recap or 12,000 a book a day, learn that a book private from AI exists, or keep working after the owner turns AI off for the reader. | The conformance suite's MCP scenarios ([MCP](mcp.md#verification)) |
| Plugin registry (#95, #307) | OCI, with the catalog `application/vnd.wordperch.plugin.catalog.v1+json` | List signed packages for the owner to install, within the API range the server supports. | Install a package whose signature, digest, manifest or API range doesn't match, or go back to an older version. | `tests/registry.rs` `a_listing_says_what_may_be_installed_and_why_not`, `a_package_that_differs_from_its_listing_is_never_installed` |

## Decisions

### Versioning

- The plugin API has a major and a minor: today 2.10, with the WIT package `wordperch:plugin@2.0.0`. A minor only adds: new interfaces, new functions, new parts, new manifest fields. A component imports only the interfaces
  it uses, and the SDK exports every interface with an empty answer for those a plugin doesn't write, so a plugin
  built for an older minor keeps loading. A plugin names the minor it needs in `apiMinor`, and an older server refuses
  it with a plain message (#110).
- 2.3 is the first minor with [background music](background-music.md) (#113),
  [shared thinking](harness-contract.md#showing-what-the-program-is-thinking) (#218) and
  [backup storage](backup-storage.md) (#326). They ship together.
- 2.4 adds [`folders`, `audio-files` and `records`](background-music.md#folders-for-any-plugin), for plugins that work from
  files the owner chose (#337).
- 2.4 lets a harness [allow one of WordPerch's own tools](harness-contract.md#allowing-one-of-wordperchs-tools) when
  its program asks first, and lets a program that talks in its terminal get the [picked voice](voice-agents.md) in its
  settings file (#320).
- 2.5 lets a program that talks in its terminal [guard its tools with hooks](harness-contract.md#a-program-that-talks-only-in-its-terminal)
  (#320). A server without it would start the program with nobody answering those hooks, so it must refuse the plugin.
- 2.6 lets a harness say [how long a tool result may be](harness-contract.md#keeping-tool-results-whole) before its
  program cuts it (#320).
- 2.7 lets a voice or a harness say that it can [speak first](voice-agents.md) (#371).
- 2.8 adds `facts`, for plugins that [look up people and books](outside-sources.md) in an outside source (#372).
- 2.9 adds `speech-times`, for plugins that read aloud and can say
  [when each word is spoken](reading-aloud.md#when-each-word-is-spoken) (#104).
- 2.10 adds `event-chapters`, for plugins with hooks that want [the name of an event's chapter](automations.md)
  (#390).
- A new major keeps a shim for the previous major for one major, as #88 decided. Plugin API 1 had no shim: its Java
  plugins are not supported, and the host lists a leftover `.jar` as failed, with the reason.
- Registries list each package's API range; a server installs only packages whose range includes its own version.

### Moving a part of the server into a plugin

Every plugin a server runs is on the Plugins page, with its version, **Turn off** and **Remove**. A part of the server that
becomes a plugin gets there by itself, as [music from files](background-music.md#moving-from-the-built-in-music) did (#337):

1. Put the plugin on the shelf.
2. In a migration, move what the part kept to the plugin's id, and add the `server_setting` row
   `plugins.adopt.<plugin id>` = `waiting`, only where the part was in use. If nothing has to move, name the part in
   `parts_in_use` (`crates/http/src/api/marketplace/adoption.rs`) instead, and the start records it without a migration.
   [Kavita, S3 storage and the voice service](plugin-marketplace.md#what-was-part-of-the-server-before) did that (#349).
3. The next start installs the plugin with the permissions its package asks for and adds it to the recent changes
   (`Market::adopt_waiting`). It does this once, so a plugin the owner removes stays removed. If one can't be installed yet,
   its row stays `waiting` for the next start and the others still move.

A plugin with settings also needs a `plugin_installation` row from the migration: its id, `enabled`, `[]` for
`granted_json`, and its settings in `settings_json`. The move keeps the settings, the service's address and key included,
and a part that was turned off stays off. A key the server keeps sealed, such as the one in `backup_storage`, stays where it
is: SQL can't open it, and `settings_json` isn't sealed.

This grants permissions without asking, so use it only when they cover no more than what the owner had already set up. Keep
the old rows until the plugin works. `tests/integration/music_files_upgrade.py` rehearses such a move with both real
servers.

### Permissions per slot

| Permission | Grants | Checked |
|---|---|---|
| `storage` | The plugin's own key-value store, and its `records` lists. | On every call. |
| `folders:read` | Reading the folders the owner chose for this plugin, and the tags and covers of audio files in them. | On every call. |
| `library:read` | Metadata sources, and a book's title in views. | On contribution; per request for titles. |
| `text:read` | Reading assistants: a declaration that passages are sent, shown to the owner. | On contribution. |
| `network:<host>` | https to that host, or `*.` for its subdomains. | On every request. |
| `network:service` | The service whose address the owner enters. The server makes the connection and keeps the key. | On every connection. |
| `events:<kind>` | Hook deliveries of that event kind. | On contribution and on every delivery. |

The data scopes #88 named (`notes:read`, `highlights:propose`, `history:read`, and `library:read` renamed
`catalog:read`) are **not added** until a slot needs them. Today's slots get notes and highlights only through hooks,
under `events:<kind>`, and never write a reader's data. When a slot does write, it will propose, and the reader
approves, as #88 decided. The spoiler fence applies to anything a slot reads: reading assistants and MCP see only
passages the reader has reached; hooks get only what the reader just did.

### Order and conflicts

- Several plugins in one slot appear in load order (the plugins directory's file names, an upgraded plugin last).
  There is no priority field. A reader who wants fewer turns plugins off (#95). A priority would need a rule for who
  sets it, and two plugins rarely compete for the same place: each view, endpoint and hook is namespaced by its plugin.
- Within a plugin, a second view, hook or endpoint with the same id (or method and path) is refused at contribution.
- Metadata suggestions from several sources are listed together; the owner picks. Reading assistants are separate
  providers the owner grants one by one.

### Store compliance

Every slot keeps plugin code on the server. Devices receive JSON data and the catalog's parts, never code, so a plugin
can't change what a reviewed app does. The rules and the checklist are in [App store compliance](store-compliance.md) (#105);
[Plugin UI as data](plugin-ui.md) has the reasons for the UI slots.

## Planned slots

| Slot | From | Needs first |
|---|---|---|
| AI providers from plugins | #96 | Opening that contract from a plugin component. Its WIT world (`provider.wit`) is test-only, run by the contract kit. Libraries (`library-provider.wit`) and agent programs (`harness.wit`) already load from plugins. |
| A combined voice mode: speech recognition, any harness and a reading voice | #104, #311 | A speech recognition contract. The design is in [Voice agents](voice-agents.md#a-combined-mode-for-later). |
| Sign-in (OIDC), search and embeddings, notification channels, content sources | #106's list | A first plugin that needs one, then a contract with its own contract suite. |
| The library, book files, actions, long jobs, pages of a plugin's own, sending, and helpers people make themselves | #416 | The design in [What plugins and helpers can do next](plugin-next.md) and [Helpers](creations.md). |
| Home rows from plugins | #99 | The household Home rows ([Home rows](home-rows.md)) and a view slot on phones. |
| Selection actions, study activities, whole screens, themes | #106's list | Each needs a store review under #105. Themes would be tokens and fonts only. |
| Data scopes (`notes:read`, `highlights:propose`, `history:read`), now named in [the next contract](plugin-next.md#permissions) | #88 | A slot that reads or proposes those, with the spoiler fence's rule for it. |

## How to add an extension point

1. Add it to `plugins/wit/plugin.wit`: an export for what the server calls, and an import, linked only with its
   permission, for anything the plugin calls. Put each in an interface of its own, and declare what it offers in the
   manifest. Never add a field or a case to a record or enum that exists: a plugin built before it
   [no longer loads](plugin-next.md#why-only-new-interfaces). Bump the API minor (`API_MINOR` in the host and the SDK).
2. Give it limits and a permission check in the host (`contributions::check`, `imports`, `running`), a wrapper and a
   default in the SDK (`plugins/sdk/rust`), and a fixture plugin in `plugins/fixtures` that tries to break them.
3. Add a row to the tables above that names the tests.
4. If it reaches a device, it uses the view catalog, and it passes the [store checklist](store-compliance.md#checklist-for-a-new-extension-point).
