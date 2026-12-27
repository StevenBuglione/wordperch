# Outside sources

An outside source is a plugin that looks up people or books somewhere else, such as Open Library or Wikipedia. Today sources fill an author's page: a biography, a portrait and the years ([#372](https://github.com/StevenBuglione/wordperch/issues/372)). They also look up books that readers add themselves, to say which book a file is and to fill in what it leaves out ([Added books](added-books.md), [#374](https://github.com/StevenBuglione/wordperch/issues/374)). Books from a connected library aren't looked up.

Each server asks the sources itself. Nothing passes through the project or a service it runs.

| Piece | Where |
| --- | --- |
| Writing a source | [The plugin kit](plugin-kit.md#sources-of-facts-about-people-and-books) |
| What the server keeps, and whom it asks next | [`crates/sources`](../../../crates/sources), [`crates/sources-api`](../../../crates/sources-api) |
| Running the plugin | `crates/plugins/src/running/facts.rs` |
| Sending the requests | `crates/net/src/outside.rs` |
| Filling authors in the background | `crates/http/src/api/people/looking.rs` |
| Open Library, Wikipedia | [`wordperch-plugins/plugins/openlibrary`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/openlibrary), [`wordperch-plugins/plugins/wikipedia`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wikipedia) |

## Who does what

| The plugin | The server |
| --- | --- |
| Says which identifiers it reads, whether it can search, and what it supplies | Asks only for that, and drops anything else in the answer |
| Builds the address and reads the reply | Sends the request, only over https and only to the hosts the admin agreed to |
| Can say that nothing was found, or that the source is busy | Keeps to the source's rate and daily limit, and waits longer after each failure |
| Never sees the source's key | Adds the key, and only for the host it belongs to |

Every step of a redirect is checked like a first request. An address inside a reply is never followed to another host. Private and local addresses are refused, also when a public name points to one.

## Who turns it on

A source asks nothing until an admin has turned it on in the app. This also holds when its plugin came with the server or was installed by a command with its permissions already approved.

| What an admin does in the app | Lookups |
| --- | --- |
| Gets or approves the plugin on the Plugins page, or turns the plugin on there | On |
| Turns the source on: `PUT /api/v2/admin/sources/plugins/{id}` with `{"on": true}` | On |
| Turns the source off with the same route, or turns its plugin off | Off, and what it said is hidden |
| Removes the plugin | Off, what it said is deleted, and a new install starts over |

The server keeps what the admin agreed to: the hosts and the fields. An update that lists more of either stops the lookups until an admin approves the plugin again or turns the source on. Turning the plugin off and on is not enough. This holds however the update was installed.

## What is sent

Author names, titles and identifiers. Nothing about a reader is sent. Books someone added for themselves only are asked about like all others, without saying whose they are. An admin reads that on About your authors and on the source's page under Plugins. A source can still tell two things from the requests themselves: when an author is asked about, which is soon after a reader opens the page, and in which languages. A book that any reader keeps private from AI is left out, and an author known only from such books is never looked up. `WORDPERCH_OUTSIDE_SOURCES=off` stops every lookup, whatever plugins are on. Every test server and the sample server use it.

## Which person is meant

The server asks a source by identifier when it has one, and searches otherwise. A search only gives candidates. The server chooses, and then reads the chosen record by its identifier.

1. A candidate counts only if it has the author's name, or lists it as another name, and shares a book with the reader's library.
2. An ISBN that both have is the strongest sign. Without one, a shared title counts, unless it is too common to prove anything, such as "Selected Poems".
3. If two candidates still fit, nothing is shown.
4. A record that contradicts what an earlier source said is refused: another identifier of the same kind, or years more than five apart.

A pen name is followed only from an ISBN with one writer, and only if the record lists the name.

One source's identifiers help the next. Open Library finds the author from an ISBN, and its identifiers lead to Wikidata and Wikipedia.

The result doesn't depend on which source answers first. Sources are read in their order, and a slow or failing one counts as having no answer until it is asked again.

## Which value is shown

For each field: an admin's own choice first, then the reader's library, then the sources in their order. Removing a biography or portrait is a choice too, and nothing refills it.

An admin sees the sources with `GET /api/v2/admin/sources` and changes the order with `PUT /api/v2/admin/sources/people` or `…/books`. Until then the order is Wikipedia, Open Library, then the others by id.

On a phone, an admin finds one switch for all of them under Your server, Libraries, About your authors. It is off until an admin turns it on. The page says what is asked and lists the hosts of each source (`hosts` in the answer above, which are the `network:` permissions of its plugin). Sources that aren't installed yet are listed from the marketplace with their hosts, and are installed only when the switch is turned on. The page never shows who opened an author.

When a source is turned off, the next one takes over. Turning it on again brings its values back without asking.

A source may also supply labelled facts of its own, such as awards. They are shown as that source's.

### The reader's language

The app sends the language it is shown in when it opens an author: `GET /api/v2/authors/{id}?language=es`. Among the sources, a biography in that language is shown first, then one in English or without a language, then any other. The source's order decides between two that are equal. An admin's own words and the library's still come first, whatever their language.

Wikipedia is asked in the languages readers use here, each once for an author, English last. If it has no article in one of them, the server reads the English one instead. Until a reader opens an author, that is English alone. When somebody starts using the app in another language, every author gets due again for that language only, behind the ones being opened.

The server keeps which of the app's languages were used to open an author, and when last, but not by whom. A language nobody used for 90 days is dropped and no longer asked for. Texts that are already there stay until they are read again. An unknown language counts as English.

To add a language to the app's list, add it to `LANGUAGES` in `crates/sources-api`, which a test compares with the app, and to the Wikipedia plugin: `LANGUAGES`, `languages` and the host in `permissions`. The new host needs each admin's agreement again.

## Licences

A biography or portrait keeps its licence, creator and link, and the app shows them. The server uses one only if its licence is public domain, CC0, CC BY or CC BY-SA. A missing or unknown licence, or one that forbids commercial use or changes, means that it isn't used.

## Filling a library

An author whose page a reader opens is next, right after the one being asked about, also when the server is waiting for more to do. The one opened last comes first. The server remembers the last 50, without who opened them, until it restarts. After them come the authors being read, then those with the most books. The result shows when the page is opened again.

The server asks one question at a time for each source and saves after each answer, so a restart goes on where it stopped.

| Answer | Asked again |
| --- | --- |
| Found | After 180 days |
| Nothing, or more than one person | After 90 days |
| Failed | After a day, then twice as long each time, up to 30 days |

Three failures in a row rest the source for an hour.

| Source | Pace | About 2,400 authors |
| --- | --- | --- |
| Open Library | 60 requests a minute | 80 minutes |
| Wikipedia | 10 requests a minute, about 4 for each author in one language | 16 hours |

The times are calculated, not measured. Wikimedia allows 200 requests a minute to a program whose User-Agent says how to reach its operator. WordPerch gives no contact today, so it keeps to the lower limit. The contact is one line, `CONTACT` in `crates/net/src/outside.rs`. When it is set, `perMinute` in the Wikipedia plugin can go up.

## Backups

A backup holds the records, the order and an admin's choices. Portraits from a source are files outside it. After a restore, the server fetches the missing ones again.

## Verification

- `crates/plugins/tests/facts.rs`: a real plugin package against a server on this computer. People and books, redirects, the key, limits, and turning it off.
- `crates/http/src/api/people/tests/agreed.rs`: a plugin that came installed and approved, or was updated by a command, asks nothing until an admin turns it on.
- `crates/net/src/outside/tests.rs`: which addresses a request may go to, the key, limits, and the time between two requests.
- `crates/sources/src/tests.rs`: matching, licences, rests after a failure, the limit for a day, order and repeats.
- `apps/flutter/test/front_author_desk_test.dart`: a picture opens its maker, its licence and the page it is from.
- `crates/http/src/api/people/tests/outside.rs`: an author's page filled from two sources, private books, an admin's choice, and a source that is down.
- `crates/http/src/api/adding/tests/looking.rs`: added books looked up, and no request for one that a reader keeps private from AI.
- [`wordperch-plugins/plugins/openlibrary`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/openlibrary) and [`wordperch-plugins/plugins/wikipedia`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/wikipedia): tests on hand-written replies in the shape of the public APIs.

No test uses the network. Neither plugin has been run against the real services yet.
