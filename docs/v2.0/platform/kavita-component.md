# Kavita component

Kavita is an ordinary plugin, [`wordperch-plugins/plugins/wordperch-kavita`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wordperch-kavita). It comes with the server on the [shelf](plugin-marketplace.md#the-shelf) and runs only while it is installed and turned on under Plugins ([#349](https://github.com/StevenBuglione/wordperch/issues/349)). The server compiles it once per host, and checks the library contract version again before use. A server that already used Kavita when it was upgraded got the plugin [by itself](plugin-marketplace.md#what-was-part-of-the-server-before).

**Turned off or removed**, its books don't open, except copies already saved on this server. The library stays in the list and says that Kavita is turned off or isn't installed, with a button that puts that right. Its address, accounts, reading progress, notes and grants stay, and everything works again once the plugin is back. Requests for its books answer 503 with `{"code": "upstream_unavailable", "because": "library_plugin_off"}`: an app from before #349 knows only the first, and says the library is offline. Connecting or replacing a Kavita server answers 409 `library_plugin_off`.

**What isn't in the plugin.** Signing in with a Kavita account, checking a Kavita server's address and version when it is connected or replaced, and the password exchange use WordPerch's own Kavita client in [`crates/kavita`](../../../crates/kavita). No password reaches the plugin.

The plugin reads accounts, sections, catalog pages, series details, ordered chapters, authors, search results, covers, reading lists, original files and Kavita positions through the component. The server keeps the key, checks reader grants and applies size and integrity limits while streaming. It strips auth keys returned by the Account endpoint before giving the component a response. Read-only POST requests are confined to the two Kavita query routes. Reading-list changes require a write invocation.

WordPerch owns its checkpoints. Retrieving a Kavita position does not grant the ability to write a checkpoint back to Kavita. The component reports no progress-write capability. The existing installation review, server replacement and legacy sign-in and password exchange stay in the trusted host. No passwords cross the component boundary.

## Upgrade and recovery

- Keep the existing database, key file, URL, optional private CA, plugin directory and WordPerch public origin. No data conversion, reimport, account relink or schema change is required for this adapter.
- Start the upgraded server normally. `WORDPERCH_KAVITA_ADAPTER` is gone, and a server that still sets it ignores it.
- **Go back** on the plugin's page returns to the version before, once there has been one.
- A different installation behind the same URL still needs owner review. Retired installations are excluded from automatic digest matching and manual grouping. An exact file can qualify for the older checkpoint recovery flow with a reader-held recovery code.
- To publish a new version, change its number in `plugin.json`, rebuild with `plugins/fixtures/build` and update its digest in [the reviewed list](../../../crates/plugins/src/reviewed.rs).

## Isolated verification

Use the [server and Flutter build instructions](../../contributing/README.md) and a disposable environment with the built server, content helper, Flutter reader, Chromium and Docker. Every Kavita account used here is synthetic.

- Run the shared conformance tests with `tools/dev/cargo nextest run -p wordperch-plugins --test kavita` and `tools/dev/cargo nextest run -p wordperch-kavita --test library_contract`.
- Run `tools/verify household --private-ca` and `tools/verify household --same-origin-replacement`. The fixture uses the pinned stock Kavita 0.9.1.4 image. The private CA test requires OpenSSL. Each run also pairs a TV: it loses a book when its reader's permission goes, gets it back with the permission, and shows nothing of that reader once it is handed to another.
- Run `tests/integration/flutter_fresh_kavita.py` for an owner's first use on a phone-sized page: an empty Kavita, its first books, two books with the same title, reading, Kavita away and back, and another Kavita at the same address with the move to it. `--screens FOLDER` keeps a picture of every step.
- Run `tests/integration/unified_library.py` for colliding identifiers, offline access and reversible edition grouping. To rehearse the upgrade, set `WORDPERCH_OLDER_SERVER` to a server built before Kavita was a plugin, build the content helper beside both servers, and run `tools/dev/cargo nextest run -p wordperch-server --test restores upgraded --run-ignored only`.

In a Linux x86-64 debug run, the reference server returned a shelf in 2.21 ms median over 11 warm loopback requests. The component measured 3.02 ms and the native client, since removed, 2.21 ms. A 25,168,836-byte fixture took 0.08 s to prepare with the component and 0.05 s with the native adapter. Server peak resident memory in that exercise was 141,844 KiB and 103,492 KiB respectively. These are local observations including the Wasm engine and compilation. Repeat on deployment hardware before using them as capacity estimates.
