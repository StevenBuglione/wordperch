# Connect Stump

WordPerch supports the [Stump 0.1.16 release](https://github.com/stumpapp/stump/releases/tag/v0.1.16) using its [public API](https://www.stumpapp.dev/docs/developer/api). The [component](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wordperch-stump) implements the same first-party library contract as [Kavita](kavita-component.md). Stump keeps its own users, database and files. No server fork is needed.

## Connect a library

1. Use a separate WordPerch owner session to install `plugins/shelf/wordperch-stump.wasm` under Plugins. Review its digest and approve only `library:provide`. Installation alone leaves it inactive.
2. In Libraries choose Stump. Enter the server base address without the API suffix. Use HTTPS. Supply an API key for the Stump server owner to verify the connection. Readers link their own accounts. Keep this key private. WordPerch checks the owner and version before accepting the installation.
3. Each reader signs into WordPerch and connects their own Stump key in Linked libraries. Stump must allow the user to create API keys and download the desired books. The reader credential governs that reader's access. Grant only the library access they need in WordPerch as well.
4. When a key expires or is revoked, issue another key for the same Stump user and reconnect. After an outage retry at the original address. Verify the server owner before replacing an installation. A restored server with the same owner identifier at the same address cannot be distinguished from the original using this API.

## Scope

- The host discards the verification key after setup. It stores reader credentials in the vault and sends the bearer header to the configured installation. The component has no network sockets. Only the reviewed digest can request read queries using POST to the version and GraphQL paths. The host handles bounded file streaming and hashing.
- Catalog pages, series, author and title lookups, tags, language, covers and progress locators use the information available on the server. A file without embedded metadata can appear under its filename. Each series can include up to 3,000 items. A direct series search returns up to 100 results. WordPerch indexes the paginated catalog for library search.
- Stump supplies read-only positions when available. WordPerch saves its own reading progress and notes. The adapter advertises no optional operations. It declines password exchange, collection filters, reading list management, upstream progress writes and a change feed. Other server versions need qualification.
- To disconnect a reader, unlink their library and revoke the key in Stump. To roll back globally, disable the component. Keep the original URL and key material, reinstall the previously approved build and approve its exact digest. Verify access before removing the old configuration. Back up the database and vault key together.

## Verification

Build the Rust server, content helper and Flutter reader using the [contributor guide](../../contributing/README.md). Run `tools/dev/cargo nextest run -p wordperch-plugins --test stump` to exercise the actual component with fixed metadata and progress fixtures. Regenerate or verify the checked-in package using `plugins/fixtures/build --check`. Changes require reviewing the guest queries before updating the [host digest](../../../crates/plugins/src/host/providers.rs).

Run `tests/integration/stump_library.py` in the integration environment with Docker. It binds a digest-pinned Linux Stump server to loopback with a read-only synthetic library and disposable accounts. The check exercises approval, single-item result pages, search, a cover, a 24 MiB streamed EPUB, cached download denial, an outage, revocation, timed key expiry, reader isolation, relinking, progress and notes. It verifies one edition with three distinct source connections using a real Stump instance, the managed folder library and the bundled Kavita adapter against a protocol fixture. The [stock Kavita tests](kavita-component.md) run separately.
