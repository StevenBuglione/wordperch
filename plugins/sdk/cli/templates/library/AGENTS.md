# __label__: a WordPerch library plugin

{{opening}}

## What runs today

A library plugin lets WordPerch read books from a library server. WordPerch keeps its own readers, positions, highlights
and study data. The library supplies the catalog and each book's EPUB, for the account each reader links.

This kind **runs today**. WordPerch's own Kavita and Stump connections are library plugins. As generated it speaks the
[WordPerch Library Protocol](https://github.com/StevenBuglione/wordperch/blob/main/docs/v2.0/platform/library-protocol.md), so it connects any server that offers that protocol. For any
other server, change what it asks and how it reads the answers.

| File | What it is | Change it? |
|---|---|---|
| `src/lib.rs` | The library: one method for each question WordPerch asks. | Yes: your server's paths. |
| `src/wire.rs` | The JSON your server sends, and how it becomes WordPerch's types. | Yes: your server's fields. |
| `src/stand_in.rs` | A small pretend server for the tests. | Yes: make it answer as your server does. |
| `plugin.json` | What owners read and approve. | Yes: author, description, and `reads` if you query with POST. |
| `Cargo.toml` | The crate. | Only to add a dependency. |

## Steps

1. **Learn your server's API** from its documentation. Find how an account signs in with a key, and what lists series,
   books, covers and files.
2. **Make `src/stand_in.rs` answer like your server**, with invented books. Keep its two accounts: an owner who sees
   everything, and a reader who can't see one series.
3. **Change `src/wire.rs` and `src/lib.rs`** to ask your server. `service::at(path)` makes a request below the address the
   owner entered, with the reader's own key attached: `.get()`, `.query(body)`, `.image()` and `.download(book, limit)`.
   Add `.bearer()` when your server wants the key as `Authorization: Bearer`.
4. **List every path you POST a question to** under `"reads"` in plugin.json. The server refuses any other POST.
5. **Add optional parts only when they work**: changes, reading lists and saving progress each have a method on `Library`
   and an entry in `capabilities`. Saving anything also needs the `library:write` permission.
6. Build, pack and check as below.

## The contract

`library_contract!` in `src/lib.rs` runs the SDK's contract tests against the pretend server. They check that:

- Each key is its own account, and an unknown key is rejected everywhere.
- The catalog lists every series once, whatever the page size, with a revision that changes when the series does.
- What a reader can't see is not found: never listed, never opened.
- A book arrives whole, and a refusal says why.
- A server that is down, or sends something unreadable, is a failure. It is never an empty library.
- `capabilities` lists exactly the optional parts that work.

Ids must stay the same for an item's whole life. WordPerch files a reader's places and notes under them. Pass each id
through `service::encode`. An id with a slash, a backslash or a percent sign can't go in a path, only after the `?`.

## Build, pack and check

{{build}}

## Forbidden

Review catches most of these. Never write code that does them:

{{forbidden}}
- **Mixing up readers.** Never keep one account's answers and serve them to another.
- **Hiding a failure.** Never turn a failed request into an empty list. WordPerch would think the books are gone.

## Limits

The server holds a library plugin to these. A plugin that breaks one fails that call, not the server:

- **Time**: 10 s a call, 180 s to send a book.
- **Requests**: 32 a call, and 4 MiB of answers besides a book. Covers are at most 2 MiB.
- **Memory**: 16 MiB. Each call starts afresh, so nothing is kept between calls.
- **Package**: 64 MiB; the manifest section 64 KiB. A library plugin has no settings and no storage.

## Sign and install

{{install}}

After approval, the owner adds the library with its address, and each reader links their own key.

## Checklist

Each line names the test or check that fails when the rule is broken.

- [ ] The SDK's contract tests pass (`library_contract`).
- [ ] Every request carries the reader's own key and nothing else (`each_request_carries_the_readers_own_key`).
{{checks}}

Beyond the tests, check these yourself:

- [ ] `src/stand_in.rs` answers as your real server does. Compare it with the server's documentation.
- [ ] The description says which servers it connects.
- [ ] The author is named.
