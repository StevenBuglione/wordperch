# Extension points

**Decision record for [#106](https://github.com/StevenBuglione/wordperch/issues/106). December 14, 2026. Updated for plugin
API 2, WebAssembly components ([#269](https://github.com/StevenBuglione/wordperch/issues/269)), December 18, 2026.** It extends the
[core boundary](core-boundary.md) record (#88) with every place a plugin or an agent can extend WordPerch today, as the
code stands. For each one it says which API version added it, what it may and may not touch, and the test that holds it
to that. Slots that are planned but not built are listed at the end, with what has to happen first.

## Three kinds of extension

| Kind | What it does | Built today |
|---|---|---|
| **Providers** | Supply a capability that core calls: a library, an AI model, metadata, a reading assistant. | Library and AI providers are contracts with compiled-in implementations. Metadata sources and reading assistants load from plugin packages: WebAssembly components since #269. |
| **Hooks** | React to a reader's events. | Plugin hooks, as one target of readers' [automations](automations.md). |
| **Contributions** | Add UI or an API to the apps. | Views as data ([Plugin UI as data](plugin-ui.md)) and plugin endpoints. |

Three surfaces sit beside the plugin API: readers' own AI agents over [MCP](mcp.md) (#109), scripts with scoped
[API keys](api-keys.md) (#149), and the signed [plugin registry](plugin-registry.md) (#95) that decides which plugins a
reader gets.

## Rules every extension point shares

The rules hold on both plugin hosts. The table names the Java host's enforcement and tests, which stay for the rollback
until M10. The WebAssembly host (`crates/wordperch-plugins`, #269) enforces each one in `Host::approve`,
`contributions::check`, `imports` and `running`, with the same texts, and tests them in `tests/host.rs`,
`tests/limits.rs`, `tests/hooks.rs`, `tests/registry_host.rs` and the plugin routes' tests.

| Rule | Where it is enforced | Test |
|---|---|---|
| A plugin runs only after the owner approves exactly the permissions its version asks for, and an update asking for more waits for a fresh approval. | `PluginHost.approve`, `PluginRegistries.install` | `PluginHostTest` "a new plugin waits for the owner to approve its permissions"; `PluginRegistryTest.anUpdateAskingForMoreNeedsTheOwnersFreshApprovalAndNeverGoesBack` |
| A contribution needs the extension point's permissions, checked when the plugin contributes it. | `PluginContextImpl.contribute` | `PluginBoundaryTest.aPluginGetsOnlyWhatTheOwnerGranted` (a metadata source without `library:read`) |
| A registry plugin reaches only the readers who turned it on; a directly installed one reaches every reader. | `PluginRegistries.gate`, `registryPluginChosen` | `PluginRegistryTest.approvedPluginsServeOnlyTheReadersWhoTurnThemOn`, `aRegistryPluginsHookIsOfferedOnlyToReadersWhoTurnItOn`, `aRegistryPluginsAiProviderNeedsTheReadersOwnTurnOnBesideTheOwnersGrant` |
| A plugin can't see the server's classes, and its failure stays its own. | `IsolatingClassLoader`, `Extension.use` | `PluginHostTest` "a plugin cannot see the server's classes, and a failing plugin is contained" |
| A WebAssembly plugin reaches nothing but the host's imports, each checked against its grant, and each call is held to fuel, a deadline and a memory cap in an instance of its caller's own. | `package::read` (imports only from `wordperch:plugin/*`), `imports`, `running::Running` | `crates/wordperch-plugins/tests/limits.rs`, `tests/host.rs` |
| Storage is per plugin and needs `storage`. Keys are 1 to 200 characters, values up to a million. | `PluginContextImpl.storage` | `PluginBoundaryTest.aPluginGetsOnlyWhatTheOwnerGranted`; `PluginHostTest` "a plugin without the storage grant cannot use storage" |
| Network access is https to the hosts named by `network:` grants only: no credentials in the address, no redirects followed, requests up to 1 MiB, answers up to 4 MiB, 30 seconds. | `PluginContextImpl.http`, `PluginContextImpl.defaultClient` | `PluginBoundaryTest` (both tests, against a stand-in on 127.0.0.1) |
| Upgrades and removals happen while the server runs; calls in progress finish on the old version. | `PluginHost` | `PluginHostTest` "a call in progress finishes on the old version during an upgrade", "install, upgrade and uninstall without restarting" |
| Readers' data survives an uninstall unless the owner deletes it. | `PluginRegistries` | `PluginRegistryTest.uninstallingKeepsReadersDataUnlessTheOwnerDeletesIt` |

**What isolation does not do.** A JAR plugin runs in the server's process. Its class loader hides WordPerch's classes,
but nothing stops a plugin from calling the JDK's own file or socket APIs. That is why, on the Java host, the owner
installs only plugins they trust and registries are signed. Since #269 a plugin is a WebAssembly component in
wasmtime with no WASI: it has no file, socket, environment or clock of its own, only the host's imports, so the rules
above bind every plugin and not only those that use the context they are given. Owners still approve each permission,
and registries are still signed.

## The extension points

### Plugin packages

Each is an export of `plugins/wit/plugin.wit` in plugin API 2.0. "Since" is the plugin API 1 minor that added it to the
Java system; plugin API 2 has had all five from its start.

| Extension point | Since | May | May not | Tests |
|---|---|---|---|---|
| `MetadataSources` | 1.0 | Offer candidates for a book's metadata from its title, with `library:read`, to readers it serves (#95). At most 5 candidates from each source, within 15 seconds. | See the reader, the book's text or anything but its title. Change the catalog: the owner picks a suggestion. | `PluginBoundaryTest.aPluginGetsOnlyWhatTheOwnerGranted` (the grant). The suggestions route has no client yet (see below). |
| `ReadingAssistants` | 1.0 | Answer about a passage, with `text:read`. Core wraps it as an AI provider, so the same grants, spoiler fence, grounding check and receipts apply. | Read past the passage it is given, or answer without quoting it. | `ReadingAssistantContract`; `PluginKitSamplesTest.theAssistantSampleInstallsAndAnswersWithAQuoteFromThePassage` |
| `Endpoints` | 1.0 | Serve JSON under `/api/v2/plugins/{id}/api/…` to the owner, readers or a paired TV, as `Caller(role, readerId)`. Bodies up to 1 MiB, 30 seconds. Changes need the app's origin. | Answer a reader when marked `Access.OWNER`. Register the same method and path twice. | `PluginServerTest.pluginsChangeWhileTheServerKeepsRunning`; `PluginRegistryTest.anOwnerOnlyEndpointAnswersOnlyTheOwner`, `approvedPluginsServeOnlyTheReadersWhoTurnThemOn` |
| `Views` | 1.0; actions, `READER` slot 1.10 | Contribute data trees from the closed catalog to Home (TV), Settings, a book's Details and the reader's More menu. Run its own declared actions on the server. | Ship code, HTML or a web view. Name an undeclared action. Exceed the [limits](plugin-ui.md#limits). Show a reader an owner-only view. See a book's title without `library:read`. | `PluginViewsTest` (server), `PluginKitSamplesTest`, `ViewSchemaTest`, `HelloAssistantViewsTest`; see [Plugin UI as data](plugin-ui.md#proof) |
| `Hooks` | 1.9 | Receive the reader events the owner granted with `events:<kind>`, once a reader adds the hook as an automation. | Receive an event kind it wasn't granted, a private book's text, more than the capped quote, or another reader's events. | `HookPluginTest.aHookReceivesOnlyTheEventsTheOwnerGranted`; `AutomationsTest.aPluginHookIsAnAutomationLikeAnyOther`, `aPrivateBookSendsNoTextAndQuotesAreCapped`, `readersNeverReachEachOthersAutomationsOrEvents`; `PluginRegistryTest.aRegistryPluginsHookIsOfferedOnlyToReadersWhoTurnItOn` |

### Provider contracts

These are versioned with the plugin API, but the server builds their implementations in. Loading them from plugins is
[#90](https://github.com/StevenBuglione/wordperch/issues/90) (library) and [#191](https://github.com/StevenBuglione/wordperch/issues/191) (AI).

| Contract | Since | May | May not | Tests |
|---|---|---|---|---|
| `LibraryProvider` | 1.1 | Supply a reader's sections, books, content and progress, through the reader's own library account. | Show an account anything outside its own view, ignore the account's download right, write progress it didn't declare, or fail with codes outside the contract. | `LibraryProviderContract` (run for Kavita, the native protocol, in-memory and hello-library providers); `LibraryProviderFlowTest.theLibrarysRightsStillApply` |
| `IntelligenceProvider` and `ProviderDeclaration` | 1.1, extended through 1.13 | Run the tasks it declares, for readers the owner granted, on each reader's own account, with drafts grounded in the passage. Reach only the hosts it declares (`hosts`, 1.11). Declare its branding and where its models come from, and list them with `models` (1.13). | List a model it doesn't serve, have core load its logo or colors, run an undeclared task or another model, send to an upstream that can't write the format, run for a signed-out or revoked reader, use another reader's account, return an ungrounded draft, retry an interrupted reply, exceed the reader's spend bound, report an undeclared host, let a code or key reach a log, or sign in anywhere but its declared host. A subject must drive each check that steers its stand-in, or waive it with a reason. | `ProviderContract` in `plugins/testing/provider-contract` ([checklist](../intelligence/provider-plugins.md#adding-a-provider-71)); `ProviderDeclarationTest`; `TheSuiteCatchesTest` |
| Speech, transcription and image description | 1.11, experimental (`@ExperimentalModalities`) | `SpeechProvider`, `TranscriptionProvider` and `ImageDescriptionProvider`, each declaring one task with exactly its modalities. Audio and images arrive only in a request built from the reader's own `ReaderChoice`. | Declare another modality shape, make images, take live voice (that stays the conversation's), send what it doesn't support, or repeat text in a failure. Slots for #104 and #72; nothing registers them yet. | `SpeechContract`, `TranscriptionContract`, `ImageDescriptionContract` against their stand-ins; `ProviderDeclarationTest.eachModalityTaskTakesExactlyItsOwnModalities` |
| Live voice and actions | 1.13, experimental (`@ExperimentalModalities`) for voice | `RealtimeVoiceProvider` declares the conversation task alone, live, voice both ways, and runs one conversation per `open`. Any provider may declare `ProviderDeclaration.actions` it proposes; core takes one only through `ActionGate`: offered, for a finished turn, once. | Answer an unfinished turn, propose an action core didn't offer or for a piece of a turn, act on the library itself, or declare an unknown action or one on another task. The Codex voice (#170) declares itself this way; nothing loads one from a plugin yet. | `RealtimeVoiceContract` and `ActionContract`, each against its own stand-in; `ProviderDeclarationTest.unknownOrConflictingVoiceIsRefused`, `unknownOrConflictingActionsAreRefused`; `CodexVoiceTest.aVoiceWithUnknownOrConflictingCapabilitiesStaysUnavailable` |

### Beside the plugin API

| Surface | Version | May | May not | Tests |
|---|---|---|---|---|
| MCP for readers' agents (#109) | MCP 2025-11-25, 2025-06-18 and 2025-03-26 | 8 read tools over the reader's own library and notes. With the token's change switch, `create_note` and `add_bookmark`. | See books outside the reader's libraries or age limit, read past what the reader has read, take more than 2,000 characters a call or 12,000 a book a day, reach a book private from AI, or keep working after the owner turns AI off for the reader. | `AgentMcpTest` |
| Plugin registry (#95) | `wordperch-registry-1` | List signed packages for the owner to install, within the API range the server supports. | Install a package whose signature, digest, manifest or API range doesn't match, or go back to an older version. | `PluginRegistryTest.theOwnerAddsARegistryAndSeesWhichPackagesMayBeInstalled`, `aTamperedOrMislabelledPackageIsRefusedBeforeAnythingRuns` |

## Decisions

### Versioning

- The plugin API has a major and a minor: 2.0 since #269, the WIT package `wordperch:plugin@2.0.0` (the Java system
  reached 1.13). A minor only adds: new interfaces, new functions, new parts. A component imports only the interfaces
  it uses, and the SDK exports every interface with an empty answer for those a plugin doesn't write, so a plugin
  built for an older minor keeps loading. A plugin names the minor it needs in `apiMinor`, and an older server refuses
  it with a plain message (#110).
- Every extension point and contract above records the minor that added it, in `PluginApi`'s history.
- A new major keeps a shim for the previous major for one major, as #88 decided. Plugin API 2 is the exception: JVM
  bytecode can't run in the WebAssembly host, so its plugins were rewritten as components, and the Kotlin server keeps
  loading JARs only as the rollback until M10. The Rust host lists a leftover JAR as failed, with the reason.
- Registries list each package's API range; a server installs only packages whose range includes its own version.

### Permissions per slot

| Permission | Grants | Checked |
|---|---|---|
| `storage` | The plugin's own key-value store. | On every call. |
| `library:read` | Metadata sources, and a book's title in views. | On contribution; per request for titles. |
| `text:read` | Reading assistants: a declaration that passages are sent, shown to the owner. | On contribution. |
| `network:<host>` | https to that host, or `*.` for its subdomains. | On every request. |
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
| Library and AI providers from plugins | #89, #96 | #209, #191: opening those contracts from plugin components. Their WIT worlds (`library-provider.wit`, `provider.wit`) are test-only today, run by the contract kits. |
| A voice provider contract | #104 | The voice work; today only the `live` capability rule exists. |
| Sign-in (OIDC), search and embeddings, backup targets, notification channels, content sources | #106's list | A first plugin that needs one, then a contract with its own contract suite. |
| Home rows from plugins | #99 | The household Home rows ([Home rows](home-rows.md)) and a view slot on phones. |
| Selection actions, study activities, whole screens, themes | #106's list | Each needs a store review under #105. Themes would be tokens and fonts only. |
| Data scopes (`notes:read`, `highlights:propose`, `history:read`) | #88 | A slot that reads or proposes those, with the spoiler fence's rule for it. |

## How to add an extension point

1. Add it to `plugins/wit/plugin.wit`: an export for what the server calls, and an import, linked only with its
   permission, for anything the plugin calls. Bump the API minor (`API_MINOR` in the host and the SDK) and list it in
   the contribution record if `start` declares it.
2. Give it limits and a permission check in the host (`contributions::check`, `imports`, `running`), a wrapper and a
   default in the SDK (`plugins/sdk/rust`), and a fixture plugin in `plugins/fixtures` that tries to break them.
3. Add a row to the tables above that names the tests.
4. If it reaches a device, it uses the view catalog, and it passes the [store checklist](store-compliance.md#checklist-for-a-new-extension-point).
