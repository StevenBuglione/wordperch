# Backup copies in S3 storage

**Decision record for [#326](https://github.com/StevenBuglione/wordperch/issues/326). December 23, 2026.** After each nightly backup, the server can send an encrypted copy to storage the owner rents or runs. This page says how those copies are written and what happens when something goes wrong. The rule behind every choice is that losing a backup is the worst outcome.

## What a copy is made of

A copy is made from a finished backup in the server's backup folder, never from the live database. Everything goes in one folder of the owner's bucket, named by a random *set id* that belongs to this server and its recovery key:

| File, under `wordperch-backups/<set>/` | What it holds |
|---|---|
| `books/<name>` | One private book's original file. It is sent once and shared by every copy that needs it. Its name comes from its digest and a secret key, so it says nothing about the book. |
| `copies/<copy>/database` | The backup's database. |
| `copies/<copy>/complete` | The **record**: the copy's number, the time it was made, the backup's manifest, the size of every file, the identity of this exact `database` file, and the server's encryption key. |

Every file is encrypted before it leaves the server. The storage service sees random names, sizes and times.

**Each file** starts with a 44-byte header: `WPBK`, format version 1, a random 32-byte salt and a random 7-byte nonce prefix. The rest is AES-256-GCM in 64 KiB pieces, joined by the STREAM construction (Hoang, Reyhanitabar, Rogaway and Vizár, 2015) from the RustCrypto `aead-stream` crate. HKDF-SHA256 makes a key for that one file from the set's key, the salt and the file's full name. That refuses:

| Change | Why it is refused |
|---|---|
| A changed byte | Every piece carries an authentication tag, and the header is authenticated with each piece. |
| A shortened file, or one with more added | The last piece is sealed as the last, so an earlier piece can't end the file and nothing can follow it. |
| Pieces in another order, or from another file | Each piece's number is in its nonce, and each file has its own key. |
| A file under another name, or moved to another copy or server | The full name is part of the key. |
| An older `database` put in place of a newer one | The record names the exact file by its salt. |
| Newer copies hidden, so that an older one looks newest | An older copy is genuine, so it still opens. Its time and number come from the encrypted record, never from the service, and are always shown. The server also remembers the last copy it sent, and tells the owner if that one is gone. |

## Complete or not

A copy exists only when its record opens and every file the record lists is in the storage at its exact size. Nothing else counts. The order of writes makes a cut-off upload harmless:

1. Send the books the storage doesn't have yet.
2. Send the database.
3. Read the database and the new books back, and open them to the end. List the storage and compare every size.
4. Send the record, then read it back and open it.
5. Only now remove copies that are no longer kept.

If the server stops at any point before step 4 ends, there is a database without a record, or an unfinished upload. Neither is listed as a copy. The next run starts again with a new copy id and keeps the books that arrived, once they have been read back. What a cut-off run left is removed after two days, by the storage's own clock. A file is never continued with the same key after a restart, because the same nonce could then protect different bytes. Inside one run, a part that failed is sent again byte for byte.

## The keys

- **The recovery key** is 128 random bits, written as eight groups of four characters with an 18-bit checksum. It uses the 24 characters `3 4 6 7 9 A C D E F G H J K M N P Q R T V W X Y`, which leaves out 0 and O, 1, I and L, 2 and Z, 5 and S, 8 and B, and U. A mistyped key is noticed before anything is asked of the storage. The server shows it once and doesn't keep it.
- **The set's key** is made from the recovery key and the set id with HKDF-SHA256. The server keeps it, encrypted with its own key, so that it can send copies every night. The recovery key can't be worked out from it.

The recovery key opens every copy in its set, and with it everything in the server: the database, the books and the server's encryption key. The storage's access key opens nothing. **Without the recovery key nobody can open the copies, including us.**

| What changes | What happens |
|---|---|
| The server's encryption key is replaced | Each record holds the key its database was sealed with. A restore adds that key to the new server's key file as one more key that can open things, so both servers' secrets can be read. |
| The server's encryption key is lost | The server can't read the set's key, so copying stops and says so. The copies already sent still open with the recovery key. |
| The owner makes a new recovery key | A new set begins, and the next copy sends everything again. The old copies still need the old recovery key. The server keeps the old set's key only to recognise and remove them by the usual rule, and only after the new set has a good copy. |
| The owner loses the recovery key | The copies can't be opened, but the server still works. The owner makes a new recovery key while it does. |
| The storage's address or access key changes | The set and the recovery key stay the same. A new bucket starts empty and gets everything. |

**After a restore, the new server doesn't copy.** A backup never holds where copies go, so a restored server and the one it came from can't both write to the same set. The owner sets it up again on the server that stays, and gets a new recovery key. Keep the old one for the older copies.

The storage's access key, the set's keys and what was sent are removed from every backup as it is made. They never leave with a copy, an export or a log.

## Whose file is it

WordPerch deletes a file only if all of these are true:

- It is in this server's own set folder, and its name has exactly the shape above.
- The start of the file opens with this set's key under that exact name. Another server's file, or a file somebody else put there, doesn't.
- No copy needs it. If any record in the set can't be read, no book is deleted, because that record might need it.
- A newer copy was sent and checked in this same run. The newest good copy is never deleted, and nothing is deleted after a run that failed.

The copies kept follow the rule for local nightly backups: the newest seven, and one for each of the four weeks before. To remove a copy, the record goes first, so a half-removed copy stops counting as one. Anything unfinished is left alone for two days.
As a last guard, the plugin host lets the storage plugin touch only the one file name WordPerch asked about, inside `wordperch-backups/`, in the owner's bucket.

## The storage contract

Storage is a plugin contract, `backup-storage`, new in plugin API 2.3. S3 is its first plugin, [`wordperch-plugins/plugins/s3-storage`](https://github.com/StevenBuglione/wordperch-plugins/tree/main/plugins/s3-storage). It comes with the server on the [shelf](plugin-marketplace.md#the-shelf) and is an ordinary plugin: installed, turned off, updated and removed under Plugins ([#349](https://github.com/StevenBuglione/wordperch/issues/349)). WordPerch keeps everything that matters for safety: the schedule, the encryption, the checks, which copies to keep, and the restore.

| A storage plugin does | WordPerch does |
|---|---|
| Stores a file whole, or in 8 MiB parts that only become a file at `finish` | Encrypts first, and hands over a handle the plugin can pass on but not read |
| Gives an upload up, and lists the ones never finished | Decides when, and never continues a file with the same key after a restart |
| Reads a range, lists by prefix, deletes one file | Allows a request only about the file it asked for, inside `wordperch-backups/`, with a method that fits the question |
| Tells failures apart: key refused, no space, not found, busy, unreachable | Waits, tries again and tells the owner |

**The host signs.** Each request goes to the address and bucket the owner entered. The host builds the URL, adds AWS Signature Version 4 and sends it, following no redirect. A plugin gives a method, a name and a query. It never gets the key, the address or the signature, can't add `X-Amz-` fields, and is told only the status and short code of a refusal, because services repeat what was signed in the rest. The signing is checked against [Amazon's published examples](https://docs.aws.amazon.com/AmazonS3/latest/API/sig-v4-header-based-auth.html), and by a stand-in server with its own implementation. A plugin with `"signs": "KEY"` gets the owner's key added as a bearer token instead.

To write one, run `wordperch-plugin new backup-storage my-storage` and follow the `AGENTS.md` it makes. [`hello-storage`](../../../plugins/samples/hello-storage) is a small example.

## When something fails

| Failure | What the owner sees | What the server does |
|---|---|---|
| The service refuses the key | At once: the storage refused the key | Tries again every hour. Some services answer a full bucket this way, so the words mention both |
| The bucket is full | At once: the storage is full | Deletes nothing to make room, tries again every hour |
| The service is slow, busy or away | The reason on the Backups page, and an alert once it has lasted a day | Tries each part again for about a minute and a half, then the whole copy every hour |
| The server restarts | Nothing | Starts the copy again within five minutes and keeps the books that arrived |
| A copy that was checked is gone from the storage | An alert, for a week | Sends a whole new copy |
| A file comes back changed | The storage gave back something else than was sent | Doesn't write the record, deletes nothing and starts again in an hour |
| A copy is damaged, incomplete or from a newer WordPerch when it is restored | Why, and that nothing was restored | Changes nothing on the server and removes what it fetched |

| The S3 storage plugin is turned off or removed | Under Copies elsewhere: it is turned off or isn't installed, new backups aren't being copied, and the copies already made stay | Skips copying without a problem or an alert, because the owner chose this. Keeps the storage's details, its key and the copies. Copies again once the plugin is back |
| The plugin is blocked, or can't start | The same place says so, and an alert once it has lasted a day | Tries again every hour |

Copying never delays the local backup, and the local backup stays whatever happens to its copy.

**A limit to know.** Every night the server compares the size of each book in the storage with what it sent, and reads back only what is new. If a service damaged a book it had already kept, without changing its size, that shows when a copy is restored. The restore then refuses the copy and changes nothing.

## Setting it up, copying and restoring

The routes are under `/api/v2/admin/backup-storage`. All need the owner's signed-in session: an API key isn't enough, because the replies and requests carry keys.

The storage plugin has to be running first. Without it, `PUT`, `find` and `restore` answer `storage_plugin_needed`, and `GET /admin/backups` names it in `storagePlugin`. Stopping and forgetting the storage work without it.

1. **`PUT`** takes the address, the bucket, the region and the key. The region may be left out, and is then read from the address or is `us-east-1`. The server writes, reads and deletes a small test file first, and saves nothing if that fails. The first time, the reply holds the recovery key. That is the only time it leaves the server.
2. **`POST /confirm`** takes the key's last four characters, so nobody turns this on without having written the key down. Copying starts then, from the newest local backup, or a new one if that is more than a day old.
3. After every nightly or manual backup, the newest one is copied. `POST /copy` makes a backup now and copies it. That backup counts as made by hand, so it stays on the server until someone deletes it. `GET /admin/backups` says when the last copy was sent and checked, how far the current one is, and what is wrong.
4. **`POST /recovery-key`** shows a new recovery key. The earlier one stays in use until the new one is confirmed.
5. **`DELETE`** stops copying and forgets the storage's key. The files stay.

To restore, on the same server or a new, empty one, **`POST /find`** takes the storage's details and the recovery key and lists the copies, newest first, with their own dates. **`POST /restore`** fetches one into the backup folder, checks all of it, adds the old server's encryption key to this server's key file, and then hands it to the ordinary [restore](../WP-10-OPERATIONS.md#restore-from-the-app). That one backs up what the server has first and puts it back if the copy can't start.

On a new server, people sign in again with the passwords they had. The owner is whoever set the new server up.

## On the phone

The owner finds this in **Settings → Backups → Copies elsewhere**. Only phones show it so far.

- **The plugin comes first.** If S3 storage isn't installed, **Copy backups to storage** and **Restore from storage** show what it can see and offer **Install and continue**. The form follows at once. If it is turned off, they offer to turn it on.
- **Copy backups to storage** asks for the address, bucket, region and key. The region may stay empty. The form stays open with what was typed if the storage refuses it.
- **The recovery key** comes next, in groups that read on from line to line. **I've saved it** asks for its last four characters. Closing the sheet early loses nothing but the key: the page then says **Finish setting up copies**, which takes the four characters or makes a new key.
- **What went wrong** is also a sentence in [**Your server › Problems**](diagnostics.md#the-problems-page). No record holds the storage's secret or the recovery key, in development mode either.
- **The state** is the last copy that was checked, how far one is being sent, what went wrong, or that a copy is missing. **Back up now** becomes **Back up and copy now**.
- **Storage** changes the details, makes a new recovery key, or stops copying.
- **Restore from storage** needs only the recovery key on a server that copies, and the storage's details too on another. It lists the copies with their dates, asks once more, and shows the fetch and the restart.

## Where the code is

| Part | Where |
|---|---|
| The storage contract, the choices and the copier's interface | `crates/backup-storage-api` |
| Sending, checking, removing, finding and fetching; the settings | `crates/backup-storage` |
| The encryption, the recovery key | `crates/crypto/src/copies.rs` |
| Signing, and the limits on a plugin's requests | `crates/net/src/service/signing.rs`, `crates/plugins/src/host/storages.rs` |
| Routes, and the loop that copies after a backup | `crates/http/src/api/copies.rs` |
| Tables | `V118__backup_storage.sql` |
| The phone's page | `apps/flutter/lib/reader/admin/backup_copies.dart`, `copy_storage.dart` and `recovery_key.dart` |

## What it was tried with

The gate runs everything against a stand-in S3 server (`crates/testkit/src/s3.rs`), which checks signatures with its own code and can refuse, stall, fill up and cut off. It also goes through two real, open-source servers from nixpkgs with `tests/integration/test_storage_servers.py`, one test for each thing done on each server:

| Server | Checked |
|---|---|
| [Garage](https://garagehq.deuxfleurs.fr) 1.3.1 | The storage contract, setup with wrong details, a full server copied and restored onto an empty one, a new recovery key, a bucket that fills up |
| [Versity Gateway](https://github.com/versity/versitygw) 1.9.0 | The same, without the full bucket |

**No hosted service has been tried yet**: not Amazon S3, Backblaze B2, Cloudflare R2, Wasabi or any other. They use the same requests, but WordPerch hasn't been run against them.

A test copies a backup of over 1 GiB and restores it. The server may use at most 160 MiB more than at rest while it does, whatever the size, and readers must be answered as usual meanwhile.

If the bucket keeps old versions of files, the service still holds what WordPerch deletes, and charges for it. Set a rule there that removes old versions after a while, or leave versioning off.
