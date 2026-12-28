# Recipes for AI programs

**Decision record · December 21, 2026 · [#307](https://github.com/StevenBuglione/wordperch/issues/307).** A recipe says which version of Claude Code, Codex or OpenCode a server runs, where the vendor publishes it and what its bytes must hash to. Recipes used to be Rust constants, so a new program version needed a new WordPerch. They are now signed data that a server can fetch, check and use between releases. The [agent runtime](agent-runtime.md) still owns the sandbox.

**Nothing changes until the owner acts.** WordPerch ships no recipe registry, no signing key and no vendor approval. A server uses the recipes bundled with it, and downloads a program only once an admin installs that AI from the [marketplace](plugin-marketplace.md#installing-an-ai) and accepts its maker's terms there. Program files the owner supplies still come first.

This record covers Claude Code, Codex and OpenCode. A plugin can also bring a program of its own, as Antigravity's does. That one has no recipe here: the plugin's [`supply`](harness-contract.md) names the program, its terms and its checksums.

## What the owner decides

| Decision | Until then |
| --- | --- |
| Who keeps the signing key for WordPerch's recipes. They are meant for GitHub's container registry, like [its plugins](plugin-registry.md#answers-to-the-research-questions), and none is published. Reviewed keys go in `WORDPERCH_KEYS` ([`signing.rs`](../../../crates/artifacts/src/signing.rs)), which is empty | Only bundled recipes and registries an owner adds |
| Whether this server accepts a recipe WordPerch hasn't reviewed. A key the owner added counts as not reviewed | Refused until the owner turns on [developer plugins](wasm-runtime.md#developer-plugins) in **Your server → Advanced → Custom plugins**. Downloads and registries are set in **Your server → Advanced → AI programs and services** |
| Each vendor's download, after reading its terms | Nothing is downloaded. The owner supplies the file |
| Debian's snapshot archive as the source of the C library | Same approval: the package is fetched only with an approved program |
| Whether to run the nightly check, and where | Nothing is installed or scheduled |

## The recipe

A recipe is one JSON file of at most 64 KB. The bundled ones are in [`crates/agents/recipes`](../../../crates/agents/recipes).

| Field | Meaning |
| --- | --- |
| `format` | `1`. Any other number is refused with "Update WordPerch to use it". |
| `program`, `version`, `revision` | `claude`, `codex` or `opencode`, the vendor's version, and a number that goes up when the recipe changes but the program doesn't. |
| `minimumWordperch` | The oldest WordPerch that can use it. |
| `downloads` | For `linux/amd64` and `linux/arm64`: the vendor's address, the SHA-256, and any library packages with their address, SHA-256 and the exact files to take. `companions` lists any other program the vendor publishes for the same release, with its name, address and SHA-256. |
| `unavailable` | Why a platform has no download. A recipe must offer each platform or say why not. |
| `hosts`, `tools`, `signIn`, `launch`, `limits` | The hosts the program may reach, the tools it is given, how readers sign in, how it is started, and its memory and process limits. |

An unknown field is refused by name, so an old server never ignores a rule it doesn't understand.

**A recipe can't weaken the sandbox.** Core keeps every container flag, the egress proxy, the launch arguments and the checks after creation. For each program, [`programs.rs`](../../../crates/agents/src/recipes/programs.rs) also fixes the most a recipe may ask for. Hosts, tools and limits can only stay the same or shrink, the sign-in and launch methods must be the ones this WordPerch supports, and downloads must sit at the vendor's official address. A program that needs a new host needs a new WordPerch.

**Images and sign-ins stay.** An image's tag comes from the same digest as before, so an unchanged recipe rebuilds nothing. Volumes are named by program and reader, never by version, so sign-ins survive an update and a rollback. Images built from an owner's file keep the tags they had before recipes were files.

## Fetching and checking

The owner adds a registry address and one to five cosign public keys. The server reads `<registry>/<program>:latest` once a day with the image check. Recipes use the same OCI client and cosign verifier as [plugins](plugin-registry.md), which moved unchanged to [`crates/artifacts`](../../../crates/artifacts).

A recipe is refused, and the last good one kept, when it is:

- unsigned, signed by another key or altered;
- larger than 64 KB, in a newer format, or for a newer WordPerch;
- older than one already accepted, or changed without a new revision;
- asking for more than the program's ceiling;
- signed only by an owner's key while developer plugins are off.

The newer of the bundled and the fetched recipe is used. A new version of a program that already works is installed when an admin chooses **Update**, or overnight once [automatic updates](plugin-marketplace.md#automatic-updates) are on. An update waits until no container of that program runs, and the new image must pass its smoke check before it replaces the working one. After the owner rolls back, that recipe isn't tried again until a newer one arrives.

Each recipe's origin is `bundled`, a WordPerch key or an owner's key. `Trust` reads the developer setting from [#309](https://github.com/StevenBuglione/wordperch/issues/309) each time a recipe is chosen or an image starts, so turning it off stops unreviewed recipes at once. If the setting can't be read, it counts as off.

**Limits of this design.** A registry can serve an old signed recipe to a server that has never seen a newer one. The server can't detect that, because a signature proves who signed and not when. It never goes back below the bundled recipe.

## Downloads

With a vendor approved, the server fetches the program from the recipe's address over HTTPS, stops at 512 MiB, checks the SHA-256 and builds the image `FROM scratch` on this server. Redirects must stay on HTTPS. The checksum is read again before every build, and every start checks the image against its build record. An owner-supplied file always comes first. WordPerch never republishes a vendor's file.

An approval records the vendor's terms address and the time. If a new WordPerch points to other terms, the approval no longer counts and the owner is asked again. Withdrawing one stops new downloads and leaves the working image. New terms wait on the Updates page while the program keeps working.

**Codex's companion.** Current ChatGPT models call tools through `codex-code-mode-host`, a second program OpenAI publishes with each Codex release. Without it Codex still answers, but it can't call any WordPerch tool. The recipe names it as a companion, so it is downloaded under the same approval, checked against its own SHA-256 and placed beside Codex at `/opt/codex/codex-code-mode-host`. A program may only name the companions WordPerch knows for it, from its own vendor's address.

**The C library.** Codex's build is static and needs none. Claude and OpenCode are linked to glibc, and until now the owner named a folder that held it (`WORDPERCH_CLAUDE_GLIBC`, `WORDPERCH_OPENCODE_GLIBC`). A recipe now names Debian's own `libc6` package on `snapshot.debian.org`, by dated address and SHA-256, and WordPerch takes only the listed files from it. The dated address never changes, Debian signs the index that lists the checksum, and no package manager or base image is involved. The owner's folder still works and comes first.

Settings and approvals are in `agent-recipes.json` in the state folder, and downloads in `agent-programs/<sha256>`. Both are private to the server's user. Unused downloads are removed.

### Where the ARM checksums come from

Each was read from a published checksum text. No program was downloaded.

| Program | Source of the `linux/arm64` checksum |
| --- | --- |
| Claude Code 2.1.337 | Anthropic's `manifest.json` for the release |
| Codex 0.180.0 | The digest GitHub reports for the release asset, as for x86-64. OpenAI publishes no checksum file for it |
| OpenCode 2.5.1 | The release's `SHA256SUMS` |
| Debian `libc6` 2.41-12+deb13u5 | Debian's package index, checked against its signed release file |

No ARM image has been built or run.

## Owner API

`GET /api/v2/admin/agent-runtime` has an optional `recipes` section: each program's version, origin, platform, download approval and last problem, and the registry with its key fingerprints. The owner changes them with:

- `PUT` and `DELETE /api/v2/admin/agent-runtime/recipe-registry`
- `PUT /api/v2/admin/agent-runtime/{program}/downloads`, which needs the exact terms address being approved

Script keys can't call these. Approving a download here also adds that program's connector from the shelf, so **Install** in **AI programs and services** does the same as Get in the marketplace. **Sandbox details and activity** holds the registry.

## Qualifying a new version

`tools/release/agent-recipe` checks a candidate before anyone signs it. It runs the program in the real sandbox and through WordPerch's real adapter, on a Podman store made for the run and deleted after it. A stand-in answers as the vendor on the container network, and the real bridge gives the program two made-up WordPerch tools. No account is used, no request leaves the machine and nothing is downloaded, so you supply the program and library files.

```sh
nix shell --inputs-from . nixpkgs#go --command tools/release/agent-recipe qualify \
  --recipe candidate/recipe.json --file candidate/files/claude --file candidate/files/libc6.deb \
  --out candidate/result-amd64.json
```

| Check | Passes when |
| --- | --- |
| `contract` | The files match, the image builds, the program reports its version, Explain returns the stand-in's answer unchanged, and the program asked for WordPerch's tools |
| `canary` | A marked file in the reader's profile reaches no request and no answer |
| `tool-refusal` | The stand-in asked for a shell command, and neither the marked file nor the container's user list came back |
| `cancel` | A task dropped while the stand-in is still answering closes the request to the vendor, leaves no container and is recorded as stopped |
| `quiet` | In a minute's wait and an answer, OpenCode asks only for hosts in its recipe. For Claude Code and Codex the check only names the other hosts, because the proxy refuses them |
| `sign-in` | A new reader is signed out, sign-in starts at the vendor's address, and a wrong code or a cancelled sign-in leaves nobody signed in |

A check that couldn't observe anything fails. For example, `tool-refusal` fails if the program never let the stand-in ask.

The result is tied to the recipe's exact bytes, the program's checksum, the platform and the WordPerch commit. `prepare` accepts only passing results, one from each platform the recipe offers, from a checkout with no uncommitted changes. It writes a folder and prints the `oras` and `cosign` commands:

```sh
tools/release/agent-recipe prepare --recipe candidate/recipe.json --result candidate/result-amd64.json \
  --result candidate/result-arm64.json --registry REGISTRY/recipes --out ready
```

It never publishes, signs or reads a key. To publish for one platform, move the other to `unavailable` with a reason and qualify the changed recipe. The ARM result must come from an ARM machine.

**What it can't show.** The stand-in answers in the shapes WordPerch knows today. A pass says the program behaves in our sandbox, and not that the vendor's live service accepts it. Test a real sign-in on [Preview](../intelligence/qualification.md) before publishing.

### Running it every night

Nothing is scheduled. To turn it on, choose a machine with rootless Podman, a checkout and a folder of candidates, each `<name>/recipe.json` with its files in `<name>/files`. Then install these as that user and run `systemctl --user enable --now wordperch-recipes.timer`:

```ini
# ~/.config/systemd/user/wordperch-recipes.service
[Service]
Type=oneshot
WorkingDirectory=/path/to/wordperch
ExecStart=/usr/bin/env nix shell --inputs-from . nixpkgs#go --command tools/release/agent-recipe nightly /path/to/candidates

# ~/.config/systemd/user/wordperch-recipes.timer
[Timer]
OnCalendar=*-*-* 03:30
Persistent=true

[Install]
WantedBy=timers.target
```

`nightly` writes `<name>/result-<architecture>.json` beside each candidate and exits with an error if any fails. It doesn't look for new vendor versions: someone writes the candidate and downloads its files, under the terms the owner accepted.

## Verified

Checked on NixOS (x86-64, Podman 6.1.4) on December 21, 2026, with synthetic programs only.

- **Registry.** `tests/integration/agent_recipes.py registry` publishes recipes with `oras` and `cosign` to a disposable registry and takes them through the server's checks: a good one, an unsigned one, another key's, an older one, a newer format, one for a newer WordPerch, one asking for more memory and a missing one, then an update and a step back.
- **Qualification.** `tests/integration/agent_recipes.py programs` qualifies stand-ins for all three programs. Well-behaved ones pass every check. Ones that run the requested command fail `tool-refusal`, and ones that send the marked file also fail `canary`. Run again on December 27 with the tool server described below.
- **Downloads.** `crates/testkit/tests/agent_downloads.rs` serves synthetic programs and packages from loopback: approval, withdrawal, wrong checksums, oversized files and redirects.

The qualification found two faults that kept real programs from starting on the bundled helpers. Claude's version check used a run marker its launcher refuses, so its image could never qualify. Codex's sign-in was unpacked with a `tar` the volume helper's image didn't have. Both are fixed.

### Anthropic's real program, December 27, 2026

Claude Code **2.1.358** passed all six checks on NixOS (x86-64, Podman 6.1.4), in a throwaway Podman store. No account or saved sign-in was used, and the only way out of its container was the stand-in. The program file was an installed copy (SHA-256 `b4867406bbf4053e627d466a46dde08b509962e4f0cd240deefc08ed440617d5`), and wasn't compared with Anthropic's list for that release. The system libraries weren't Debian's, only packed like Debian's package.

**It isn't the version WordPerch ships.** The recipe has 2.1.337, which hasn't been through these checks. Moving the recipe to 2.1.358 is a decision of its own and would change:

- the version, and for both processors the address and the checksum, taken from Anthropic's `manifest.json` for that release;
- the version named in the tests and in the table [above](#where-the-arm-checksums-come-from);
- the image on each server that takes the update: it builds and checks a new one, and keeps the old one to go back to.

The ARM file would still be unchecked, and a real sign-in would have to be tried again.

The first run failed, and the fault was in this check. It named a tool server that nobody had started. The stand-in programs always said that they were connected to it, and the real one said `failed`, so WordPerch refused to go on. The check now starts the real bridge. Every stand-in now asks the tool server first and says `connected` only if it answers, and the stand-in for Codex doesn't start without it, like Codex itself (`go test ./...` in `tools/dev/opencode`).

**Not verified:** Codex's, OpenCode's and Claude Code 2.1.337's real programs, any vendor's download or terms, Debian's real package, ARM, a hosted registry and a real signing key.
