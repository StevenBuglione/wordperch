# WordPerch's public plugin list

**Decision record · December 23, 2026 · [#313](https://github.com/StevenBuglione/wordperch/issues/313).** WordPerch's own list of reviewed plugins is hosted on GitHub's container registry. WordPerch's owner alone holds the key that signs it. This page has the rules, the first list, the owner's steps, and what to do when a key is lost or stolen.

**Nothing is published yet and no key exists.** Until a key is in the build, a server works exactly as before and asks GitHub for nothing.

## How it works

- **Where.** `ghcr.io/stevenbuglione/wordperch-plugins`, held in one place, [`official.rs`](../../../crates/plugins/src/registry/official.rs). It's an ordinary [plugin registry](plugin-registry.md). The list is the tag `latest`, the [block list](plugin-marketplace.md#block-list) is `blocked`, and each package is `<id>-<version>`. All of it is one GitHub package, so it is made public once.
- **Trust.** The public halves of WordPerch's keys are in `WORDPERCH_KEYS` ([`signing.rs`](../../../crates/artifacts/src/signing.rs)): none, one or two. With a key there, every server offers the list under Plugins with nothing to add or paste. Without one it doesn't.
- **What a server refuses.** A list or package that isn't signed, or is signed by another key. A list older than the last one it read, or a different list under the same number. A blocked version, package or key. A redirect to anywhere but GitHub's own two addresses. When GitHub doesn't answer, Plugins still shows what came with the server and says the list couldn't be read.
- **Newer than the server.** A plugin that comes with the server is offered from there. When the list has a newer version, that version is offered instead, with the same page. A plugin from the list serves every reader, as one from the [shelf](plugin-marketplace.md#the-shelf) does.
- **What GitHub learns.** The address of the server that asks, when an admin opens Plugins and every six hours for the block list. No account, name or list of installed plugins is sent. The server keeps what it read for ten minutes. `WORDPERCH_PLUGIN_LIST=off` stops a server asking.
- **The store apps** have no browsing and no installs, whatever the server offers ([store compliance](store-compliance.md#the-store-build)).

## What goes on the list

Only WordPerch's own code, built from a commit on `main`, that brings no other company's program and makes the server download none. `prepare` refuses a package whose author isn't WordPerch, one that connects an AI program, one that changed under an old version number, and one that differs by a byte from what its source builds. [`plugins/list.json`](../../../plugins/list.json) names the packages.

**Proposed first list**

| Plugin | Version | May | Why |
| --- | --- | --- | --- |
| Open Library | 2.0.0 | Read the library catalog, connect to openlibrary.org, keep its own data | WordPerch's own code. Free, no account, and it only suggests missing book details |
| Stump | 1.0.1 | Provide a library | WordPerch's own code. It talks only to the Stump server the admin enters. 1.0.1 only adds its author, which a list has to show |

Both already come with every server, so the first publication changes nothing a person sees. It proves the path, and lets a fix to either arrive without a new server.

**Left out**

| Plugin | Why |
| --- | --- |
| Claude, ChatGPT, OpenRouter | The connectors are WordPerch's code, but installing one makes the server download that company's program. They stay on the shelf, where each version matches the server it ships with |
| Antigravity | The approval to use it is for one account |
| Realtime voice | Already built into every server, and never run against a real service |
| Kavita | Already built into every server |
| Samples and test fixtures | Examples for plugin authors |

## The owner's steps

Do steps 1 to 3 once. Each command is typed in a terminal in WordPerch's folder, and each ends by saying what comes next. The first one may spend a few minutes fetching its tools.

### 1. Make the key

```bash
tools/release/plugin-list key
```

It asks you to choose a password and type it twice. Nothing shows while you type. It then says where the key is: `wordperch-list.key` in a folder called `wordperch-signing` in your home folder. Copy that folder to a USB stick you keep somewhere else, and type `copied`. Last, it prints one line starting with `key`. That line is safe to share: send it to whoever works on WordPerch. Never send the `.key` file or the password to anyone.

### 2. Make the spare

```bash
tools/release/plugin-list key --spare
```

The same again, for a second key that is used only if the first is lost or stolen. Give it a different password. Then **move** both spare files to a USB stick and delete them from the computer, so that a thief who takes one doesn't have the other. Send its line too.

The two lines are then committed to `WORDPERCH_KEYS`, the one in use first and the spare second. Wait until you hear that they're on `main`, then run `git pull` in WordPerch's folder so your copy has them. Steps 4 to 7 refuse until it does.

### 3. Let this computer publish

```bash
gh auth refresh --hostname github.com --scopes write:packages
```

It shows a short code and opens GitHub in the browser. Type the code there and choose Authorize.

### 4. Prepare, and read what it shows

```bash
tools/release/plugin-list prepare --first
```

It builds the plugins again, which takes several minutes, and shows each one's name, version, size, what it may do, and its fingerprints. Nothing is public yet. Leave out `--first` every time after the first.

### 5. Sign

```bash
tools/release/plugin-list sign
```

It asks for the key's password once for each new plugin and once for the list: three times the first time. It ends with `Signed.`

### 6. Publish

```bash
tools/release/plugin-list publish
```

It shows the same list again and asks you to type `publish`. Anything else stops it. The first time, it then shows a GitHub page to open: choose **Change visibility**, then **Public**, and type the name GitHub asks for. That can't be undone.

### 7. Check

```bash
tools/release/plugin-list check
```

It reads the list as a server does, without your account, and says each plugin is `installed`, then `A server reads the list without an account, and accepts it.` It takes several minutes the first time. Only after this should a release with the keys go out.

For a later update, repeat steps 4 to 7.

## Blocking something

```bash
tools/release/plugin-list block --version openlibrary 2.0.0 --reason "It could lose notes."
tools/release/plugin-list sign
tools/release/plugin-list publish
```

The reason is shown to every server's admin. Servers stop that version within six hours. `--package` blocks one exact file by its SHA-256, and `--stolen-key` a key. `publish` then names a file to copy over `plugins/shelf/blocked.json` and commit, so that new servers start with the same list. Don't skip that: it's also what a stolen key can't touch.

## If a key is lost

Nothing breaks: servers keep the plugins they have, and nobody else can sign. But nothing new can be published with that key.

- **You have a copy.** Put it back in `wordperch-signing`.
- **You have the spare.** Copy its two files back into `wordperch-signing`, then sign with `tools/release/plugin-list sign --spare`. Servers already trust it. Make a new spare, and let the next release carry the spare and the new one.
- **You have neither, or forgot the password.** Nobody can recover it. WordPerch needs a new key and **a new release that carries it**. Servers that don't update keep working but get nothing more from the list.

## If a key is stolen

A key is no use without its password, and a thief also needs your GitHub account to change what servers read. Act as if they had both.

1. Change your GitHub password and sign out its other sessions, so nothing more can be put in the list's place.
2. Copy the two spare files from the USB stick back into `wordperch-signing`, and run these. The first line needs the 16 characters printed beside the stolen key when it was made:

   ```bash
   tools/release/plugin-list block --stolen-key 0123456789abcdef --reason "This key was stolen."
   tools/release/plugin-list sign --spare
   tools/release/plugin-list publish
   ```

   A thief may have changed the public block list, so this starts again from `plugins/shelf/blocked.json` and names anything it leaves out. Block those again if they were yours. Within six hours, each server stops everything the stolen key signed. A thief can't undo that: a server takes no more block lists from a blocked key, and the key in use can never block the spare.
3. Run `prepare`, `sign --spare` and `publish`, so that the good plugins come back signed by the spare.
4. Make a new spare and ship a release whose `WORDPERCH_KEYS` holds the old spare first and the new one second. The stolen key isn't in it, so a server that updates never trusts it again, whatever it signed before.

**Without a spare**, `block` can't stop a stolen key, because a key can't sign the list that blocks it. Only a release with a new key does. That is why there are two.

WordPerch's keys also vouch for [recipes for AI programs](agent-recipes.md) in a registry an admin added. The block list doesn't reach recipes: only the release in step 4 ends a stolen key's power over those.

## Rules a server follows for keys and numbers

- Every list and block list has a number that only goes up. The server keeps the newest it took and the key that signed it (`plugin_signed_list`, migration V120).
- The order of `WORDPERCH_KEYS` is a rank. A later key can block an earlier one, never the other way round.
- When the key that signed the newest list is blocked or gone from the build, a list by the key that took over is accepted whatever its number. So a thief can't lock WordPerch out by using a very high number.
- A thing signed by both a blocked and a good key counts as signed by the good one.

## How the tool protects the key

- `cosign` asks for the password itself. The script never reads the password or the key, and refuses to sign when there's no terminal.
- It signs on this computer only, in a small registry that listens on `127.0.0.1` for as long as the step runs. Nothing is sent to Sigstore's public log.
- Signing never has a GitHub sign-in, and publishing never has the key. GitHub's sign-in is held in a private temporary folder and removed afterwards.
- `key` refuses to replace a key or to put one inside WordPerch's folder.
- `publish` refuses unless everything is prepared, unchanged since, signed by a key in the build and newer than what's public, and a person types `publish`.

## Automatic updates

They stay **off by default**. What has to exist first, from [the marketplace record](plugin-marketplace.md#automatic-updates), and whether it does:

| Needed | Today |
| --- | --- |
| A hosted registry for plugins | Prepared and rehearsed. Not published |
| A hosted registry for recipes | No |
| A signing key in the build, with who holds it, its backup and its replacement decided | Decided here. No key exists yet |
| A practised way to publish a signed block list | Rehearsed with a throwaway key, theft included. Never done on GitHub |
| The owner's decision | No |

## Verification

- `tools/release/plugin-list rehearse` does every step with a throwaway key between two registries on one computer. The reading side is the server's own code, in [`wordperch_list_live.rs`](../../../crates/plugins/tests/wordperch_list_live.rs). It also tries what must fail: nothing signed, a stranger's key, nobody saying yes, the same number again, a blocked version, and a stolen key.
- [`crates/plugins/tests/wordperch_list.rs`](../../../crates/plugins/tests/wordperch_list.rs) covers each refusal, no key, GitHub not answering, a redirect elsewhere, a takeover by the spare and a release with a new key.
- [`tests/integration/test_plugin_list.py`](../../../tests/integration/test_plugin_list.py) covers the script's own refusals.
- **Not tried:** GitHub itself. Its registry has no referrers API, and neither has the one in the rehearsal, but the first real publication is the first proof.
