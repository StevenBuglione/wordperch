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

If the server stops at any point before step 4 ends, there is a database without a record, or an unfinished upload. Neither is listed as a copy. The next run gives up unfinished uploads and starts again with a new copy id. It keeps the books that arrived. A file is never continued with the same key after a restart, because the same nonce could then protect different bytes. Inside one run, a part that failed is sent again byte for byte.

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

Storage is a plugin contract, `backup-storage`, new in plugin API 2.4. S3 is its first plugin and is built into the server from [`plugins/s3-storage`](../../../plugins/s3-storage). WordPerch keeps everything that matters for safety: the schedule, the encryption, the checks, which copies to keep, and the restore.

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
| The service refuses the key | The storage refused the key | Stops until the key is entered again |
| The bucket is full | The storage is full | Deletes nothing to make room, tries again the next hour |
| The service is slow, busy or away | Nothing at first, then that the last copy is late | Tries each part again, then the whole copy every hour |
| The server restarts | Nothing | Starts the copy again and keeps the books that arrived |
| A file comes back changed | The storage gave back something else than was sent | Doesn't write the record, deletes nothing and starts again |

Copying never delays the local backup, and the local backup stays whatever happens to its copy.
