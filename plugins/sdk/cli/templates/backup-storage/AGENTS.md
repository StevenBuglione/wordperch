# __label__: a WordPerch backup-storage plugin

{{opening}}

## What runs today

A backup-storage plugin keeps copies of WordPerch's backups somewhere else. WordPerch encrypts every file before the
plugin sees it, decides when to send, checks what arrived, chooses what to delete and restores. The plugin only stores,
reads, lists and deletes the files it is asked about.

This kind passes its contract tests and installs today. The app's Backups page offers S3 storage only, so an owner can't
choose your plugin there yet. As generated it works with a file server with the small API described in `src/server.rs`.
Change that file to speak your service's API.

| File | What it is | Change it? |
|---|---|---|
| `src/server.rs` | The service's requests and answers. | Yes: your service's queries, lists and codes. |
| `src/stand_in.rs` | The pretend service the tests run on. | Yes: make it answer the way your service does. |
| `src/lib.rs` | The plugin and its tests. | Seldom. |
| `plugin.json` | What owners read: how requests are signed and what is sent where. | Yes: author, description and `data`. |
| `Cargo.toml` | The crate. | Only to add a dependency. |

## What the plugin never sees

- **The address, the bucket and the key.** `backupStorage.signs` in plugin.json says how WordPerch signs: `S3` for an
  access key, a secret key and a region, or `KEY` for a bearer token.
- **What is in a file.** `Content` and `Receiver` are handles. Pass them to `send_content` and `receive`.
- **Any other file.** While WordPerch asks about one file, a request about another is refused.
- **The text of a refusal.** You get its status and short code, because services repeat what was signed in the rest.

## Steps

1. **Learn your service's API** from its documentation: sending a file in parts, reading a range, listing by prefix.
2. **Write the requests** in `src/server.rs`. Turn every refusal into the `StorageFailure` that says what the owner can
   do about it.
3. **Make the stand-in answer like your service** in `src/stand_in.rs`. Never call a real service from a test.
4. **Fill in plugin.json.** `data` is what the owner sees.
5. Build, pack and check as below.

## The contract

`backup_storage_contract!` in `src/lib.rs` runs the SDK's contract tests on your stand-in. They check that:

- A file comes back byte for byte, whole and in ranges, and a second one of the same name replaces it.
- A list has every file under a name, across pages, with the right sizes, and no other.
- Parts can't be seen or read before `finish`, and a part sent twice counts once.
- Giving up removes the upload and keeps a finished file of the same name.
- Deleting takes exactly one file, and one that is gone already is fine.
- A refusal keeps its meaning: key refused, no space, not found, busy (with its wait) and unreachable.

A service can answer `finish` with status 200 and a failure in its body. Read the body before you call it finished.

## Build, pack and check

{{build}}

## Forbidden

Review catches most of these. Never write code that does them:

{{forbidden}}
- **Saying a file is stored when you aren't sure.** WordPerch deletes old copies once a new one is safe.
- **Deleting anything but the file you were asked to delete.**

## Limits

{{limits}}
- **Backup storage**: parts are 8 MiB and at most 10,000 to a file. A request body of your own is at most 1 MiB, and an
  answer you read at most 4 MiB.

## Sign and install

{{install}}

## Checklist

Each line names the test or check that fails when the rule is broken.

- [ ] The SDK's contract tests pass (`backup_storage_contract`).
{{checks}}

Beyond the tests, check these yourself:

- [ ] `data` in plugin.json is true for your service: what is sent, where, what is kept and who pays.
- [ ] The author is named.
