# Taking over a server from before the manager

[The server manager](server-manager.md) installs, updates and removes WordPerch. A household server from before it runs from its own folder, `~/wordperch-stable`, and is updated by [`tools/release/household`](../../../deploy/household/README.md). `wordperch takeover` moves such a server under the manager. This page is the plan: what the old folder holds, where each part goes, what stays and how it goes back.

Status: planned on December 25, 2026. [What is proven](#what-is-proven) says how far it is.

## The rules

- The old folder is only read. Nothing in it is moved, changed or deleted, so the old server can start again at any time with its data as it was at the switch.
- Only one of the two servers is ever running or set to start with the computer.
- The server keeps its port, its web address, its key and its data. Phones, TVs and browsers don't notice, and nobody pairs or signs in again.
- Until the new server is ready and holds everything the old one held, any failure, a killed process or a power cut ends with the old server running.
- No value of a setting is ever shown, only its name.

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

`wordperch takeover --go-back` returns to the old server, at any time while its folder is there:

1. The new server stops.
2. What readers did since the switch goes to `kept/<time>/writes.json`: places, bookmarks, notes and highlights. This is [the same export](server-manager.md#going-back) a rollback makes.
3. The old service starts and has to become ready. If it doesn't, the new server runs again.
4. The new server's data moves to `kept/<time>/`, so nothing is lost and another takeover starts clean.

The answer names the command that adds the saved writes to the old server. The rest of what happened since, such as chats, new sign-ins and access that was withdrawn, stays behind in `kept`. **Access withdrawn after the switch is back on the old server**, so withdraw it there again.

## NixOS

A bundle's programs are ordinary Linux programs that expect the loader at `/lib64/ld-linux-x86-64.so.2`. NixOS has one only with `programs.nix-ld.enable = true`. Without it the manager doesn't start at all, and NixOS prints its own explanation. The content helper and the sandbox's programs bring everything with them. What has to be shown on a real NixOS machine:

- the manager and server start from a terminal, from a user service, at boot before anyone signs in, and with the empty environment of a rehearsal;
- the services find `systemctl` and Podman;
- the server knows the computer's time zone, which updates at night depend on.

## Updates afterwards

`tools/release/household update` stays the owner's one command. It asks the manager whether it has taken the folder over:

- **Before the switch** nothing about it changes.
- **After it**, the command builds a bundle from `origin/main` with the next private build number instead of a release for the old folder. `wordperch update --file <bundle> --unsigned` installs it, with the manager's rehearsal, backup and way back. The iPhone and TV parts are the ones from before and follow the manager's build.
- `rollback` and `status` go to the manager. `promote`, `restore`, `patch-web` and the daily snapshot belong to the old server and are refused, with the command that replaces them.

`tools/release/household takeover` builds that first bundle and runs the takeover, so the numbers keep rising.

## What makes the switch risky

- **Two folders with the same people in them.** After the switch, starting `wordperch-stable.service` by hand would open yesterday's data. The port is taken, so it can't while the new server runs.
- **Going back leaves things behind**, as above. The longer the new server has run, the more.
- **nix-ld is now part of the server.** A change to the NixOS configuration that removes it stops WordPerch at its next start.
- **The AI programs are listed as they were.** A release that needs another program keeps that provider off until `ai.json` names it, as before.

## What is proven

Nothing yet.
