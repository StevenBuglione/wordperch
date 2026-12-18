# Hello Library: a WordPerch library plugin

> **Retired: the Java plugin system.** This JAR sample and its guide are for plugin API 1, which the WebAssembly host
> replaced in [#269](https://github.com/StevenBuglione/wordperch/issues/269). They stay for the rollback to the Kotlin
> server until M10 removes them. Build new plugins with `tools/plugin-kit/new`, which makes a WebAssembly plugin with
> its own guide; this sample's WebAssembly version is `plugins/samples-rs/hello-library`.

This guide is for the coding agent building this plugin. Follow it from top to bottom. It was written by
`tools/plugin-kit/new library hello-library` ([#110](https://github.com/StevenBuglione/wordperch/issues/110)), and the
folder you are in already builds and passes its contract:

```bash
./gradlew :plugins:samples:hello-library:test
```

Run that after every change. Use `tools/dev/gradlew` on the NixOS workstation. When it passes, the plugin does what
WordPerch needs from a library. When it fails, the message names the rule.

## What this plugin is

A library plugin lets WordPerch read books from a library service: a server, a folder or an online catalog. WordPerch
(called **core** below) keeps its own readers, positions, highlights and study data. The library only supplies the
catalog and each book's EPUB, for the account each reader links.

| File | What it is | Change it? |
|---|---|---|
| `src/main/kotlin/.../HelloLibraryUpstream.kt` | The calls the plugin makes to the library service. | Write a client that implements it. |
| `src/main/kotlin/.../HelloLibraryProvider.kt` | Turns the service's answers into WordPerch's `LibraryProvider` contract. | Only when the service has data the contract wants. |
| `src/main/kotlin/.../HelloLibraryPlugin.kt` | The entry point that `main` in plugin.json names. | Rarely. |
| `src/main/resources/META-INF/wordperch/plugin.json` | The manifest that owners approve. | Yes: author, description, permissions. |
| `src/test/kotlin/.../StandInUpstream.kt` | A stand-in for the service, serving a synthetic library. | Make it answer exactly as the real service does. |
| `src/test/kotlin/.../HelloLibraryContractTest.kt` | Runs `LibraryProviderContract` against the provider and the stand-in. | Never weaken it. Add tests beside it. |

## Steps

1. **Learn the service's API** from its own documentation. List, for one account: who it is, its sections, its
   series and their books, covers, each book's file, and the reader's position. Note how the service rejects a bad
   credential and how it limits what an account may see.
2. **Write the client.** Add a class that implements `HelloLibraryUpstream` and calls the service over HTTPS. Use
   `java.net.http.HttpClient` with redirects off, and send requests only to the hosts in plugin.json's `network:`
   permissions. Throw `java.io.IOException` when the service can't be reached.
3. **Make the stand-in match.** Change `StandInUpstream` until it answers the way your client expects the real
   service to: the same shapes, the same visibility, the same failures. Keep serving `ContractLibrary`, the synthetic
   library the contract checks against. Never point a test at the real service or a real account.
4. **Run the contract** (`./gradlew :plugins:samples:hello-library:test`) and fix the provider or the client until it passes.
5. **Fill in plugin.json**: `author`, a `description` that says what is sent where, and the exact `network:` hosts.
   Then run `tools/plugin-kit/check plugins/samples/hello-library`.
6. **Build the JAR** with `./gradlew :plugins:samples:hello-library:jar`. It appears in `build/libs/`. Sign and install it as
   described below.

## The contract

`LibraryProvider` lives in `plugins/api/src/main/kotlin/wordperch/plugin/api/library/LibraryProvider.kt`. The
design record is `docs/v2.0/platform/library-provider.md`. In short:

- **One account at a time.** Every call carries a `ReaderLink`: the credential of one reader's account on the
  library. Answer only with what that account may see, meaning its sections and nothing above its age limit. Core
  narrows the answer further with the owner's permissions.
- **Stable IDs.** IDs are opaque strings that stay the same for the life of the item. The catalog pages in a stable
  order, and a series' `revision` changes whenever its books or their details change.
- **Bytes, not text.** `content` streams the EPUB into core's `ContentSink` in chunks. It never holds the whole book
  in memory, and it stops at the size limit. Its receipt reports the SHA-256 of exactly what it wrote. Core parses
  every book itself, and checks the length and hash again.
- **Only the contract's failure codes.** Throw `LibraryFailure` with a code from `LibraryFailure.CODES`, such as
  `upstream_key_rejected`, `upstream_unavailable`, `book_not_found` or `download_denied`. `HelloLibraryProvider.call`
  already maps `IOException` and stray exceptions to these.
- **Optional capabilities.** Password sign-in, writing positions back, a change feed and reading lists are
  optional. Declare one in `capabilities` only once you implement its operations. The contract then tests them.
  Without the capability, they must fail with `upstream_unsupported`, which the defaults already do.

## Forbidden

The contract and review catch most of these. Never write code that does them:

- **Logging or returning a secret.** Never log, print or put in an exception message a credential, an API key, a
  token or a URL that carries one. `ReaderLink.toString()` is redacted already; keep it that way.
- **Reaching hosts outside the manifest.** Network access goes only to hosts listed as `network:` permissions. No
  redirects to other hosts. Nothing is downloaded and run, and no telemetry is sent.
- **Mixing up readers.** Never cache one account's answers and serve them to another. Never ask the service for
  more than the linked account may see and then filter it yourself.
- **Reading outside the contract.** No file system access outside a temporary file the plugin creates. No database,
  and no other plugin.
- **Using real data in tests.** Real books, real accounts or real keys are forbidden. Use `ContractLibrary`.
- **Blocking threads.** Never block the caller's thread on network or disk outside `Dispatchers.IO`. Let
  cancellation through: rethrow `CancellationException`.

## Sign and install

- **For your own server, today:** in WordPerch, open Admin → Plugins and upload `build/libs/hello-library.jar`. The owner
  sees the plugin's permissions and approves them, and only then does it start. Today a library plugin installs and
  starts, but setup connects libraries only through the built-in kinds. Choosing this plugin in setup waits for the
  library connection model ([#90](https://github.com/StevenBuglione/wordperch/issues/90)).
- **Through a registry** ([#95](https://github.com/StevenBuglione/wordperch/issues/95)), the owner adds a registry's
  index URL and trusts its publisher key. To publish:
  1. Make a key once with `java tools/plugins/SignPluginPackage.java keygen publisher.key`. Keep `publisher.key`
     outside the repository; never commit it.
  2. Sign the JAR with `java tools/plugins/SignPluginPackage.java sign publisher.key build/libs/hello-library.jar`. It
     prints the entry's `package` (`url`, `sha256`, `size`) and `signature` (`key`, `ed25519`). The signature is over
     `wordperch-plugin-package-v1:<sha256 in hex>`.
  3. Add an entry to the index (`"format": "wordperch-registry-1"`) with the same `id`, `version` and `permissions`
     as plugin.json, plus `name`, `description` and `publisher`. Set `"pluginApi": {"min": "1.10"}`, matching
     plugin.json's `api` and `apiMinor`.

  The server refuses a package whose hash, signature, id, version or permissions differ from the entry. It also
  refuses one that needs a newer plugin API than it has. `docs/v2.0/platform/plugin-publishing.md` has the full
  format.
- **A plugin an agent builds is the owner's responsibility.** Say so in the description if you publish it.

## Checklist

The contract suite enforces these. Each line names the test that fails when the rule is broken.

- [ ] The owner's credential names the installation; other accounts get no install ID (`theOwnersCredentialNamesTheInstallation`).
- [ ] Each account is who its credential says (`anAccountIsIdentifiedByItsCredential`). An unknown credential is `upstream_key_rejected` on every call (`anUnknownCredentialIsRejectedEverywhere`).
- [ ] Each account sees only its own sections and nothing above its age limit, however it asks (`eachAccountSeesOnlyItsOwnSections`, `nothingOutsideTheAccountsViewIsReachable`).
- [ ] The catalog pages through every series once, in a stable order, with each row's section and revision (`theCatalogPagesThroughEverySeriesOnceInAStableOrder`, `catalogRowsCarryTheirSectionNameAndARevision`).
- [ ] Books come in reading order with their metadata (`booksComeInReadingOrderWithTheirMetadata`). Series list newest first and narrow to an author or a collection (`seriesListNewestFirstAndNarrowToAnAuthorOrACollection`), and search finds by title (`searchFindsASeriesByTitle`).
- [ ] Covers are bounded images (`coversAreBoundedImages`).
- [ ] Content streams the exact bytes with their hash, and honours the limit and the account's download right (`contentStreamsTheExactBytesWithTheirHash`, `contentHonoursTheLimitAndTheAccountsDownloadRight`).
- [ ] Positions are the account's own (`progressIsTheAccountsOwn`).
- [ ] Optional operations work only when declared (`passwordsAreExchangedOnlyWhenDeclared`, `progressIsWrittenBackOnlyWhenDeclared`, `theChangeFeedStartsWithEverythingVisible`, `readingListsRoundTripWhenDeclared`).
- [ ] Failures use only the contract's codes (`failuresUseOnlyTheContractsCodes`).
- [ ] plugin.json passes `tools/plugin-kit/check` (`ManifestTest`).

Beyond the suite, check these yourself:

- [ ] An unreachable service is `upstream_unavailable` and repeats no credential (`HelloLibraryFailureTest`).
- [ ] The description says what the plugin sends where, and `network:` names only the service's hosts.
