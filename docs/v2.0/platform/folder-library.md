# Built-in library

Books that people add from the app need no folder: see [books people add themselves](added-books.md).

A WordPerch account can read a folder library on a fresh installation without a remote library service. The owner manages libraries in Your server → Libraries. Readers use the same catalog, covers, editions, progress and Notebook as other books.

## Add books

The steps name the buttons on a tablet, computer or TV. On a phone, **Your server → Libraries** has **Your own files** for Add WordPerch, **Files waiting to be added** for Review inbox and **A folder on your server** for Add Read-only folder. **Look for new books** and **Correct a book’s details** are on the library’s own page.

1. Sign in as the installation owner. Choose **Add WordPerch**, give the library a display name and choose a single directory name such as Books. The server creates the directory and inbox under `$WORDPERCH_STATE_DIR/library-files`.
2. Choose **Review inbox**. Choose books on a phone, tablet or computer. In a web browser you can also drag them into the open inbox. On a new server, [phone setup](household-setup.md#on-a-phone) does these steps for you. An operator can also put complete files directly into `library-files/inbox`. Publish by renaming from a staging file after writing.
3. Review each name and size. Select a destination to file a book. WordPerch checks the selected file again, refuses to overwrite an existing book and indexes the destination. Pending files are invisible to readers.
4. Use **Scan now** after large changes. **Edit book details** changes the title, authors and series in WordPerch. Restore file metadata to discard an override. These operations leave the publication intact.

Uploads accept EPUB, FB2, PDF, CBZ, CBR and CB7 publications up to 128 MiB each. File validation runs before publication. WordPerch needs the content helper for printed books and comics. Files already in a library can be larger, subject to the server's content limits. Private editions and metadata are subject to each reader's grants. An owner can restrict folders in the reader's permissions.

## Use a folder where it is

`wordperch setup --books FOLDER` on the server computer connects a folder anywhere on it, without administrator rights or a mount. The command stores its full path and reads it with the same rules as a mounted one: links and hard-linked files are skipped, and another folder that takes its name is refused. WordPerch never writes there. It refuses a folder that holds its own files or lies inside them.

Only the command can do this, because whoever runs it can already read those files. The browser can name only a folder inside `library-files`.

## Mount a read-only library

Mount an existing folder or network share on the server as a child of `library-files`, for example `library-files/Archive`. For a container, mount at that location inside the server's state directory. Grant the service read and traverse access. Mount the share read-only at the operating system level. Select **Add Read-only folder**, choose the mount and name the library. Directory paths, links and hard-linked files cannot be imported through the browser. The reserved inbox is never a source.

A scan verifies the registered root device and inode before treating a missing book as removed. An unavailable root leaves the prior index in place. Restore the original mount and rescan. A different root needs explicit review. Ensure remote storage reports failures as errors. A mount returning a successful empty listing with the same identity cannot be distinguished from an intentionally emptied folder. Back up originals, the WordPerch state and its key. A database snapshot alone does not restore mounted files.

## Implementation and verification

- The Rust folders domain owns discovery, descriptor-relative opens, resumable jobs and metadata. It provides an implementation of the shared library contract. Owner routes coordinate registration with the library domain. No local file path is a reader-facing identifier.
- The worker checks enabled folders on startup and every minute. It imports up to 256 pending files per pass and runs sooner while there is a backlog. After each pass that changed something it enters the books into the catalog for every reader who may see the folder. Until that is done, readers get the list from before instead of waiting for it. The store is split into writes of about 25 ms with a pause between them, so that a reader's place or note is saved in between. A scan reads at most 256 files in one round. **Scan now** stores nothing beside the next round: after every eighth round the store takes its own turn, and after the last one it runs behind the answer. If nobody asks for the next round, the store starts two seconds later. A reader who asks for the list right after the last round waits until the new books are in. Opening a book the reader already has, saving a place in it and writing a note never wait for the store. If a write fails, because the disk is full or the database stays locked, readers see the books already stored, and the server tries again every minute until the rest is in. Each pass compares file stamps. Only new or changed publications are hashed and parsed. A unique digest can recover a moved entry. A missing entry retains its identity for reappearance. A current file must still match its indexed digest before delivery.
- A grant is rechecked before getting a reader's projection. The set of permitted folders is part of that projection. WordPerch keeps progress locally. Source merging, edition matching and ambiguous duplicates are tracked in [#303](https://github.com/StevenBuglione/wordperch/issues/303).
- Build with `tools/dev/cargo build -p wordperch-server -p wordperch-content-helper` and `tools/dev/flutter-reader`. Run `tools/dev/cargo nextest run -p wordperch-folders --success-output immediate` for the interrupted import and 1,000-book fixture. Run `WORDPERCH_RUST_SERVER="$PWD/target/debug/wordperch" CHROME_BIN="$(command -v chromium)" python3 tests/integration/flutter_folder_library.py` with Playwright for the isolated installation. Use disposable sample books only.
