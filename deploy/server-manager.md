# Install and update WordPerch

One file installs WordPerch on a Linux computer, for one person, without administrator rights. The same command updates it, goes back and removes it. You don't need Docker or Nix.

It works on Debian, Ubuntu, Fedora and other distributions from about 2019 on that use systemd. No release has been published yet, so for now you [build the file yourself](#build-the-file). Once there is one, `wordperch install` and `wordperch update` find it without a file, and one command does it all on a new computer:

```sh
curl -fsSL https://github.com/StevenBuglione/wordperch/releases/download/downloads/install.sh | sh
```

## Install

Put the WordPerch file, called a bundle, on the computer. Take the `wordperch` command out of it and run it:

```sh
tar -xf wordperch-0.1.0-9001-linux-x86_64.tar wordperch
./wordperch setup --file wordperch-0.1.0-9001-linux-x86_64.tar
```

It installs WordPerch, starts it, asks which folder holds your books and shows a link. Open the link in a browser and create your account. The command notices when you are done. If you stop it, run `wordperch setup` again and it continues.

If you built the bundle yourself, add `--unsigned`. WordPerch then says that it runs a local build. Never add it to a file from somewhere else.

WordPerch starts now and each time the computer starts. On some systems, such as Fedora, an administrator has to allow that once. The answer then shows the command.

The link works once, for 15 minutes, and whoever opens it first owns the server, so share it with nobody else. `wordperch setup` shows a new one when it stops working.

Your books stay where they are. WordPerch only reads the folder you choose and looks there for new books every minute. To add a folder later, run `wordperch setup --books ~/Books`.

You can delete the small `wordperch` file next to the bundle. The installed command is in `~/.local/bin`. If your terminal doesn't find `wordperch`, sign out and in again.

To choose another port, add `--port 8800`.

To install without the questions, use `./wordperch install --file` with the same bundle.

### Answer everything ahead of time

`wordperch setup --config setup.json` reads the answers from a file. Every line is optional, and paths can start at the file's own folder or with `~`:

```json
{
  "file": "wordperch-0.1.0-9001-linux-x86_64.tar",
  "port": 8785,
  "address": "https://books.example.com",
  "books": "~/Books"
}
```

`"booksLater": true` sets it up without books. The file never holds a password, because you create your account in the app.

## See how it is doing

```sh
wordperch status
```

It shows the version, the address, whether the server works, and what to do if something is wrong. `wordperch start` and `wordperch stop` do what they say.

## Turn on AI

Reading needs nothing more. AI programs such as Claude and ChatGPT run in Podman, which some systems, such as Fedora, already have. On others an administrator installs it once:

```sh
wordperch doctor
```

If Podman is missing, this shows the command for your system, for example `sudo apt update && sudo apt install podman && wordperch stop && wordperch start`. **Settings → AI and X-Ray** shows the same. Debian 12 and Ubuntu 22.04 bring a Podman that is too old, so AI needs Debian 13, Ubuntu 24.04 or newer there.

Then install a program and sign in under **Settings → AI and X-Ray**. That part needs no terminal.

## Connect a phone

```sh
wordperch connect
```

Once the server has a secure address, one that starts with `https`, this also shows a QR code for the phone app. The app can't use an address without `https`, so until then the command says so and shows only the link. If a reverse proxy with a certificate already leads to this server, run `wordperch setup --address https://books.example.com`. After someone owns the server, the link is just its address, and the phone asks you to sign in.

## Update

```sh
wordperch update --file wordperch-0.1.0-9002-linux-x86_64.tar
```

WordPerch checks the file and tries the new version on a copy of your data while the server keeps running. Then it stops the server, makes a backup and switches. If the new version doesn't work, the one before comes back by itself, with everything as it was.

You can close the terminal during an update. If the computer loses power, WordPerch finishes or undoes the update when it starts again.

You need free space for the new version and a few copies of the database. WordPerch checks before it begins.

Without `--file`, it takes the newest release, once there is one. `--version 0.2.0` picks a release. Looking for a new release sends nothing about your server, its people or its books. WordPerch refuses a release that was changed, isn't signed or was withdrawn.

### Update from your phone

Keep the files you get in one folder and tell WordPerch about it once:

```
wordperch updates --from ~/wordperch-updates
```

An admin then finds new versions in the app under **Your server → Updates**, with what's new in them, and can go back there too. WordPerch counts only files signed with a key you trust.

WordPerch also updates by itself at night, when nobody is reading or listening and nothing is running. If a version doesn't work, the one before stays, and the app tells the admin. You can turn this off on the same page. `wordperch updates --by-hand` stops both.

## Go back

```sh
wordperch rollback
```

This returns to the version before the last update. You can go back one version.

Some updates change how the database is stored, and the older version can't read that. WordPerch then puts back the backup from just before the update. What readers wrote since comes along: places, bookmarks, highlights, notes, the Notebook, chats, ratings, study cards and their own settings. You stay signed in, and someone you removed stays removed.

These don't come along:

- accounts, libraries, plugins and server settings you added or changed since
- new loans and automations, and agreements with an AI service given since
- anything the older version has no place for

A TV that you didn't let use your AI is signed out if the older version can't keep it from doing so. Connect it again if you want to.

The command names what readers wrote that it left out. All of it stays in a file, and everything else in a full copy of the newer data beside it. If adding it doesn't work, WordPerch still goes back, and the command says so and how to try again.

## Bring a server you installed another way

A server that runs from its own folder under `tools/release/household` can move here with its readers, books and paired devices. See [Move the server to WordPerch's own manager](household/README.md#move-the-server-to-wordperchs-own-manager).

## Uninstall

```sh
wordperch uninstall
```

This removes the program and keeps your books, notes, key and backups. Install again and everything is back.

To delete those too:

```sh
wordperch uninstall --delete-data
```

It lists what would go and asks you to type the folder's name. This can't be undone. WordPerch deletes only what it made. If it finds anything else in its folder, it stops and shows you.

WordPerch's own AI sign-ins are kept by Podman, not in this folder. Sign out in **Settings → AI and X-Ray** before you delete everything.

## Look before you act

Add `--dry-run` to any command that changes something. It says what would happen and changes nothing.

## Where things are

Everything is in `~/.local/share/wordperch`:

| Folder or file | What it holds |
| --- | --- |
| `data` | Your database, books, plugins and `key.tink` |
| `backups` | The backups made before the last two updates |
| `kept` | What was written before you went back a version |
| `settings.env` | Your own settings, if you make this file |

Copy `data/key.tink` somewhere safe, apart from your other backups. Without it, saved sign-ins can't be read.

For a [server setting](README.md), add a line such as `WORDPERCH_PUBLIC_ORIGIN=https://books.example.org` to `settings.env`, then run `wordperch stop` and `wordperch start`. WordPerch sets the port and folders itself. To move it to another port, run `wordperch start --port 8790`.

## If something goes wrong

```sh
wordperch doctor
```

It checks the server, its data, its address and its backups. For each problem it says why, and what to run or which page to open. `wordperch doctor --fix` repairs what is safe to repair and starts the server. If the server is slow to start, it waits up to ten minutes. It never deletes anything you wrote.

`wordperch logs` lists problems the server recorded, without anything you read or wrote. For the full log, run `journalctl --user -u wordperch.service`.

| It says | What to do |
| --- | --- |
| Nobody has signed this bundle | Add `--unsigned` only if you built it yourself |
| The bundle is damaged | Download or copy the file again |
| WordPerch is busy | Another change is running. `wordperch status` shows which |
| It starts when you sign in, not with the computer | Run the `loginctl` command it shows. It needs an administrator |

### Nobody can open Your server

Run `wordperch admin recover` on the server's computer. It prints a code that works once, for 15 minutes. Enter it in the app under **Settings › I run this server**, or under **Can’t sign in?** on the sign-in page. A server that nobody owns yet needs `wordperch connect`. [Other installs](README.md#when-nobody-can-open-your-server) use another command, and the app shows the one for your server.

## Scripts and agents

`wordperch skill` prints instructions for an AI agent that sets up or looks after the server. The same text is in [the skill file](skill/SKILL.md). An agent never needs your password: it shows you the link and waits.

An agent on another computer can look after your server too:

```sh
wordperch agent connect https://books.example.com
```

Scan the QR code with your phone, or type the code in the app, in Your server, Advanced, API keys. The app shows what the agent can do and until when. It can manage the server, but it never opens anyone's books, notes or chats. To end the access sooner, revoke it under API keys.

Every command takes `--json` and prints one document. Progress goes to standard error. `wordperch schema` prints the [JSON Schema](../contracts/manager/v1.schema.json). Errors have a fixed `code`, `safeToRetry` and `needsPerson`, and [this page](../docs/v2.0/platform/server-errors.md) lists every code. Start with `wordperch doctor --json`. [The design](../docs/v2.0/platform/server-manager.md#answers-for-people-and-programs) lists the exit statuses.

## Build the file

You need a checkout, Nix and [Flutter](../docs/contributing/README.md):

```sh
tools/release/bundle
```

The bundle is in `target/bundles`. Add `--processor aarch64` for a 64-bit ARM computer such as a Raspberry Pi. Builds for ARM haven't been tried on real hardware yet.
