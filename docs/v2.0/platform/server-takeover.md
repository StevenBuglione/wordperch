# Taking over a server from before the manager

[The server manager](server-manager.md) installs, updates and removes WordPerch. A household server from before it runs from its own folder, `~/wordperch-stable`, and is updated by [`tools/release/household`](../../../deploy/household/README.md). `wordperch takeover` moves such a server under the manager, and `wordperch takeover --go-back` returns to it. This page says what the old folder holds, where each part goes, what stays, how it goes back and [what is proven](#what-is-proven).

## The rules

- The old folder is only read. Nothing in it is moved, changed or deleted, so the old server can start again at any time with its data as it was at the switch.
- Only one of the two servers is ever running or set to start with the computer. A file beside the old unit (`wordperch-stable.service.d/`) keeps it from starting, by hand or at boot, until going back removes it. Apart from that, a server holds `server.lock` in its data folder, and a second one on the same data refuses to start.
- The server keeps its port, its web address, its key and its data. Phones, TVs and browsers don't notice, and nobody pairs or signs in again.
- Until the new server is ready and holds everything the old one held, any failure, a killed process or a power cut ends with the old server running.
- No value of a setting is ever shown, only its name.
- The version that is tried on the copy reaches nothing outside the computer: `WORDPERCH_REHEARSAL=1` starts no background work, it has a port of its own, no Podman and none of the AI programs, and nobody asks it for anything but its readiness.

## What the old folder holds and where it goes

| In the old folder | What it is | Where it goes |
| --- | --- | --- |
| `data/state/wordperch.sqlite3` | Readers, places, notes, sessions, paired devices, library connections, plugin settings and approvals | Copied to `data/state/` |
| `data/key.tink` | The key that seals what is private in the database | Copied to `data/key.tink` |
| `data/state/agent-volume.key`, `agent-installation.id`, `agent-*` | The names of the AI sign-ins and sandboxes in Podman | Copied. The sign-ins themselves are Podman volumes of the same person, so they stay where they are and are found again |
| `data/state/music-files` | The folder of music and shared files | Copied |
| `data/state/backups` | The server's own nightly backups | Copied |
| `data/state/telemetry.sqlite3` | What the server recorded about itself | Copied |
| `data/assets` | Originals, pages, portraits and covers | Copied |
| `data/plugins` | The plugins' packages | Copied |
| `server.env` | A shell file with the web address and the library's rules | Its `WORDPERCH_*` settings go to `settings.env`. The manager sets folders, ports and the build itself |
| `agents/<build>.env` | The AI providers on offer, for the build that runs | The same, added to `settings.env` |
| `agents/<program>/…` | The AI programs those settings name | The ones in use are copied to `data/programs/`, and the setting names the copy |
| Book folders and Kavita elsewhere | What a library connection points to | Stay where they are. The server only reads them |
| `backups/` | Daily and pre-update snapshots | Stay. They belong to the old server |
| `releases/`, `current`, `gcroots/`, `web-patches/`, `start` | The old programs | Stay, for going back |
| `iphone.json`, `tv-address`, `link-tv`, `android-sdk`, `python`, `playwright-browsers` | What the iPhone and TV updates need | Stay in use: [updates afterwards](#updates-afterwards) |
| `ai.json` | The owner's choice of AI providers | Stays. `household update` reads it |

Four things outside the folder belong to it:

| Outside | What happens |
| --- | --- |
| `wordperch-stable.service` | Stopped and no longer started with the computer. The file stays |
| `wordperch-backup.timer` | Stopped, because it would copy data that no longer changes. The server's own nightly backups take its place, so a `WORDPERCH_NIGHTLY_BACKUPS=off` isn't carried over |
| Tailscale Serve and `wordperch-private.socket` | Untouched. Both lead to port 18790, and the new server answers there |
| `wordperch-tv.service` | Untouched. It holds the TV's link to port 18790 |

## The takeover

`wordperch takeover --from <folder> --file <bundle> --dry-run` checks everything and lists what will happen. It writes nothing.

Without `--dry-run`, the manager's update service carries it out, so a closed terminal doesn't matter:

| Step | What happens | If it fails or the power goes |
| --- | --- | --- |
| `check` | The bundle and free space. The folder is the one the old service runs from, and that server is ready. No other household command is at work | Nothing has changed |
| `unpack` | The release, the manager, its services and `settings.env` | The old server never stopped |
| `copy` | Everything but the databases, while the old server runs. Each file is compared after it is written | The same. The copy is removed |
| `rehearse` | The new server upgrades and serves a copy of the database, which then has to hold everything readers wrote | The same |
| `stop` | The old server stops | It starts again |
| `backup` | The databases and whatever changed since `copy`. Then a verified snapshot of the copy, the point both servers have in common | The old server starts again |
| `switch` | The new server is set to start with the computer, the old one no longer | Undone |
| `start`, `ready` | The new server starts on the old one's port and answers as itself | Undone |
| `compare` | Readers, books, places, notes, plugins, sessions and paired devices of the snapshot are all there. If the web address answered before, it leads to the new server now | Undone |
| `keep` | The takeover is recorded | From here an interrupted takeover is finished, not undone |

The time without a server runs from `stop` to `ready`.

If the power goes between `switch` and `keep`, the new service starts through the manager, which sees that the change isn't finished and brings the old server back.

## Going back

`wordperch takeover --go-back` returns to the old server, at any time while its folder is there. With `--dry-run` it prepares everything, throws it away and lists what would happen and what would stay behind:

1. The new server stops.
2. What readers did since the switch goes to `kept/<time>/writes.json`: places, bookmarks, notes and highlights. It doesn't cover the Notebook or chats, and nothing is added to the old server by itself, unlike [`wordperch rollback`](server-manager.md#going-back). Those stay in the newer database, which is kept beside the file.
3. **What was withdrawn since stays withdrawn.** `backup hand-back` prepares a copy of the old database from the switch with today's access: removed devices, sessions, keys and readers are gone, roles are today's and changed passwords stay changed. Sign-ins made since come along. The new server has stopped by then, so a door that was closed in the last second counts too. If today's access can't be read, going back stops before anything has changed. The old database of the moment of the switch is moved to `kept/<time>/` in the old folder, and this is the only thing going back changes there.
4. The old service may start again, starts and has to become ready. If it doesn't, the new server runs again.
5. The new server's data moves to `kept/<time>/`, so nothing is lost and another takeover starts clean.

The answer names the command that adds the saved writes to the old server. The rest of what happened since, such as chats and new settings, stays behind in `kept`, and the preview counts it. What readers deleted since is there again, because the old database is from before.

## NixOS

A bundle's programs are ordinary Linux programs that expect the loader at `/lib64/ld-linux-x86-64.so.2`. NixOS has one only with `programs.nix-ld.enable = true`. Without it the manager doesn't start at all, and NixOS prints its own explanation. The content helper and the sandbox's programs bring everything with them. The preview starts each of the bundle's programs on this computer and refuses with a sentence when one doesn't.

**If nix-ld is turned off later**, the running server keeps running until its next start. Then `wordperch.service` fails (`203/EXEC`), and so does the `wordperch` command. The data is untouched. Turn nix-ld back on, rebuild and run `systemctl --user start wordperch.service`. The old server doesn't need nix-ld. Going back does, because the manager carries it out, so go back before turning nix-ld off for good.

**A Nix clean-up can't take anything from the installed version.** A bundle holds no path into `/nix/store`: its programs are in the manager's folder, and the loader belongs to the NixOS system that is running. AI programs that the old settings name are copied. A copied program that Nix built could still need its libraries from the store. The household's are the makers' own files, which don't. The old releases keep their garbage collector roots in `gcroots/`, so going back works after a clean-up too.

## Updates afterwards

`tools/release/household update` stays the owner's one command. It asks the manager whether it has taken the folder over:

- **Before the switch** nothing about it changes.
- **After it**, the command builds a bundle from `origin/main` with the next private build number instead of a release for the old folder. `wordperch update --file <bundle> --unsigned` installs it, with the manager's rehearsal, backup and way back. The iPhone and TV parts are the ones from before and follow the manager's build.
- `status`, `push-iphone` and `push-tv` follow the build the manager runs.
- `household release` prints the running build and its commit, as `{"build": 274, "commit": "…"}`. It says the same before and after the switch. **A script must ask this instead of reading `current/release.json` in the old folder**, which keeps naming the last build from before the switch, because going back needs that folder as it was.
- `promote`, `rollback`, `restore`, `patch-web`, `backup`, `daily` and the other steps of the old release belong to the old server. They are refused with what replaces them, and work again after going back.

`tools/release/household takeover` builds that first bundle and runs the takeover, so the numbers keep rising. `--dry-run` builds the bundle and shows the preview, `--bundle FILE` uses one that is there, and `--go-back` goes back. Bundles are kept in the old folder's `bundles/`, the last three of them and the one that runs. `household prepare` can [make the next one ahead of time](../../../deploy/household/README.md#prepare-an-update-ahead-of-time).

## The AI programs

The programs run in Podman, in a private service the server starts for itself (`crates/agents/src/service.rs`). It asks the person's own service manager for it, so Podman's storage, network and user IDs come from there and not from WordPerch's unit. That is why the images and the sign-ins are found again:

| What a program needs | Where it comes from | After the switch |
| --- | --- | --- |
| Images | Podman's storage of the same person | The same images. Nothing is built or downloaded |
| Sign-ins | Podman volumes, named with `agent-volume.key` and `agent-installation.id` | Both files are copied, so the names are the same. Someone who signs out after the switch stays signed out after going back |
| The socket | `wordperch-podman-<id>.socket`, where `<id>` stands for the state folder | A new name, because the folder is another one. The old service's socket goes when the old server stops |
| The program files `ai.json` names | `agents/…` in the old folder | Copied. The next `household update` names those in `agents/…` again, so the old folder is still needed |
| The certificates a program trusts | The system's, `/etc/ssl/certs/ca-certificates.crt` | The bundle's own. They are part of an image, so a program gets them when its image is next built |

The two units, `wordperch-stable.service` and `wordperch.service`, give the server the same type, file mask, limits, restart rules, `NoNewPrivileges`, user, groups and capabilities. They differ in this:

- The old unit starts in `~/wordperch-stable`, the new one in the home folder. A relative path that somebody wrote into `server.env` by hand would lead elsewhere. The settings the household tool writes are whole paths.
- The old unit runs a shell script that reads `server.env`. The new one runs the manager, which reads `settings.env`. `WORDPERCH_BIND_ADDRESS` isn't passed any more, because `127.0.0.1` is what the server uses anyway.
- The new one adds the manager's own folders (`WORDPERCH_UPDATES_DIR`, `WORDPERCH_ADDRESS_DIR`), `WORDPERCH_MANAGED`, `WORDPERCH_LOCAL_BUILD` for a bundle nobody signed, the four `WORDPERCH_*_TRUST_STORE` and the bundle's time zones in `TZDIR`.

So the new service has everything the old one had. Both take `PATH`, `XDG_RUNTIME_DIR` and the rest from the person's service manager, where `podman`, `systemctl` and `systemd-run` have to be found.

**Development tools on the same computer have a second folder to stay out of.** `~/.local/share/wordperch` holds the readers' data and the key after the switch. Add it to `hide` in `machines.toml`, beside `~/wordperch-stable`.

## What makes the switch risky

- **Going back leaves things behind**, as above. The longer the new server has run, the more.
- **nix-ld is now part of the server** on NixOS. See [above](#nixos).
- **The new nightly backup holds less than the old one.** See [below](#the-nightly-backup-and-the-key).
- **The old folder is still needed** for the iPhone and TV updates, `ai.json`, the bundles and going back. Don't delete it.
- **The AI programs are listed as they were.** A release that needs another program keeps that provider off until `ai.json` names it, as before.

## The nightly backup and the key

The old timer's snapshots held the database, everything in `assets/` and `plugins/`, and the key, on the same disk. The server's own nightly backup holds the database and the originals. It leaves out covers and plugins, which come back by themselves or from the shelf, and the key on purpose: whoever gets hold of a backup can't read the sign-ins saved in it.

So one file has to be kept somewhere else: `data/key.tink`. The takeover ends by naming it and saying how to copy it, and never shows what is in it. The old folder keeps its own `data/key.tink` with the same key, so nothing is at risk on the first day. After the old folder is gone, or the disk, that copy is what counts.

A backup restored without its key starts. Readers sign in with their passwords, and books from a folder are there with everybody's places. What was sealed doesn't open: Kavita sign-ins, so its library stays away, and the saved keys of other services. `wordperch doctor` and the server's own page of problems say which of the two it is: `key_lost` when the file is missing, `key_wrong` when it belongs to another server. With the right file back in place everything opens again.

[Encrypted copies](backup-storage.md) in the owner's own storage hold the key, and the recovery key opens them.

**Not in the app yet:** Backups says what is backed up every night and doesn't mention the key until it is missing. The smallest honest place is one more sentence in the text above the list of backups (`backups.dart`): these backups don't hold the server's key, so keep a copy of `key.tink` somewhere else.

## What is proven

Checked on 26 December 2026 with `tests/integration/server_takeover.py`, from `84b4f2f05` with this change. The machines were throwaway virtual ones with Debian 12 and with NixOS, x86-64. Each ran a Nix-built server in the old folder's layout with 4 invented readers, 24 public-domain books, 3 paired TVs, 2 keys and about 360 MB of data (427 MB in one run). Everything below passed on both, except where a row names only NixOS.

| What | Result |
| --- | --- |
| The preview | Changes no file. On NixOS without the loader nothing starts and nothing changes |
| The takeover | 20 to 26 seconds in all, of which **the server was away for 3 to 4 seconds**. The longest seen in any run was 5.2 seconds |
| What came along | 60 answers of the API are the same before and after, and again after a restart of the machine. The old service refuses to start beside the new one |
| Somebody reads on during the switch | No place the server had accepted is lost |
| Going back | 3 seconds, of which the server was away for 2 |
| Access taken away in the last moment before going back | A sign-in, a TV, a key and the right to download stay taken away, and so does a changed password |
| An update afterwards, and a rollback | The same answers |
| The trial on a copy | Starts only the server program, asks for no connection and uses no local socket, by a trace of its system calls |
| A new version that doesn't start, stops on real data or loses reading places | The old server runs again |
| The updater killed, and the power cut, at each of the 10 steps and each step of going back | Ends with one whole server, the old or the new one |
| The nightly backup | Made by itself, verified and restored on another machine. Readers sign in and find their books and places. Without the key, `wordperch doctor` says so |
| `household takeover`, `--go-back` and the refused old steps | As described above |
| An AI program in Podman, on NixOS: a stand-in with an invented sign-in | It answers a question and a spoken one before the switch, after it, after a power cut and after going back. Each time it has the same sign-in, image, volume, limits, capabilities, network rules and tools, and nothing was built or downloaded |
| `household update --wait` after the switch, on NixOS | Builds the bundle from `origin/main`, installs it, lists the AI programs `ai.json` names and leaves the data and pairings as they were |
| The same with a build that stops on real data | The last good build runs again by itself, with its AI settings. The iPhone isn't touched |
| Which build the iPhone and the TV get | The one the server runs, at its own commit, after an update, after `wordperch rollback` and with `push-iphone`, `push-tv` and `status --iphone` |

The last three rows were checked later the same day, from `8e4cbdc9f`. In them a script stood in for the Mac, one for the TV's tools and one for the build of the TV's app, and another computer did what `nix` was asked for. Everything else was the real tool in a real checkout.

Not checked: a real Tailscale address, iPhone or TV, the vendors' own AI programs with a real account, and ARM.
