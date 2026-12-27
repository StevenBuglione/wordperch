# Plugin developer kit

The [official plugin collection](plugin-collection.md) is maintained in a separate repository. This repository owns the SDK, CLI, examples and host tests.

**Decision record for [#110](https://github.com/StevenBuglione/wordperch/issues/110). December 14, 2026. Updated for
WebAssembly and plugin API 2 ([#269](https://github.com/StevenBuglione/wordperch/issues/269)), December 18, 2026, and for
authors without a WordPerch checkout ([#309](https://github.com/StevenBuglione/wordperch/issues/309)), December 21, 2026.**

The goal: a reader asks their coding agent to "make a WordPerch plugin that sends my highlights to Anki", and gets a
plugin that installs on their server and works. The kit is written for that agent. It reads files, runs commands and
fixes what fails, so every rule is in a file it can open and a test it can run.

A plugin is a Rust crate on the `wordperch-plugin` SDK, built for `wasm32-unknown-unknown` and packed as a
WebAssembly component for plugin API 2 ([Plugins become WebAssembly components](rust-server.md#plugins-become-webassembly-components)).

## What ships

| Piece | Where | What it does |
|---|---|---|
| Scaffold | `wordperch-plugin new <kind> <name> [--into …] [--label …] [--sdk …]` | Makes a plugin in a folder anywhere, as a crate of its own with the plugins' lints, format and release profile. It refuses an existing folder, an invalid id, a name Cargo or WordPerch's own crates use, and a label that would break the code. `tools/plugin-kit/new` runs it for a checkout: the plugin lands in `plugins/<name>` and joins the plugins' Cargo workspace. |
| One command to test | `wordperch-plugin test` | Run in the plugin's folder. Checks `plugin.json`, runs the tests, builds the package and checks it. Each failure is a sentence that says what is wrong and one that says what to change. |
| Contract tests | `reading_aloud_contract!`, `reading_assistant_contract!`, `library_contract!`, `agent_harness_contract!`, `voice_agent_contract!`, `background_music_contract!`, `backup_storage_contract!`, `facts_contract!` in the SDK | The rules a plugin must keep, run on the answers its author recorded. `wordperch-plugin test` refuses a plugin that provides reading aloud, a library, background music, backup storage, facts, an agent harness or a voice agent and doesn't run them. |
| SDK | `plugins/sdk/rust` (`wordperch-plugin`), `plugins/sdk/library` (`wordperch-plugin-library`), `plugins/sdk/harness` (`wordperch-harness`) | Typed host calls, a test host that answers as the server does, and the contract tests. Library and agent harness plugins have crates of their own because their components export different worlds. |
| Templates | `plugins/sdk/cli/templates` | One folder per kind, built into the command, and the parts they share. Each passes rustfmt, clippy, its tests and the package check as generated, under any valid name. |
| Guides | `AGENTS.md` in each template, copied into each plugin | For coding agents, followed end to end. Each says what the kind can do today, how to test, build, pack and check, what is forbidden, the limits the server enforces, how to sign and install, and the checklist, naming each test. |
| Build | `plugins/fixtures/build` (`nix build .#plugin-fixtures`) | Builds the fixtures, examples and scaffolded plugins with pinned nixpkgs' rustc and LLD in the Nix sandbox, offline, from `plugins/Cargo.lock`, and packs each with `wordperch-plugin pack`. A scaffolded plugin's package lands at `<folder>/<plugin id>.wasm` with its digest in `plugins/fixtures/SHA256SUMS`. It also verifies the independently built offline shelf and its review ledger. |
| Validator | `tools/plugin-kit/check <plugin folder, plugin.json or package>…` | Runs `wordperch-plugin check` (`plugins/sdk/cli`). On a manifest: the server's rules (`Manifest::problems`) plus the kit's, which refuse unknown fields and name a `main` class plainly. On a package: everything the host refuses before running it (not a component, no manifest section or two, imports outside `wordperch:plugin/*`, a missing export). It names each problem in plain words and exits 1 on any. Advice, such as a missing author or a wildcard host, is printed but doesn't fail. |
| Schema | `tools/plugin-kit/plugin.schema.json` | JSON Schema (2020-12) for `plugin.json`, plugin API 2: `api` is 2, `apiMinor` is optional (today's is 8), and `main` is gone. `crates/plugins/tests/kit_schema.rs` keeps its patterns, permissions, event kinds, setting types, required fields and API version equal to the host's manifest rules; `plugins/sdk/cli/tests/schema.rs` keeps its fields equal to the SDK's. |
| View schema | `tools/plugin-kit/view.schema.json` | JSON Schema for a plugin view's tree ([Plugin UI as data](plugin-ui.md)). `crates/plugins/tests/kit_schema.rs` keeps its parts, fields and limits equal to `ViewNode`'s, and the SDK writes and checks trees as the server does. |
| Samples | `plugins/samples/hello-{library,provider,assistant,voice,agent,talk,music,remote,folder,storage,facts}` | Samples on the SDK, with the test-only contract components `hello-library-contract` and `hello-provider-contract`. `hello-library` connects a server that speaks the [WordPerch Library Protocol](library-protocol.md), as the `library` template does. `hello-talk` is a [voice agent](voice-agents.md). `hello-music` streams [background music](background-music.md) and `hello-remote` controls a speaker. `hello-storage` keeps [backup copies](backup-storage.md) on a small file server. `hello-facts` is an [outside source](#sources-of-facts-about-people-and-books). `hello-folder` plays audio files from a folder the owner chooses, and is where to start for [any plugin that works from files](background-music.md#folders-for-any-plugin). |
| Publishing | `wordperch-plugin catalog` | Writes a registry's catalog from its packages, after checking them. Standard tools (`wkg`, `oras`, `cosign`) publish and sign. See [Publishing a plugin](plugin-publishing.md). |

## Kinds and where they run today

| Kind | What the template does | Runs on today's server |
|---|---|---|
| `library` | Speaks the [WordPerch Library Protocol](library-protocol.md), with a pretend server for its tests. | **Yes.** After approval, the owner adds a library with its address and each reader links an account. |
| `reading-aloud` | Reads aloud with a speech service that offers `v1/audio/speech`. | **Yes.** The owner enters the service's address and key. |
| `background-music` | Streams [music](background-music.md) from a small music server while someone reads, with a pretend server for its tests. | **Yes.** The owner enters the server's address and chooses which readers may listen. For music from files, start from `hello-folder`. |
| `backup-storage` | Keeps encrypted [backup copies](backup-storage.md) on a small file server, with a pretend server for its tests. | **Installs and passes its contract tests.** The app sets up [S3 storage](backup-storage.md) only. |
| `assistant` | A reading assistant (`Contributions::reading_assistant`) on a `Model`, with a stand-in model, every quote checked against the passage, and a Settings page whose choices are each reader's own (`reader_storage`). | **Yes.** After the owner approves `text:read` and `storage`, it appears among the reading providers and its page in Settings → Plugins. |
| `agent-harness` | Runs an AI vendor's own program in the sandbox ([contract](harness-contract.md)), with a pretend program for its tests. | **Yes.** The owner approves the plugin, then accepts the vendor's terms before anything is downloaded. |
| `provider` | Starts and logs that it is installed. | **Installs and starts, nothing more.** The server registers no AI provider of this kind. To bring an AI program, make an `agent-harness` plugin. `hello-provider-contract` implements the test-only `provider-plugin` world. |

[Voice agents](voice-agents.md) have a contract and a sample, `hello-talk`, but no template yet. Start from the sample.
A new kind is one new folder in `plugins/sdk/cli/templates`.

A plugin WordPerch hasn't reviewed runs only once the owner turns on
[developer plugins](wasm-runtime.md#developer-plugins).

Each guide says this plainly, so an agent doesn't promise more than the server does. A package runs where the
WebAssembly plugin host does: on the Rust server.

## Sources of facts about people and books

A plugin that provides `facts` connects an outside source, such as Open Library, a national library or a fan-made
database. It can answer about people, books or both. The first use is author pages
([#372](https://github.com/StevenBuglione/wordperch/issues/372)), and books use the same contract
([#374](https://github.com/StevenBuglione/wordperch/issues/374)).

**The plugin says what to ask and reads the answer. The server does everything else.** It sends every request, keeps to
the source's limits, adds the owner's key, decides which record is the right one, checks licences, cleans text, keeps
the answers and says where each came from. So a source is usually a few functions that build an address and read JSON.

### plugin.json

```json
{
  "id": "hello-facts",
  "name": "Hello Facts",
  "version": "1.0.0",
  "api": 2,
  "apiMinor": 8,
  "description": "Looks up authors and books in a small example catalogue.",
  "permissions": ["network:catalogue.example.org"],
  "settings": [{ "key": "token", "label": "Key", "type": "SECRET", "required": true }],
  "provides": [{ "contract": "facts", "version": 1 }],
  "facts": {
    "people": { "reads": ["hello-author"], "finds": true, "supplies": ["biography", "years", "identifiers"] },
    "books": { "reads": ["isbn"], "supplies": ["title", "authors", "identifiers"] },
    "perMinute": 60,
    "perDay": 5000,
    "key": { "setting": "token", "host": "catalogue.example.org", "header": "Authorization", "before": "Bearer " }
  },
  "data": {
    "sends": "Names of authors, titles and identifiers of books",
    "to": "The example catalogue",
    "kept": "The plugin keeps nothing",
    "paidBy": "NOBODY",
    "signIn": "OWNER_KEY"
  }
}
```

| Field | What it means |
|---|---|
| `permissions` | One `network:` entry for each host. The server asks no other host, also when a source answers with a redirect or a picture's address. It uses https only and never asks an address on the home network. |
| `reads` | The kinds of identifier the source can look up. There is no fixed list. Use a common name where one exists (`isbn`, `doi`, `wikidata`, `viaf`, `openlibrary-author`, `openlibrary-work`), otherwise one of your own. A kind is lower-case words joined by dashes. |
| `finds` | The source can search by name or title. |
| `supplies` | The fields it fills. For people: `biography`, `portrait`, `years`, `sortName`, `identifiers`, `facts`. For books: `title`, `subtitle`, `authors`, `series`, `description`, `published`, `firstPublished`, `language`, `publisher`, `pages`, `subjects`, `covers`, `identifiers`, `facts`. The admin sees this list, and the server drops a field that isn't on it. |
| `languages` | For people, the languages a biography can be in, such as `["en", "es"]`. Leave it out if the source has one text for each person. List every language's host in `permissions` too. |
| `perMinute`, `perDay` | The source's own limits. The server spreads requests evenly and stops for the day at `perDay`. |
| `key` | Leave it out if the source needs none. The owner enters the key in the plugin's settings. The server puts it in the `header` (after `before`) or the `query` field, on requests to `host` only. The plugin never sees it: `settings::get` gives `None` for it. |

The server asks a source nothing until an admin [turns it on in the app](outside-sources.md#who-turns-it-on). An update that
lists another host or another field is asked nothing until an admin agrees again.

Tests and the sample to copy are in [`plugins/samples/hello-facts`](../../../plugins/samples/hello-facts). Copy its
`Cargo.toml` too: a source needs `wordperch-plugin`, and `serde` and `serde_json` to read JSON. `paidBy` is `NOBODY`,
`OWNER` or `READER`. `signIn` is `NONE`, or `OWNER_KEY` with a key.

### The code

```rust
use wordperch_plugin::facts::{Facts, Person, Question, Reply, Request, Step, encoded};
use wordperch_plugin::{Contributions, Plugin};

#[derive(serde::Deserialize)]
struct Author {
    id: String,
    name: String,
}

#[derive(Default)]
struct HelloFacts;

impl Plugin for HelloFacts {
    fn start(&self) -> Result<Contributions, String> {
        Ok(Contributions::default())
    }
}

impl Facts for HelloFacts {
    fn begin(&self, question: &Question) -> Step {
        match question {
            Question::ReadPerson(asked) => {
                let id = encoded(&asked.identifier.value);
                Request::get(format!("https://catalogue.example.org/authors/{id}")).note("author")
            }
            Question::FindPeople(_) | Question::ReadBook(_) | Question::FindBooks(_) => Step::Nothing,
        }
    }

    fn next(&self, _question: &Question, note: &str, reply: &Reply) -> Step {
        if let Some(step) = reply.refusal() {
            return step;
        }
        match (note, serde_json::from_str::<Author>(&reply.body)) {
            ("author", Ok(author)) => Step::People(vec![Person::new(author.id, author.name)]),
            _ => Step::Failed("The catalogue's answer could not be read.".to_owned()),
        }
    }
}

wordperch_plugin::export!(HelloFacts, facts);
```

`begin` gets a question and gives the first step. Each `Step::Ask` holds one request and a `note`. The server sends the
request and calls `next` with the same question, that note and the reply. **Keep what you need between steps in the
note.** Nothing else is remembered. For several values, write JSON into it. A note is at most 64 KiB, and a question may
take at most eight requests.

| Question | Holds | Answer with |
|---|---|---|
| `ReadPerson` | A `PersonLookup { identifier, languages, otherwise }`, with an `Identifier { kind, value }` of a kind in `reads` | The one record with that identifier |
| `ReadBook` | One `Identifier { kind, value }`, of a kind in `reads` | The one record with that identifier |
| `FindPeople(PersonQuery)` | `names`, the usual one first, and `works`: books by this person, each a `KnownWork` with `title` and `identifiers` | Up to ten candidates |
| `FindBooks(BookQuery)` | `title`, `authors`, and `language`, `published` and `series` if known | Up to ten candidates |

| Step | When |
|---|---|
| `request.note("…")` | Something else has to be asked first. `Request::get(address)`, `Request::post(address, body, content_type)` and `with_header(name, value)` build requests. Pass what you put in an address through `encoded`. |
| `Step::People(…)`, `Step::Books(…)` | The records, in the source's own order. |
| `Step::Nothing` | The source answered and has nothing. It isn't asked again for months. |
| `Step::Busy(Some(seconds))` | The source wants fewer requests. The server waits. |
| `Step::Failed("…")` | The source is down or the answer makes no sense. It is asked again another day. |

`reply.refusal()` turns the usual status codes into the right step: 404 and 410 into `Nothing`, 429 and 503 into `Busy`
with the seconds from `Retry-After`, and any other code outside 200 to 299 into `Failed`. A `Reply` has `status`, `body`
(text) and `header(name)`. The server follows redirects itself.

### Records

Start with `Person::new(id, name)` or `Book::new(id, title)` and set what the source has. Everything else may stay empty.
These two records have every field filled. The comments name the entry in `supplies` when it differs from the field.

```rust
use wordperch_plugin::facts::{
    Book, BookIdentifier, Contributor, Credit, CreditedText, Fact, FactValue, Identifier, KnownWork, Level, Person,
    Picture, SeriesPlace,
};

fn credit(page: &str, licence: &str) -> Credit {
    Credit {
        link: Some(page.to_owned()),              // the page people can open
        licence: Some(licence.to_owned()),
        licence_link: None,                       // the licence's own page
        creator: Some("C. Andras".to_owned()),    // who made it, as plain text
    }
}

fn person() -> Person {
    let page = "https://catalogue.example.org/authors/7";
    let mut person = Person::new("7", "Jane Austen");             // becomes the first of names
    person.names.push("A Lady".to_owned());                       // always kept, not in supplies
    person.works = vec![KnownWork {                               // always kept, not in supplies
        title: "Emma".to_owned(),
        identifiers: vec![Identifier::new("isbn", "9780141439587")],
    }];
    person.sort_name = Some("Austen, Jane".to_owned());           // sortName
    person.link = Some(page.to_owned());                          // the record's page; always kept
    person.identifiers = vec![Identifier::new("hello-author", "7"), Identifier::new("wikidata", "Q36322")];
    person.born = Some("1775-12-16".to_owned());                  // years
    person.died = Some("1817-07-18".to_owned());                  // years
    person.biographies = vec![CreditedText {
        text: "English novelist.".to_owned(),
        language: Some("en".to_owned()),                          // a BCP 47 code
        credit: credit(page, "CC BY-SA 4.0"),
    }];
    person.portrait = Some(Picture {
        address: "https://catalogue.example.org/portraits/7.jpg".to_owned(),
        width: Some(600),
        height: Some(800),
        credit: credit(page, "Public domain"),
    });
    person.facts = vec![Fact {
        label: "Born in".to_owned(),
        values: vec![FactValue::Text("Steventon".to_owned())],    // or Number(f64), Date(String), Link(String)
    }];
    person
}

fn book() -> Book {
    let page = "https://catalogue.example.org/works/1";
    let mut book = Book::new("1", "Emma");                        // title is an Option<String>
    book.subtitle = Some("A Novel".to_owned());
    book.link = Some(page.to_owned());
    book.credit = credit(page, "CC0");                            // for everything without a credit of its own
    book.identifiers = vec![
        BookIdentifier::new("isbn", "9780141439587", Level::Edition),
        BookIdentifier::new("wikidata", "Q223880", Level::Work),
    ];
    book.authors = vec![Contributor {
        name: "Jane Austen".to_owned(),
        role: None,                                               // None for the author, else such as "translator"
        identifiers: vec![Identifier::new("hello-author", "7")],
    }];
    book.series = vec![SeriesPlace {
        name: "The novels".to_owned(),
        number: Some("4".to_owned()),                             // text, because 1.5 and "4a" exist
        identifiers: Vec::new(),
    }];
    book.published = Some("2003-05-06".to_owned());               // this edition
    book.first_published = Some(1815);                            // firstPublished: the work, a year
    book.language = Some("en".to_owned());
    book.publisher = Some("Penguin".to_owned());
    book.pages = Some(474);
    book.subjects = vec!["Fiction".to_owned()];
    book                                                          // description is a CreditedText, covers are Pictures
}
```

- `id` is the source's own id for the record. `identifiers` are every id it knows, also other sources'. The next source
  goes on from them, so they are often the most useful part. Repeat the record's own id there under your own kind.
- A book's identifier says whether it is the whole work's (`Level::Work`) or one edition's (`Level::Edition`, such as an
  ISBN). The server doesn't take an edition's date or pages for the work's.
- **Never choose between candidates.** Give all of them with their identifiers. The server compares names and books, and
  shows nothing if two different people fit.
- `names` holds every name, pen names too. `works` holds the person's books, with identifiers. Both help the server
  tell two people of the same name apart.
- Dates are text, as precise as the source has them: `1775-12-16`, `1775-12` or `1775`.
- Text may contain markup. The server removes it, and links too, and shortens long text.
- `languages` in a `PersonLookup` are those a biography is still wanted in, the most wanted first. Add one text to
  `biographies` for each that the source has. If it lacks one, also add the language in `otherwise`, when that is
  given. The list is empty for a source whose manifest has no `languages`: give the one text it has.
- `Credit` says where a biography, description or picture is from and on what terms. Copy `licence` from the source's
  data, such as `CC BY-SA 4.0`, and never guess it. **A picture without a licence that allows reuse isn't shown.**
- A `Picture` is an address. The server fetches it, so its host needs a `network:` permission. If that is the
  key's host, the key is sent along.
- `facts` hold what the server has no field for: a `label` and values that are `Text`, `Number`, `Date` or `Link`. They
  are kept as this source's own.
- The same question and replies must give the same answer. Don't use the clock, storage or chance.

### Tests

The test host runs the steps as the server does, with replies you wrote down.

```rust
use wordperch_plugin::facts::{Identifier, Question};
use wordperch_plugin::test_host::{Recorded, TestHost};

fn host() -> TestHost<HelloFacts> {
    TestHost::new(include_str!("../plugin.json")).with_answer(Recorded::get(
        "https://catalogue.example.org/authors/7",
        200,
        r#"{"id":"7","name":"Jane Austen"}"#,
    ))
}

fn question() -> Question {
    Question::ReadPerson(Identifier::new("hello-author", "7").into())
}

wordperch_plugin::facts_contract!(host, question);
```

`host().ask(&question())` gives the last step, for your own tests. `Recorded::get(address, status, body)` and
`Recorded::post(…)` match the whole address, and a request with no recorded answer fails the test. Settings don't have to
be filled in. A plugin is a `cdylib`, so its tests live in `src`.

Give `facts_contract!` one question of each kind the plugin answers: `facts_contract!(host, author, book)`. It checks that
the manifest lists what the plugin does, that the answer is about what was asked and complete enough to match, that the
same question has the same answer, and that a refusal keeps its meaning.
`wordperch-plugin test` refuses a facts plugin without it. Never send real requests from a test.

## Every plugin is on the Plugins page

**Nothing under `plugins` runs unless an admin can see it under Plugins, turn it off and remove it** ([#349](https://github.com/StevenBuglione/wordperch/issues/349)). S3 storage, Kavita and the format for an owner's own voice service were once compiled into the server. They worked, but no page listed them and nobody could remove them. To ship a plugin with WordPerch, put it on the [shelf](plugin-marketplace.md#the-shelf). Never embed its package in a server crate, read it from `plugins/`, or give it a way to run beside the installed ones.

| What keeps it so | Where |
|---|---|
| Only `host/package.rs` can turn bytes into something that runs. A `Package` can't hand out its component, and `Approved`, which can, needs an installed plugin that is on, has the permissions it asks for and isn't blocked. Other code doesn't compile. | [`crates/plugins/src/host/package.rs`](../../../crates/plugins/src/host/package.rs) |
| No server crate embeds a WebAssembly file, reads one from `plugins/` or opens one itself. | [`crates/architecture/tests/installed_plugins.rs`](../../../crates/architecture/tests/installed_plugins.rs) |
| Every folder in `plugins` with a `plugin.json` is on the shelf. The SDK, WIT, samples, test fixtures, contract snapshots and shelf have separate checks. | The same file |
| One plugin of every kind is installed, found in both lists, turned off and removed, and has to stop each time. A new contract needs a new `Kind`, and that doesn't compile until this test says how to start one. | [`every_kind.rs`](../../../crates/http/src/api/marketplace/tests/every_kind.rs), [`kinds.rs`](../../../crates/plugins/src/kinds.rs) |

**When a plugin is off, what depends on it says so.** A feature that needs one asks `marketplace::need` and shows the plugin's name and state, with a button to install it or turn it on. It never reports a failure for something the admin chose. `Kind::stops` holds the sentence people read before they turn a plugin off or remove it: what stops and what is kept.

## Research questions

**How do we measure success?** The kit counts as working when an agent builds a plugin from the guide alone and
passes the harness on its first or second try. The kit makes that measurable:
- A scaffold passes as generated, so the agent starts from green.
- Every rule fails a named test, and the guide's checklist lists those names.
- `wordperch-plugin test` gives each problem in a sentence, with what to change.

The trial itself is a later step, with a sandboxed agent, synthetic data and the kinds as targets.

**Which reference plugins ship?** One per kind: a library, reading aloud, background music, an agent harness, an AI provider and a reading assistant.
Plugin API 2 also has endpoints, views, hooks, metadata sources and schedules. Open Library ([`wordperch-plugins/plugins/openlibrary`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/openlibrary)) shows a metadata
source and a view, and the test fixtures in `plugins/fixtures` show endpoints, hooks and schedules. Those kinds get
templates when an agent needs one.

**How do versions stay compatible?**
- The manifest names its API major (`api`, 2) and optionally the minor it needs (`apiMinor`).
- A server loads only its own major, and refuses a plugin built for a newer minor. Minors only add.
- The WIT package `wordperch:plugin@2.0.0` is the contract. A component imports only the interfaces it uses and the SDK
  exports all seven, so a plugin keeps loading when a minor adds an interface.
- The #95 registry carries a plugin API range for each package and checks it before install. Entries for 1.x are
  refused with `plugin_api_mismatch`.

**Who is responsible for a plugin an agent builds?** The owner who installs it, as with any plugin. The guides say so
and ask the agent to say so in a published plugin's description. The server's protections don't depend on who wrote
the plugin:
- The owner approves exactly the permissions the plugin lists before it runs.
- The component runs in wasmtime with no WASI. It reaches nothing but the host's imports, each checked against its
  grant, and it is held to fuel, a deadline and a memory cap per call ([limits](plugin-publishing.md#limits)).
- Network access goes only to `network:` hosts, and the server makes every request.
- Every AI draft is grounded by core.
- Registry plugins need a signature from a key the owner trusts, and each reader turns them on for themselves (#95).

## Alternatives considered

- **A scaffold script in this repository only.** Reversed by #309. An outside author has no checkout, so the templates
  moved into the `wordperch-plugin` command, and the script now runs it.
- **One SDK crate with a feature for library plugins.** Rejected. Cargo joins the features of every crate it builds
  together, so one library plugin in a workspace would change the world every other plugin exports.
- **Templates equal to the samples byte for byte.** Rejected. The samples keep details a new plugin shouldn't copy,
  such as Java-style hash codes in storage keys. The templates are tested by building
  them instead: the test scaffolds each kind under a short and a 40-character name and builds, packs and checks the
  result.
- **Building this repository's packages with `cargo build --target wasm32-unknown-unknown`.** Rejected. The development
  and gate toolchains have no Wasm target, and a Nix build is reproducible and offline. Outside authors do build that
  way, with rustup's toolchain.

## Verification

```bash
python3 -m unittest discover -s tests/integration -p test_plugin_kit.py   # tools/dev/rust-gate runs it too
tools/dev/cargo test --manifest-path plugins/Cargo.toml --package wordperch-plugin-cli
tools/dev/cargo nextest run --package wordperch-plugins --test kit_schema
tools/plugin-kit/check plugins/samples/hello-assistant plugins/samples/hello-assistant/hello-assistant.wasm
```

- `plugins/sdk/cli/tests` checks what `new` writes and refuses, and what `test` says about each kind of failure.
  `plugins/sdk/{rust,library,harness}/tests/contract.rs` break a plugin in every way the contract
  tests look for and check each explanation.
- `tests/integration/test_plugin_kit.py` runs `nix build .#plugin-kit-templates`, offline in the Nix sandbox. It makes every
  kind twice in the guests' workspace, under a short and a 40-character name. It also works as an outside author: it
  packages the SDK and the command with `cargo package`, moves the repository away, makes every kind from those crates,
  and runs `wordperch-plugin test` on each. Last, it breaks one plugin and checks the explanation.
- `kit_schema.rs` and `plugins/sdk/cli/tests/schema.rs` keep the schema equal to the host's rules and the SDK's fields.

Everything runs locally on synthetic data: no registry, account, network or model.

## Not in this deliverable

- Publishing the SDK and the command on crates.io. They are packaged and tested, but the owner chooses the version and
  publishes. Until then authors use `--sdk`.
- Loading plugins of the `provider` kind. AI programs come as `agent-harness` plugins.
- A template for voice agents.
- Templates for endpoints, hooks, metadata sources and schedules.
- The timed agent trial described under "How do we measure success?".
