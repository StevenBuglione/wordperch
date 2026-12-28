# The server manager

WordPerch installs, updates, goes back and uninstalls through one program, the manager ([#343](https://github.com/StevenBuglione/wordperch/issues/343), part 1 of [#342](https://github.com/StevenBuglione/wordperch/issues/342)). People and agents use it as the `wordperch` command. The app's [Updates page](#from-the-app) ([#346](https://github.com/StevenBuglione/wordperch/issues/346)) asks it for the same changes, and a desktop app ([#348](https://github.com/StevenBuglione/wordperch/issues/348)) will call the same library. This page records how it works and why. [Install and update WordPerch](../../../deploy/server-manager.md) is the guide for people.

## The bundle

A bundle is one uncompressed tar file, `wordperch-<version>-<build>-linux-<processor>.tar`, with four entries in this order:

| Entry | What it is |
| --- | --- |
| `wordperch` | The manager. `tar -xf <bundle> wordperch` is all a new computer needs before `./wordperch install --file <bundle>` |
| `manifest.json` | Format, version, build, commit, system, processor, oldest glibc, the database versions it opens, and the size and SHA-256 of everything else |
| `manifest.json.sigstore` | A cosign signature of the manifest's digest. Missing in a local build |
| `files.tar.zst` | The server, the content helper, pdfium, the agent helpers, the plugin shelf, the web reader, time zones and certificates |

Signing the manifest signs the whole bundle, because the manifest names every other byte. A link, a file the manifest doesn't list or a path outside the release folder is refused.

`tools/release/bundle` builds one from a commit. Times, owners and order in both archives are fixed, so the same commit gives the same bytes. The packing itself is a hidden subcommand of the manager, `bundle pack`, so the code that writes the format is the code that reads it.

### Running without Nix

The Nix package links into `/nix/store`, so it can't run on another distribution. These were the choices:

| Choice | Result |
| --- | --- |
| Everything static, with musl | The server would work. The content helper loads pdfium at run time, which a static program can't do. musl also ignores the host's name service, so a Kavita at `nas.local` wouldn't be found |
| Copy the Nix closure and start each program through its loader | Works, but the server's `/proc/self/exe` is then the loader, and the server finds its helper, agent programs and shelf beside itself. It would also use the bundle's name service instead of the host's |
| **Build against an old glibc with `cargo-zigbuild`; keep a private closure for pdfium only** | Chosen. The server, manager and helper are ordinary programs that need glibc 2.28 and nothing else. One x86-64 computer builds them for ARM too |

pdfium from nixpkgs is built against a newer glibc than any stable distribution has. The helper therefore starts through the loader and glibc that ship in `lib/pdfium`, beside pdfium and its libraries. It is a separate process with no network or name lookups, so the host's libraries don't matter to it. `bin/wordperch-content-helper` is a three-line `/bin/sh` script that does this. The household's Nix build is unchanged.

The agent programs are static Go for both processors. The server has Mozilla's root certificates built in. AI sandbox images copy a certificate file from the host, and its place differs between distributions, so the bundle carries one and the manager names it. The bundle also carries the time-zone database, as the Nix package does.

### Licence notices

`share/wordperch/licences` in a bundle holds the notices of everything the bundle ships ([#347](https://github.com/StevenBuglione/wordperch/issues/347)). The web reader keeps its own beside its files, in `web/assets/NOTICES`.

| File | Covers |
| --- | --- |
| `wordperch.txt` | WordPerch, and the projects parts of it were written from or follow |
| `rust-programs.txt`, `rust-plugins.txt` | Each Rust crate inside the programs and the plugins, with the address of its source |
| `rust-library.html`, `c-runtime.txt`, `go.txt` | What the compilers add to the programs |
| `wordperch-address.txt` | Go and each module inside the secure address's program |
| `pdfium.txt` | The PDF engine and every library beside it, by file name |
| `time-zones.txt`, `certificates.txt`, `web-fonts.txt` | The time zones, Mozilla's certificates and the web reader's two Google fonts |
| `SOURCES.txt` | Where the source and changes of the LGPL, GPL and MPL parts are |

[licences.py](../../../tools/licences/licences.py) collects them from the crates and packages the programs are built from. [parts.toml](../../../tools/licences/parts.toml) says which notices cover each path. The build stops when:

- a crate, a Flutter package or a library has no licence text;
- a library has another version than the one whose licence was read;
- a file of the bundle fits no rule, or its notice is missing or empty.

`tools/release/bundle` runs the last check on the finished folder, web reader included, just before it packs. A new file is noticed earlier: `tools/dev/flutter-reader` checks every file of the web reader it built, and `tools/licences/test_licences.py` every asset the app's pubspec names. That test also breaks each rule once.

After an update of nixpkgs, compare the named library's licence with its text in `tools/licences/texts` and write the new version in `parts.toml`. When the text still comes from another version of the library, `read` there says which. When code is ported from another project, add that project to `texts/followed.txt`. No check can notice that by itself.

`SOURCES.txt` promises `wordperch-<version>-sources.tar` wherever a bundle is offered. `tools/release/bundle-sources` makes it, the same bytes each time, and a release has to publish it beside its bundles. `--list` shows what it would download without doing so. It stops while something about the notices still has to be put right, and names it: a text read from another version, or a project without its copyright line. `--draft` makes the archive anyway, to try it. A bundle for your own server doesn't wait for this.

It holds the exact sources of these four, whose checksums are pinned in nixpkgs, and the changes nixpkgs makes to them:

| For | From | Size |
| --- | --- | --- |
| gcc 16.2.0 | [mirrorservice.org](https://mirrorservice.org/sites/sourceware.org/pub/gcc/releases/gcc-16.2.0/gcc-16.2.0.tar.xz) | 107.2 MB |
| glibc 2.44 | [ftpmirror.gnu.org](https://ftpmirror.gnu.org/glibc/glibc-2.44.tar.xz) | 20.6 MB |
| graphite2 1.3.15 | [github.com/silnrsi/graphite](https://github.com/silnrsi/graphite/releases/download/1.3.15/graphite2-1.3.15.tgz) | 13.7 MB |
| glib 2.88.3 | [download.gnome.org](https://download.gnome.org/sources/glib/2.88/glib-2.88.3.tar.xz) | 5.8 MB |

`ftpmirror.gnu.org` always sends you on to one of GNU's mirrors, so the file comes from another address each time. The pinned checksum decides whether it is the right one.

On December 26, 2026 their licence texts, and pcre2's, were taken from these exact releases. `gcc.txt` and `glib.txt` start with the general terms and then repeat, word for word, every notice in the files the libraries are built from that has terms of its own. `glibc.txt`, `graphite2.txt` and `pcre2.txt` are the licence files of the releases.

Sizes on December 24, 2026: the x86-64 bundle is 127 MB, and about 361 MB unpacked with the manager. The day before it was 86 MB. Three parts explain the difference: the letters of scripts Inter and Newsreader don't have ([#351](https://github.com/StevenBuglione/wordperch/issues/351)), the program that makes the secure address, and a larger server.

| Part | In the bundle | Unpacked |
|---|---|---|
| Server | 34 MB | 118 MB |
| Letters of other scripts, 20 MB of them Chinese, Japanese and Korean | 24 MB | 24 MB |
| pdfium and its libraries, half of it Unicode data | 22 MB | 62 MB |
| Web reader's drawing engines | 22 MB | 48 MB |
| Web reader's own code | 13 MB | 28 MB |
| Agent programs | 11 MB | 31 MB |
| Manager, outside the archive so that it can start | 10 MB | 10 MB |
| Secure address program | 7 MB | 21 MB |

The parts were measured earlier that day, when the bundle was 124 MB. They were packed one by one, so they add up to a little more than the whole.

The web reader holds each large file twice, plain and as `.gz`. The `.gz` copies take 18 MB of the bundle, the largest saving left that costs no feature. `tools/release/bundle` leaves out the engine's debug tables and the engine the reader never picks. The server is built with the quick household settings, without link-time optimization. A slower build for bundles, with fat link-time optimization and one codegen unit, would take about 7 MB off the bundle and 39 MB off the installed size: the server packs to 25.2 MB instead of 30.1 MB, the content helper to 1.9 MB instead of 2.3 MB, and the manager, which isn't packed, is 8.0 MB instead of 10.0 MB. The programs took 12 minutes to build that way from nothing. The private pdfium closure is the price of using the exact pdfium the PDF tests were recorded with. The programs need nothing newer than `GLIBC_2.28`.

### Signatures

The check is the one plugins and agent recipes use: a cosign bundle with a P-256 key, verified offline by `crates/artifacts`. WordPerch's own public keys are built in, and there are none until the owner makes the release key. `install --key FILE` also trusts a key of your own, for people who build or mirror WordPerch, and records it.

- A bundle with no signature is refused unless `--unsigned` is given each time. `wordperch status`, the server's log and `GET /api/v2/release` then say it is a local build.
- A bundle with a signature that doesn't check is always refused. `--unsigned` doesn't change that.

`tools/release/release sign` signs the bundles of a release, as [Making a release](#making-a-release) says. A mirror or a builder with a key of their own can use it too. The hidden command `wordperch-manager bundle sign --file <bundle> --signature <cosign bundle> --output <signed bundle>` puts a signature into one bundle.

## Releases

`wordperch install` and `wordperch update` take the newest release for this computer, and `--version` picks one ([#347](https://github.com/StevenBuglione/wordperch/issues/347)). **Nothing is published yet**, and no release key is built in, so today both say that this installation has no key to check the list with. `--file` works as before.

A release page is two files at one address, and bundles anywhere on the same server:

| File | What it holds |
| --- | --- |
| `releases.json` | Every release: its version, build, system, processor, the database versions it opens, what's new, and its file's place, size and SHA-256. Also the versions that are blocked, each with the reason, and a number that grows with every list |
| `releases.json.sigstore` | The signature of that file's digest, in the same form as a bundle's |

WordPerch's own address is the GitHub release named `downloads`, which always holds the newest list. GitHub's "latest" address can't be used, because it leaves out prereleases. `--releases https://books.example.com/wordperch` names another address, for a mirror or your own builds. A mirror of WordPerch's releases copies the files as they are. Someone who builds their own signs with their own key and installs with `--key`.

The download comes in front of the path a file takes, and changes nothing after it. The manager fetches the list, checks it, chooses a release, downloads the bundle to `downloads/`, compares its size and checksum with the list, and then installs or updates from that file exactly as with `--file`. The bundle's own signature is checked again there, so a list alone can't bring in a program. The file is deleted afterwards. An installation made from a release remembers the address, and new versions then come from it, in the app and [at night](#at-night), until `wordperch updates --by-hand` or `--from` says otherwise.

These are refused, and nothing changes:

- A list or bundle that was changed, isn't signed, or is signed with a key this installation doesn't trust.
- A list with a lower number than the last one seen from that address. Sending an old list again would hide what was blocked since.
- A version that the list blocks, also from a file with `--file` and from a folder. The last list that was fetched is kept, so this needs no network. A blocked version that is already running keeps running. An installation that only ever used files has no list and can't know.
- A version older than the one installed.

Someone who controls the address can keep sending the list from before, as long as nobody sees a newer one. The installation then learns of nothing new, but nothing wrong is installed.

**What an update check sends.** Two downloads, of the list and its signature, with these lines and no others:

```
GET <the address's path>/releases.json HTTP/1.1
accept-encoding: identity
accept: */*
host: <the address's host>
```

There is no version, ID, address of the server, name of a program, cookie or referring page, also after a redirect. The choice is made on this computer from a list that is the same for everyone. Whoever runs the address sees what every download shows: the network address it came from and the time. An update then downloads one bundle, whose name says the version and processor. `looking_for_updates_sends_a_plain_download_and_nothing_else` in [`crates/manager/tests/releases.rs`](../../../crates/manager/tests/releases.rs) compares every byte. The server's own look for a newer version at GitHub, which other installations use, is off here (`WORDPERCH_UPDATE_CHECK=off`).

### What a server contacts by itself

Nothing that the project runs, because the project runs no service. Setup, reading, an update from a file, going back, two nights and removal contact nobody at all. Setup looks for a Kavita under two names on the home network, `kavita` and `kavita.local`. Only asking for a release goes out, to GitHub. An installation made from a release asks there again [at night](#at-night), until someone turns that off.

`tests/integration/server_manager.py --contacts-only` records this. The virtual machine's own network card writes down every packet, so nothing inside the machine can hide from it, and the run fails if anything else shows up. A distribution sets its clock and looks for its own updates. Those requests are listed apart. With `--internet` the machine reaches the internet, which shows whether an answer from outside leads to more.

`crates/architecture/tests/outside.rs` keeps it so in every check before a push. Each outside address in the code has to be in its list, with who is asked and when. One run by the project is refused.

A server that wasn't installed by the manager, such as one in Docker, asks GitHub once a day whether there is a newer version. `WORDPERCH_UPDATE_CHECK=off` stops that. [PRIVACY.md](../../../PRIVACY.md) says what such a request shows. What a person adds, such as an AI account, Tailscale or notifications, contacts whoever runs it.

### The install command

```sh
curl -fsSL https://github.com/StevenBuglione/wordperch/releases/download/downloads/install.sh | sh
```

[`deploy/install.sh`](../../../deploy/install.sh) downloads the manager for this processor, compares its checksum with the one written in the script, and starts `wordperch setup`, which checks the signature of everything it installs. The checksum protects against a broken or swapped download, not against a changed script: like every such command, it trusts the address the script came from. Someone who wants more takes a bundle and its key and uses `--file` with `--key`. The script needs `curl` or `wget`, refuses to run as root and leaves nothing behind but the installation. Options for setup follow `sh -s --`, and `WORDPERCH_RELEASES` names another address.

### Making a release

`tools/release/release` makes everything in one folder and never publishes. Publishing needs the owner's approval each time ([#86](https://github.com/StevenBuglione/wordperch/issues/86)).

1. Merge the release pull request, so that `VERSION` and the changelog are right, and check out its tag. Write `deploy/whats-new/<version>.txt` before that.
2. On an x86-64 computer with Nix, run `tools/release/release build --output FOLDER`. It makes the bundles for x86-64 and ARM and the archive of sources, and stops if a licence text is missing.
3. The owner signs. This is the only step that needs the release key:

   ```sh
   tools/release/release sign FOLDER --key release.key --before releases.json
   ```

   `releases.json` is the list that is published now. For the first release, use `--first` instead. The script asks once for the key's passphrase, signs both bundles, checks each one with the public half of the key, adds them to the list, signs the list and writes the install script. It can run on another computer than the build, one that never sees the network.
4. Upload `FOLDER/v<version>` to that version's GitHub release first. Then upload `FOLDER/downloads` to the release named `downloads`, replacing the files there. In this order the list never names a file that isn't there.
5. After the first release, run [the install command](#the-install-command) once on a clean computer, so that it downloads from GitHub itself. Until now it was tried only with a page on the test machine.

**The key.** The owner makes it once, on their own computer, and keeps it and a copy away from the repository and from every build machine:

```sh
openssl ecparam -name prime256v1 -genkey -noout | openssl ec -aes256 -out release.key
openssl ec -in release.key -pubout -out release.pub
```

The text of `release.pub` goes into `WORDPERCH_KEYS` in [`crates/artifacts/src/signing.rs`](../../../crates/artifacts/src/signing.rs) before the first release is built. The list holds several keys, so a new one can be added a release before the old one is taken away. Whoever has the key can make a release that every server accepts.

**Blocking a version.** Add it to [`deploy/blocked-releases.json`](../../../deploy/blocked-releases.json), for example `[{"version": "0.2.0", "why": "It can lose the place in long books."}]`, with `"build"` to block one build only. Then sign a list without new bundles and upload it: `tools/release/release sign EMPTY_FOLDER --key release.key --before releases.json --manager wordperch`.

## Two programs, one command name

The manager is `wordperch-manager`, a different program from the server it replaces. In a managed installation, `~/.local/bin/wordperch` is the manager.

- `install`, `update`, `rollback`, `status`, `start`, `stop`, `uninstall` and `schema` are its own.
- `admin`, `backup`, `plugins`, `agents` and `relay` go to the installed server's own `wordperch`, unchanged, with the installation's folders set. `wordperch admin password` works without naming a folder. While an update runs, all but `relay` answer that WordPerch is busy, and an update doesn't start until they end.
- The server's program keeps its name inside the release, `bin/wordperch`. The household's `./start admin password`, the container image and `nix build .#wordperch-server` don't change.

The manager lives in its own folder and only moves forward. An update finishes with the manager that began it. The new release's manager then takes over if it can read the installation's records, which it is asked to do before the link moves. A rollback keeps the newer manager, so it can always read what it wrote.

## What an installation holds

Everything is in one folder, `~/.local/share/wordperch`, readable only by its owner:

| Path | What it is |
| --- | --- |
| `installation.json` | What the manager made, including the unit files and the command outside this folder, and which release came before |
| `operation.json` | The change now running or the last one, with every step |
| `lock` | Held by whichever change is running |
| `releases/<name>/`, `current` | Unpacked bundles, and a link to the one that runs |
| `manager/<name>/`, `manager/current` | The manager |
| `data/` | The database, key, plugins, music and originals |
| `backups/` | One backup from just before each of the last updates |
| `kept/` | What was written after a backup that the server went back to |
| `address/` | The choice of a secure address, its two private sockets and the sealed Tailscale sign-in. It isn't in backups or in the copy an update is tried on |
| `downloads/` | The last signed list of releases, and a bundle while it is being installed |
| `updates/` | The app's request to the manager, the manager's account of what is offered and running, and the choice about updates at night |
| `settings.env` | Optional `WORDPERCH_*` settings, one per line |

Six user units run it: `wordperch.service` is the server, `wordperch-update.service` carries out a change, and `wordperch-address.service` holds the secure address. `wordperch-address.path` starts that last one when the server leaves the file `address/wanted`, and stops with the server. `wordperch-request.path` and `wordperch-request.service` do the same for [requests from the app](#from-the-app). Their first line names the installation's folder, and the manager never writes over or removes a unit without it. An update writes the new version's units once it is running. A user service needs lingering to start with the computer. The manager turns it on. Debian 12 and Ubuntu 24.04 allow that without a password. Fedora 45's cloud image refuses, so the result says so and gives the command for an administrator.

## An update

The command checks the bundle, writes down what it will do and starts `wordperch-update.service`, then shows its progress. Closing the terminal doesn't stop the update, and a request from the server itself can use the same path because the service isn't part of the server's.

| Step | What happens | If it fails or the power goes |
| --- | --- | --- |
| `check` | Signature, processor, version, database range, checksums, free space | Nothing has changed |
| `unpack` | The release goes into its own folder, every file checked | Removed |
| `rehearse` | The running server's data is backed up to a scratch folder. The new server opens that copy, upgrades it, becomes ready and stops | Removed. The old server never stopped |
| `stop` | The old server stops | It starts again |
| `backup` | A verified backup of the database, key and plugins | The old server starts again |
| `switch` | `current` points to the new release | From here an interrupted update goes on |
| `start` | The new server starts and upgrades the live database | Goes back |
| `ready` | It answers as the new build, is ready and serves the reader's own files | Goes back |
| `keep` | The previous release and its backup are recorded, older ones removed | Finished next time |

If the server was stopped before an update, it is stopped again afterwards. The two newest backups stay.

The rule after an interruption is short: before `switch` the update is undone, after it the update goes on from where it was. Writes may have been made on the new version by then, so going on loses nothing. Each step is written to disk before it begins, and doing a step twice gives the same result as doing it once.

Three things pick up an interrupted change:

- systemd restarts `wordperch-update.service` if it is killed.
- After a power cut, `wordperch.service` starts through the manager. If a change is unfinished and nobody is working on it, the manager starts the update service instead of the server and ends. The update service undoes or finishes the change, then starts the server.
- Any `wordperch` command that changes something finishes an interrupted change first.

If the same change fails five times, for example because the disk is full, the update service stops trying, starts the server as it is and records what is wrong as `server_down`.

**The rehearsal** sets `WORDPERCH_REHEARSAL=1`, with an empty `PATH` and no session folder. The server then upgrades and serves as usual but starts none of its background work, so a copy never syncs a library, sends a notification or touches the AI sandboxes of the server beside it. A network namespace would be stronger, but Ubuntu doesn't let ordinary users make one. The rehearsal also compares the upgraded copy with the original through `backup export-since`. A version that would lose something readers wrote fails here, before it touches the real data.

**The backup** is the server's own snapshot plus the key and plugin packages. Originals never change once stored, so the backup links to them instead of copying.

## Going back

`wordperch rollback` returns to the release before the last update. A failed update does the same by itself.

If the older release can open the database, only the program changes and everything written stays. If the update changed the database, the older release refuses it, so the data returns to the backup:

1. The newer server's `backup go-back` copies the backup's database and brings over what must not go back in time: who is signed in, which devices are connected, where encrypted copies of backups go, and access withdrawn since. A reader removed since stays removed and a revoked device stays revoked.
2. It keeps a copy of that older database as `kept/<time>/older.sqlite3`, and writes everything readers did since the backup to `kept/<time>/writes.json`.
3. It adds those writes to the older database in one transaction. Only the newer version knows both databases, so it does this and not the older one.
4. The whole newer database moves to `kept/<time>/` too.
5. The older database takes its place in one rename.

**What comes back:** places, bookmarks, notes and highlights, the Notebook with its links and sources, chats and their messages, study notes and reviews, ratings, fonts, places in films and what was watched, helpers with what they collected and did, dates an admin added to the home page, and each reader's own settings. A page deleted since is deleted. For something changed on both sides, the newer revision wins and the other text is kept in a `.replaced-N.json` file beside the writes.

**Books added or first opened since the update** come along with their text, so a place, note or highlight in one still has its book. Up to build 290 the list of its passages stayed behind, and such a book didn't open after going back, nor after the next update. The passages are copied now. A server that is already in that state makes them again from the book's file the next time somebody opens it, with the same place.

**What doesn't come back:**

- anything the older version has no place for. Before build 285 that is a series or number somebody gave a book from a connected library, while other edited details come along. Before build 286 it is places in films, what was watched and which films stay off shared screens. A yearly date then stays as a single one, a date without words shows no books, and holidays that were turned off show again. Before build 287 it is helpers. Before build 288 it is the note that a disconnected AI account may still be open at its provider. Before build 290 it is a helper that keeps a reading diary, though the page it wrote stays in the Notebook. Before build 295 it is the language of a device's notifications: they come in English there, and in the app's language again after the next update, once the app has been closed and opened there, or comes to the front on a later day;
- accounts, invitations, API keys, libraries, plugins and server settings added or changed since, and what readers whose account is that new wrote;
- agreements with an AI service, spending limits and access to music or films given or changed since. They have to be given again. One withdrawn since stays withdrawn. Helpers an admin turned off since stay off, and helpers allowed again since have to be allowed again;
- new loans and automations. They have to be set up again.

**A helper the older version can't read** is taken out before that version starts, with everything it collected and did, and kept in `kept/<time>/aside.json`. An older version would otherwise try to run it, and up to build 290 one such helper kept the whole Helpers page from opening. `HELPER_WORDS` in `crates/store/src/writes/aside.rs` lists the words the helper format gained and the first database version whose server reads each. A test in `wordperch-creations` fails when the format gains a word that isn't in it. From build 291 on, a helper the server can't read shows as stopped and the others stay as they are.

Left-out reader writes stay in `writes.json`. The answer names them in plain words, and `kept/<time>/not-brought-back.txt` has the same list. The rest is in the kept newer database.

**What was left out returns with the next update.** The manager remembers which going back left something out. After the new version is ready it runs that version's `backup return-left-out` with the kept folder, says in one line what is back, and so does **Your server → Updates**. The rules are in `crates/store/src/writes/again.rs`:

- Only what the older version had no place for: a kind of thing it had no table for, a column it lacked, or a value it refused. Everything else had come along when the server went back, so if it is missing now, somebody removed it.
- A helper that was set aside returns whole, with what it collected and did, once the version running can read it.
- A detail returns only to something nobody changed since. What was changed or removed on the older version stays that way, and nothing newer is overwritten.
- Details somebody chose from a source the older version doesn't have return with that source turned off, until the server has looked at its plugins and its agreement. If the source isn't there after the update, the details wait for the next one.
- Something removed before going back stays removed. A link between two books that somebody removed returns as removed.
- The line counts only what a reader can see again. A remembered removal isn't counted, and if nothing else returned, the update says nothing.
- What somebody cleared on the older version returns if that version had no place for it, because it couldn't note the clearing. Up to build 298 this is so for the receipts of what a voice service read aloud: they can be there again after the update. They hold no text of a book, and clearing the AI history again removes them.
- Access, agreements with an AI service, spending limits, TVs that were signed out, new loans and new automations never return by themselves.
- Each kind returns once, and `returned.json` in the kept folder notes which. If the next version has no place for all of a kind either, that kind waits for a later one.
- If it can't be done, the update still counts, the answer says why, and the next update tries again.

This needs both the going back and the update to be done by a manager from build 290 or later. A manager is replaced after an update and stays when the server goes back. If the writes couldn't be added when the server went back, nothing returns by itself.

**A TV that may not use a reader's AI, or only their plans,** is signed out when the older version doesn't know that choice, because that version would let it. The answer says how many TVs there were. They have to be connected again from the phone. TVs with everything allowed stay connected. This also holds if adding the writes fails.

If adding the writes fails, the older database is exactly as it was in step 1. Going back still finishes, and the answer says what went wrong and where the writes are. The same happens when the newer release predates `backup go-back`: `backup export-since` then saves places, bookmarks, notes, highlights and study state, but not the Notebook or chats. In both cases the manager suggests `wordperch backup import-writes <file>` and doesn't run it. If the newer server can't run at all, the older one is asked. If neither can, the backup is put back as it was. The whole newer database is kept every time.

An update that fails and goes back by itself uses `backup export-since` and `backup return-to` as before. Nobody could write in between.

If the older version doesn't become ready, the rollback is undone: the newer database comes back from `kept/` and the newer version runs again. After a rollback that worked, the newer release is removed and there is nothing further to go back to.

The version gone back from is recorded, so an [update at night](#at-night) won't choose it again.

A version that becomes ready and fails later isn't gone back from by itself. `wordperch rollback` does that.

AI sign-ins live in the person's own Podman volumes. No step touches them, or the key in the state folder that their names come from.

## From the app

An admin updates and goes back in the app, under **Your server → Updates**. The server can't replace itself, so it asks the manager. The two share the folder `updates/`:

| File | Written by | What it holds |
| --- | --- | --- |
| `request.json` | The server | One request: look for a newer version, update to a named release, or go back to a named release |
| `state.json` | The manager | The release on offer with what's new in it, the release it can go back to, and the change that is running or ended last |
| `automatic.json` | The server | Whether updates at night are on. They are, unless someone turned them off |

`wordperch-request.path` starts `wordperch-request.service` when `request.json` appears. That runs the manager, which reads the request once, deletes it and answers in `state.json`. The state outlives the server's restart, so the app picks the progress up again when the new version answers.

**What a request can say.** A release's name, whether it was made at night, and an ID. Any other field is refused, so there is no way to pass a file, an address, a command or `--unsigned`. The manager also refuses a request that is a link, belongs to someone else or is larger than 1 KB. For an update it looks for that name in the signed list of releases or among the bundles in the folder the admin chose with `wordperch updates`. It counts only releases or plain `.tar` files signed with a key this installation trusts, made for this computer, newer than what runs and able to open its database. Then it takes the same steps as `wordperch update`, which check everything again. The server and the manager run as the same user, so this isn't a wall against someone who already controls that account. It limits what the server can be tricked into asking for.

**Who can ask.** Starting an update, going back and the switch need the permission to manage the server, through an admin's session that was confirmed recently, from the app or this server's own page. An API key isn't enough. The app sends the version number it showed, and the server refuses it with `version_changed` if that is no longer the one on offer.

**Without a folder or an address**, `state.json` says there is no source. The page then shows how to update by hand, and an admin can still go back.

### At night

Between one and six in the morning, the server's time, the server asks for the version on offer by itself. It waits until all of this is true:

- Nobody has read for 45 minutes and no AI answer is running or ended in that time.
- No voice call, music, spoken text or download is open, and none ended in the last 45 minutes. Nothing is being uploaded.
- No job is queued or running, which covers backups, library syncs and preparing books. No encrypted copy is on its way, no backup is being restored and no plugin is being updated.

It looks every ten minutes. An app that is open but idle doesn't hold it up.

If the new version doesn't work, the old one keeps running or comes back, as with any update. The manager notes that release as one that failed here. It refuses it for later requests made at night, and the admin gets an alert, `update_failed`, that opens Updates. A release someone went back from is treated the same way. An admin can still start either one, and a newer release clears neither note but is tried in its place. Too little disk space or a cut in the power says nothing about the version, so the server tries again, once a night.

### Apps from before and after

The phone and TV apps update on their own schedule, so either side can be the newer one. The server keeps the `v2` API's existing requests and answers across updates, and a newer app reads an answer without the newer fields. It then shows the version alone, without the button. An older app ignores alerts it has no words for. Where a request had to go, the server answers 410 with `app_update_required`, and the app says to update it. During the restart an open app keeps its page and tries again. Notes, highlights, Notebook pages and card answers made meanwhile are stored on the device and sent afterwards, and the open book sends its place again. Other changes, such as a setting, show an error and need another try. The web reader comes with the server: a page that is already open stays on its version until it's opened again.

`tests/integration/test_app_versions.py` compares this version's API contract with the one from before Updates and with each release since, both ways round, for every call the app makes. A field, word or type that either side can't read fails it, unless the test names the app test that shows the app copes. It compares the contracts and doesn't run an old app against a new server.

## Removing things

The manager deletes only what `installation.json` or a release's manifest says it made. A deletion reaches the disk before the record that leaves it out, because after a power cut Btrfs can bring back a deleted folder and still have the newer record. Before deleting anything it looks at everything, and refuses the whole request when it finds a link, a file of another owner, another file system, a path outside its folder or, in a release, a file the manifest doesn't name. Links are never followed. The only sockets it deletes are the two in `address/`.

`uninstall` removes the programs, units and command, and keeps `data`, `backups`, `kept`, `address` and `settings.env`. Installing again adopts them. `uninstall --delete-data` lists what would go with its size and needs the folder's name typed, or `--confirm` with the same name when there is no terminal. It first signs the server out of the owner's Tailscale account. Tailscale keeps a signed-out machine in its list as expired, so the answer links to that list. It also says when signing out didn't work.

## Answers for people and programs

Without `--json` a command prints a few plain lines. With it, standard output holds one JSON document and progress goes to standard error, one document per line. `wordperch schema` prints the JSON Schema, which is also in [`contracts/manager/v1.schema.json`](../../../contracts/manager/v1.schema.json).

A problem has a stable `code`, what happened, the likely cause, the command that fixes it if there is one, whether it is safe to try again and whether a person is needed. All of it comes from one `Code` type in `crates/manager-api`, and the code doesn't compile without an entry for each. [Problems WordPerch can name](server-errors.md) lists them, made from that type. The server's admin alerts have the same codes and causes. The app translates its own words for them.

| Exit status | Meaning |
| --- | --- |
| 0 | Done, or nothing to do |
| 1 | Something unexpected failed |
| 2 | The command line is wrong |
| 3 | The bundle was refused. Nothing changed |
| 4 | This computer or installation isn't ready for it. Nothing changed |
| 5 | Another change is running |
| 6 | The new version didn't work out. The one before is running |
| 7 | The server isn't running and needs attention |
| 8 | `doctor` finished its checks and found something broken |

A command never waits for typing without a terminal.

## Setup

`wordperch setup` ([#344](https://github.com/StevenBuglione/wordperch/issues/344)) goes from nothing to a server someone reads on. It keeps no progress of its own. Each run looks at what is there and does what is left, so stopping it at any point is safe.

| Part | Done when | How |
| --- | --- | --- |
| `server` | It is installed and ready | `install`, or `start` |
| `address` | People use an `https` address | `--address` writes `WORDPERCH_PUBLIC_ORIGIN` in `settings.env` and restarts the server. If it doesn't start, the file is put back. `--tailscale` makes one instead. Setup finishes without either, and says the phone app needs it |
| `books` | A library is connected, or someone chose to add books later | `--books`, `--books-later`, the question in a terminal, or the app |
| `owner` | The server has an owner with a reading account | Only a person, through the link |

The rules for books and the account are the ones the phone's setup uses, in `crates/accounts/src/household.rs`. The manager asks the installed server for them with `admin setup`, so the two never disagree.

**A secure address.** Without one, setup asks who will use the server: just the owner's devices (chosen unless they pick another), family too, or not now. The question says that with family anyone on the internet can reach the sign-in page, that the certificate means accepting the terms of Let's Encrypt, and that the address is listed publicly. `--tailscale my-devices`, `family` or `off` answers it beforehand, and an agent is never asked: it finds the choice in the skill. Setup then shows Tailscale's own links, follows the steps on its one progress bar and goes on to the account once the address is ready. When Tailscale or Let's Encrypt can't be reached, it says so and goes on with the address on this computer. An address the owner set up is kept, and nothing is asked. Running setup again gives a new sign-in, from 14 days before the old one ends. [How the address works](server-address.md).

**Finding books.** Setup counts books in the folders of the person's home and of their documents folder, whatever those are called. It doesn't follow links or open hidden folders, looks at no more than 60,000 entries and shows the five fullest. A folder with only PDFs isn't offered, because those are usually papers. It also looks for Kavita on this computer and at `kavita` and `kavita.local`, on port 5000. Connecting Kavita needs a key, so a person does that in the app. Setup never picks a folder by itself: everyone who reads on the server can see what is in it.

**Waiting.** Setup looks every two seconds, for up to an hour. In a terminal, a link that stopped working is replaced on the screen. With `--json`, the link is printed at once to standard error as `{"person": ...}`, and setup ends when the link stops working, with a new one in its answer. `--no-wait` gives the link in the answer and ends. Running `setup --json` after that waits for the same link. It doesn't make another, which would end the one the person is looking at.

A setup that isn't finished ends with status 8.

**The skill.** `wordperch skill` prints instructions for an agent. The prose is in `crates/manager-cli/src/skill.md`. The commands, options and exit statuses come from the program itself, and a test runs every command the text shows through the argument parser. `deploy/skill/SKILL.md` is the same text, checked by a test.

**A real agent.** `tools/dev/agent_setup_lab.py` gives Claude Code only that text, a throwaway virtual machine and a person played by a script, then breaks the server and asks a second session to fix it. The result is judged on the machine, not from what the agent says. It is a lab: it needs the owner's yes for each run and uses their plan allowance, at most 40 model requests. `--rehearse` runs a scripted stand-in through the same sandbox, tools and machine without any AI. On December 24, 2026, Claude Code (Sonnet 5.5) passed both parts on Debian 12, in 12 requests and with no command against the skill's rules. A script played the person, so it says nothing about how a person finds the setup.

## A server on another computer

`wordperch agent` lets an agent look after a server it doesn't run on. It needs no installation. `connect` asks and waits for an admin ([how the server decides](api-keys.md)), `call` sends one request to the server's API and `forget` deletes the access from this computer.

- **Where the access is.** One file for each server in `~/.config/wordperch/agents`, readable only by that person. No command prints the key. The file also holds a request that is still waiting, so `connect --no-wait` and a later `connect` show the same link.
- **Where it goes.** Only to an address that starts with `https://`, or to this computer. Redirects aren't followed, and `call` takes only paths under `/api/v2/`.
- **The code** is in `crates/manager/src/agent.rs`. `crates/server/tests/agent.rs` runs all of it against the real server.

## What is wrong, and what to do

`wordperch doctor` checks everything an installed server needs and lists it with causes before what follows from them. Each finding is good, fixed, a notice, broken or unknown, and one that isn't good carries a problem as above. If a person has to act in the app, `link` opens the right page. The list is meant to be enough on its own: follow each `fix` in order, look again, and hand over what still says `needsPerson`.

- **The manager looks at** an unfinished change, the program's files against its manifest, free space, the settings file, the service, its port, and the server's public address.
- **The server looks at** the rest with `admin check`: its settings, database, key, owner, libraries, plugins, backups, updates and whether AI programs can run. It opens the database read-only and never upgrades it, so this works while the server is stopped. It names a refused setting and never shows its value.
- **The public address** is asked only for its version. An unknown name, a refused connection, an expired certificate or another server is broken. No answer is a notice, because many routers don't let a computer reach its own public address. So is an issuer that isn't publicly trusted, because a home's own one can be right.
- **`--fix` repairs only what can't lose anything:** it finishes or undoes an interrupted change, writes the service again, makes the key private, makes a backup, and starts the server. It puts a lost key back from the newest backup whose key fits the database, and leaves none behind if no key fits. Then it looks again, and only what is really gone counts as fixed.
- **A taken port** names a free one: `wordperch start --port <port>` moves the server there.

`wordperch logs` shows the problems [the server recorded](diagnostics.md), and `wordperch logs <number>` says more about one. The records never held reading content, secrets, or who was reading, and `logs` leaves out the device's number too. The service's own log stays in `journalctl`.

`crates/server/tests/doctor.rs` plants the problems in an installation with the real server program, then follows only the printed answer.

## The link and its QR code

`wordperch connect` gives the link that opens this server, and draws it as a QR code for the phone app's sign-in page.

- **The link:** `https://<server>/reader/#/setup?code=<one-time code>` while nobody owns the server, or only the reader's address after that. It says nothing else, because the app asks the server for its state. The server makes the link (`admin link`), so the manager never builds one. Each run makes a fresh code and ends the one before.
- **Only what the app can use:** without an `https` address, or with one the app can't read, the command says so and draws nothing. `phone` says which it is in the `--json` answer. [`tests/fixtures/server-links.json`](../../../tests/fixtures/server-links.json) holds the links the app and the command both test against.
- **The picture:** a standard QR code with medium error correction and four light modules around it. Every block sets both its colours by number, so a dark or light theme never changes it. A block that has two colours is the lower half block and any other is a space, because the upper half block leaves thin lines in many fonts. Two code readers got the link from pictures of xterm and Konsole, dark and light, in five fonts and three sizes, also blurred, resized and tilted: from 366 and 345 of 374. With upper half blocks it was 237 and 324 of 363. A phone's camera hasn't been tried. It is drawn only in a terminal wide enough for it, never into a file or a pipe. The link is always printed under it.
- **For a chat:** `setup --json` and `agent connect --json` also name a small PNG file in `qrPicture`: the same code, black on white with its light edge, so the page around it doesn't matter. The code in lines of text (`qr`) is only for a terminal. A chat can set its lines apart or swap dark and light. On December 27, 2026 two code readers tried 36 pictures of it from a Chromium page, dark and light, at three line spacings, sharp and blurred. They got the link from 4 and 24. From the PNG file on the same two backgrounds, in three sizes, also blurred, tilted, smaller, at an angle and dim, both got it 36 of 36 times. No phone's camera has tried either.
- **Where that file is:** in `wordperch` under the session's own folder (`XDG_RUNTIME_DIR`), which is in memory. Only the person whose server it is can read it. A new link replaces it. The command that waits removes it once the person has finished. A systemd timer set before the file is written removes it when the link stops working, or after an hour for a Tailscale link, which has no end of its own. Without a session folder or a timer there is no file, only the link.
- **Kept out of logs:** a managed installation (`WORDPERCH_MANAGED=1`) prints no link when it starts. It logs only that nobody owns the server yet and names the command. Docker keeps its greeting, because its guide tells people to read it with `docker compose logs`. The `--json` answer has a note that the link holds a one-time code.

## Where the code is

- [`crates/manager-api`](../../../crates/manager-api): requests, answers, problems, steps and the `Manager` trait. No input or output, so the server's HTTP crate can use it.
- [`crates/manager`](../../../crates/manager): the work. It prints nothing, reads no terminal and never exits. `tests/manager.rs` in the architecture crate keeps it that way. Everything outside the installation's folder goes through its `Host` trait: systemd, the server's commands and the readiness check. Tests run every step against a stand-in host with real databases.
- [`crates/manager-cli`](../../../crates/manager-cli): the `wordperch-manager` program: arguments, words and exit statuses.

`tests/integration/server_manager.py` runs real bundles in virtual machines made from the distributions' own cloud images, with no internet and no administrator rights. It kills the update service and cuts the power at each step of an update, breaks the server in the ways `doctor` knows, and runs `setup` from nothing. On December 24, 2026 all of it passed on Debian 12, Ubuntu 24.04 and Fedora 45, all x86-64. `--address-only` runs just the part about the secure address: the real program under its real unit, on a computer that can't reach Tailscale.

With `--nights-only` it moves the clock of each machine instead. A server updates by itself at night, waits while someone reads a book, and keeps the old version when the new one fails, with an alert for the admin. A reader, an admin who is only signed in, and an admin whose confirmation has run out are refused. Run this part by itself: the complete run leaves it out.

With `--journey-only` it follows one server through its whole life, with one person's reading. The person sets up the server, opens a book and reads on after an update that changes the database. Going back returns the older database with what was read since. A version that starts but never becomes ready is undone after ten minutes with all the reading in place. Uninstalling keeps the books, and installing again finds the same page. It then deletes everything on request.

With `--programs-only` it reads a book on a server whose Podman is missing, silent or broken. Then it adds a working Podman and keeps a stand-in AI program signed in through an update, a power cut and going back. [What that showed](agent-runtime.md#without-a-working-podman-and-through-an-update).

With `--mixed-only` two versions of the app and of the server meet: an old app, already open and opened again, on the updated server, and a new app on the server that went back. An update runs while the computer has no network, and the disk fills at each step of an update. The apps are the web readers from the two bundles at a phone's size in Chromium. [What the rehearsal found](../WP-10-OPERATIONS.md#rehearsal-with-two-versions).

With `--trip-only` one server goes to the newer version, back and to it again. After each step it looks at everything two people have: places, notes, highlights, sign-ins, devices, messages and stored keys, and it reads what a made-up push service was sent. It takes about five minutes, needs no browser, and takes any two bundles from build 292 on. It runs on Debian and Ubuntu, whose images have what it needs to open the keys.

With `--household-only` a server is updated from a checkout with `tools/release/household`, which updates the household and its iPhone together. A stand-in answers for the Mac, Apple's signing tools and the phone. [What that rehearsal found](../WP-10-OPERATIONS.md#rehearsal-of-the-household-updater).

With `--contacts-only` it records every name a server looks up and every host it contacts, from setup to removal. [What it showed](#what-a-server-contacts-by-itself).

`wordperch takeover` hands over [a household server from before the manager](server-takeover.md), and `tests/integration/server_takeover.py` runs that in virtual machines.

With `--releases-only` it makes a page of releases with `tools/release/release`, signs it with a key made for the run, and serves it inside the machine. The one-line command installs from it, the app updates from it, a blocked and an older version are refused, and every request the page heard is compared with a plain download.

### The bundle for ARM

`tests/integration/server_arm.py` starts the ARM bundle without an ARM computer. The machine is Debian 12 for x86-64, and QEMU translates each ARM program while it runs. The programs find Nix's ARM C library where a real system has its own.

On December 27, 2026 this passed with the unsigned ARM bundle of build 296 (`5d4d10c75`):

- All 80 programs and libraries in use were for ARM. Without the emulator the command didn't start.
- Setup from nothing, an account, a sign-in, a book with its place, and a page of a PDF.
- A backup, a restore into a new folder, and signing in again. The place in the book was the one in the backup.
- Stopping and starting the server, and a power cut. The server came back by itself.
- `doctor` found nothing broken, and uninstalling removed everything.

It doesn't show how the bundle does on a real ARM computer: its kernel, its own C library and its speed are missing here. The secure address wasn't tried, because its service forbids what the translation needs. Its program only printed its help. AI programs and updates weren't tried either.
