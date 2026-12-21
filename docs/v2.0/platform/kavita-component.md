# Kavita component

WordPerch bundles the [Kavita adapter](../../../plugins/kavita) at build time. The server checks its digest, its interface and its manifest, then compiles it once per host. The runtime checks the library contract version again before use. The owner does not have to install a separate package to keep an existing connection. Files in the user plugin directory cannot replace the bundle.

The default adapter reads accounts, sections, catalog pages, series details, ordered chapters, authors, search results, covers, reading lists, original files and Kavita positions through the component. The server keeps the key, checks reader grants and applies size and integrity limits while streaming. It strips auth keys returned by the Account endpoint before giving the component a response. Read-only POST requests are confined to the two Kavita query routes. Reading-list changes require a write invocation.

WordPerch owns its checkpoints. As in the native adapter, retrieving a Kavita position does not grant the ability to write a checkpoint back to Kavita. The component reports no progress-write capability. The existing installation review, server replacement and legacy sign-in and password exchange stay in the trusted host. No passwords cross the component boundary.

## Upgrade and recovery

- Keep the existing database, key file, URL, optional private CA, plugin directory and WordPerch public origin. No data conversion, reimport, account relink or schema change is required for this adapter.
- Start the upgraded server normally. The default value of `WORDPERCH_KAVITA_ADAPTER` is `wasm`. A failed component request cannot silently switch adapters.
- For rollback set `WORDPERCH_KAVITA_ADAPTER=native` and restart the same server. To return to the bundled adapter remove the override and restart. Invalid values stop startup.
- A different installation behind the same URL still needs owner review. Retired installations are excluded from automatic digest matching and manual grouping. An exact file can qualify for the older checkpoint recovery flow with a reader-held recovery code.
- To update the bundle, rebuild with `plugins/fixtures/build`, review the source and signed-off digest, and update the digest in [the host](../../../crates/plugins/src/host/providers.rs). Run both suites and the upgrade exercise before publishing.

## Isolated verification

Use the [server and Flutter build instructions](../../contributing/README.md) and a disposable environment with the built server, content helper, Flutter reader, Chromium and Docker. Every Kavita account used here is synthetic.

- Run the shared conformance tests with `tools/dev/cargo nextest run -p wordperch-plugins --test kavita` and `tools/dev/cargo nextest run -p wordperch-kavita --test library_contract`.
- Run `tools/verify household --private-ca` and `tools/verify household --same-origin-replacement` with each adapter. The fixture uses the pinned stock Kavita 0.9.1.4 image. The private CA test requires OpenSSL.
- Run `tests/integration/unified_library.py` for colliding identifiers, offline access and reversible edition grouping. Run `tests/integration/kavita_component.py` with `WORDPERCH_PREVIOUS_SERVER` pointing at the previous server and `WORDPERCH_RUST_SERVER` at the candidate to verify upgrade and rollback. The content helper must be beside each binary.

In a Linux x86-64 debug run, the reference server returned a shelf in 2.21 ms median over 11 warm loopback requests. The component measured 3.02 ms and the native rollback measured 2.21 ms. A 25,168,836-byte fixture took 0.08 s to prepare with the component and 0.05 s with the native adapter. Server peak resident memory in that exercise was 141,844 KiB and 103,492 KiB respectively. These are local observations including the Wasm engine and compilation. Repeat on deployment hardware before using them as capacity estimates.
