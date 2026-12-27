# Agent runtime

**Implementation record · December 14, 2026 · [#154](https://github.com/StevenBuglione/wordperch/issues/154).** The [core boundary](core-boundary.md) puts sandbox enforcement in core. Agent programs such as Claude Code, Codex, Antigravity and OpenCode run only in containers that core starts. This record covers the server-side runtime that finds the engine, shapes every container, refuses anything weaker and checks the engine kept the shape. It also covers the egress proxy container and Claude, the first program to run on the runtime ([#175](https://github.com/StevenBuglione/wordperch/issues/175)). The code is in `crates/agents`.

## What it does

| Part | Behaviour |
| --- | --- |
| Engine API client (`engine.rs`) | Speaks Podman's Docker-compatible Engine API, and Podman's own API where that says more, over a Unix socket. It never pulls an image. |
| Private Podman service (`service.rs`, [#307](https://github.com/StevenBuglione/wordperch/issues/307)) | On Linux, starts WordPerch's own Podman service and stops it with the server (see [The Podman service](#the-podman-service)). This is the only file in the agent runtime that may start a host program, and it starts only `systemd-run` and `systemctl`. |
| Engine checks (`discovery.rs`) | Before use, the socket must belong to the server's user, the engine must be Podman 4.9 or newer, and Podman's own API must report that it runs rootless. Docker and a rootful Podman are refused. macOS is described [below](#macos). The owner sees why there is no sandbox: "Needs Podman on your server", "Podman 4.3.1 is too old. WordPerch needs 4.9 or newer", "Podman couldn't start. The server needs a systemd user session" or "Podman is installed but isn't answering on your server". |
| Sandbox shape and gate (`sandbox.rs`) | Builds the create request for three roles: agent, volume preparation and egress proxy. The gate refuses any request that is missing or weakens a setting before the container exists. |
| Read-back | After the engine creates the container, its inspection must show every setting. A failed check removes the container unstarted. Podman's compatible API lists dropped capabilities by name rather than `ALL`, so the runtime reads the bounding and effective capability sets from Podman's own API. |
| Runtime manager (`runtime.rs`) | Resolves local images, makes per-reader volumes, creates the internal and egress networks, and starts attached containers. It also sweeps the containers this server's own last start left behind (see [Several servers on one Podman](#several-servers-on-one-podman)). Nothing starts without an engine, and there is no host-process fallback. An attached container's input and output run at the same time over the engine socket, so a program that waits for its input before it prints anything, such as Claude's sign-in, still gets it (#175). |
| Local images (`AgentRuntime::build_image`, `tar.rs`) | Builds an image `FROM scratch` through the engine's `/build`, from files WordPerch hands it in a tar archive, with `pull=0`. Nothing is pulled. The tag must be under `localhost/`. |
| Volume fill (`AgentRuntime::fill_volume`) | Fills a prepared reader volume from a tar archive. Unpacking runs inside an agent container, as the agent's user, with no network, by the volume helper under the name `/bin/tar`. It writes only new files and folders inside the volume. `start_once` creates the program's container while the volume is filled, starts it only after the fill succeeded, and removes it if the fill failed. |
| Egress proxy (`egress.rs`) | Starts the proxy as its own container and logs every request (see [Egress proxy](#egress-proxy)). |
| Status (`status.rs`, [#178](https://github.com/StevenBuglione/wordperch/issues/178)) | Read-only. Reports the engine (version, rootless), whether readers must sign in again after the move from Docker, and for each harness whether its recipe's version is installed. It only lists images that carry the `dev.wordperch.harness` label, and reads their `dev.wordperch.harness.version` label. It never creates, pulls or starts anything. The report names no socket path, image id or account. |
| Process adapter (`process.rs`) | Presents a started container as a process: standard input in, the engine's multiplexed output split back into standard output and standard error, and the exit code. The container is removed when it stops. `destroy` kills and removes it. Output is held in bounded pipes, so a stalled reader holds the container back instead of filling the server's memory. |

## The Podman service

[#307](https://github.com/StevenBuglione/wordperch/issues/307) made Podman the only container engine for agent programs. It replaced the first design from [#154](https://github.com/StevenBuglione/wordperch/issues/154), which used whichever rootless Docker or Podman the owner already ran. The sandbox rules from #154 are unchanged. Docker can stay installed, and can still run the WordPerch server itself.

- **Its own service.** The server asks the user's systemd to listen on a private socket and to run `podman system service` when something connects. The unit is `wordperch-podman-<id>-<start>`. The ID comes from the state folder, so two installations never share one. Each start has its own name and socket, because an old helper can take longer to stop than the server waits, and it deletes its socket when it goes. The socket is `$XDG_RUNTIME_DIR/wordperch-podman-<id>/<start>.sock`, open only to the server's user. The owner doesn't turn on `podman.socket`.
- **Why systemd starts it.** The packaged server runs with `NoNewPrivileges`, and rootless Podman needs the setuid `newuidmap` helper. Podman as a child of the server could fail after a restart. systemd starts it outside that limit, and the server keeps the limit.
- **Starting and stopping.** It starts when needed, exits after 60 idle seconds and starts again on the next request. A running program keeps it up. The server stops it when it shuts down, even while Podman is still being opened, and replaces one that a crash left behind.
- **Podman's own image rules.** Podman builds nothing without a `policy.json` that says which images it may use. Most systems bring it in `containers-common`. `wordperch doctor` looks where Podman looks (`image_rules.rs`): `~/.config/containers`, `/etc/containers` and `/usr/share/containers`. When there is none, it says so and gives the command that writes the usual file. The installer doesn't write it, because the file holds for everything the user runs in Podman.
- **Reading never waits.** The server opens the sandbox only after it is serving. If Podman is missing, old, broken or slow, only agent tasks are off.
- **Same storage as before.** The service uses the server user's normal Podman storage, so sign-ins made with Podman before #307 stay. A separate store would have lost them for no gain, because the same user owns both.
- **Which Podman.** The first `podman` on the server's `PATH`, or the absolute path in `WORDPERCH_PODMAN`. 4.9 is the oldest release that passed the live check and the one Ubuntu 24.04 ships. Older ones are refused.
- **How an owner gets Podman.** The installer runs without administrator rights, so it can't install a system package. When Podman is missing, `getting.rs` reads `/etc/os-release`, and `wordperch doctor` and **AI and X-Ray** show the install command for apt, dnf, zypper or pacman, followed by a restart of WordPerch. On Debian before 13, Ubuntu before 24.04 and systems built on that Ubuntu, the packaged Podman is older than 4.9, so they name the version that brings a newer one instead. On an unknown system there is no command, and in a container no advice.
- **Sign-ins from Docker aren't moved.** Copying them would keep a second engine in the code to read secrets out of. Instead, the owner sees that readers must sign in again, and each reader sees that program as signed out. The old Docker volumes named `wp-agent-…` still hold those sign-ins. WordPerch doesn't touch them; the owner can remove them with `docker volume rm`.
- **In a container.** A server that runs in a container has no systemd user session, so agent tasks stay off there. #307 tracks a companion container for that case.

### Verified on Linux, December 21, 2026

`agent_engine.py` ran on NixOS x86-64 with kernel 6.18 and cgroup v2, against real Podman 4.9.3, 5.0.3, 5.4.1 and 6.1.4 from nixpkgs. Each had an empty store of its own. Podman 4.8.3 was refused. The program was a static shell with synthetic files; no AI program or account was used. On each accepted release:

- the image was built from scratch, with nothing pulled;
- the program ran as `1000` with no capabilities, `NoNewPrivs` 1, `Seccomp` 2, a read-only root, no network, no engine socket and the asked memory and process limits;
- a staged file and standard input arrived;
- on the filtered network, the program had no default route, and the proxy container was on both networks;
- after the service stopped and started again, the reader's volume still held the same file, and the sweep removed what was left behind, including a proxy that had kept running.

On December 23, 2026 `agent_engine.py`'s two checks, now including two servers on one Podman, passed on Podman 5.0.3 and 6.2.1 in a NixOS virtual machine. Neither server could remove the other's running program, proxy, networks, sign-in or image.

On December 26, 2026 its three checks passed on Podman 6.1.4. The third covers [a new helper for an installed program](harness-contract.md#how-a-new-helper-reaches-an-installed-program), with a made-up program and helper. A starting server with a newer helper rebuilt the image, and that helper then ran in the sandbox. A made-up sign-in file in the reader's volume was still there. After going back to the older image, the next start left it alone.

An earlier run, before the filtered-network step was added, also passed on 6.1.4 from a process with `NoNewPrivileges`, as the packaged server has.

A debug build of the server was also started on throwaway state folders with Podman 6.1.4, with a Podman that never answers and with one that fails. It answered requests in under a second each time, kept serving, and stopped its Podman service when it shut down. After the Podman that never answers, an empty runtime folder stayed until the next start.

The installed household server wasn't changed or tested.

```sh
python3 tests/integration/agent_engine.py --busybox <static busybox> <podman> [<podman> ...]
```

### Without a working Podman, and through an update

On December 27, 2026 `server_manager.py --programs-only` passed on Debian 12, Ubuntu 24.04 and Fedora 45. It installed the packaged server of build 288 (`ec5520066`) in x86-64 virtual machines on an AMD Ryzen 9 5900X.

| System | Kernel | Podman |
| --- | --- | --- |
| Debian 12 | 6.1.0-59 | 6.1.4, added from nixpkgs |
| Ubuntu 24.04 | 6.8.0-155 | 6.1.4, added from nixpkgs |
| Fedora 45 | 7.2.11 | 6.1.3, its own |

- **Reading.** A page was read and the new place kept before Podman was there (Debian and Ubuntu; Fedora brings its own), and after a start with a Podman that never answers or always fails. With those two a page took 1.0 to 2.8 seconds. Each time the owner was told that Podman is missing or isn't ready.
- **Signed in.** A stand-in program was installed and signed in to, and answered from its container. It answered with the same sign-in, from the same volumes, after `wordperch update` to a candidate of build 289 (`aeba49570`, with a newer database), after a power cut and after `wordperch rollback`.

The program and its account were made up, so this says nothing about a vendor's own sign-in. Podman from a distribution's own packages was used only on Fedora. A later run on the same day, with bundles of the change that adds the advice, checked on Debian 12 and Ubuntu 24.04 what `wordperch doctor` says when Podman is missing. The command it gives on Ubuntu was not run there, because those test machines reach no package server. It was run by hand on another fresh Ubuntu 24.04.5 machine with build 290, which could reach only Ubuntu's own archive. `sudo apt install podman` alone failed with "Package 'podman' has no installation candidate", because a new machine has no package lists yet, so the advice now begins with `sudo apt update`. After that Ubuntu's own Podman 4.9.3 was installed, the server came back and `wordperch doctor` said the AI programs can run. No AI program was started with it. In the gate, `whole_server.rs` starts the real server program with a missing, a failing and a silent Podman and reads a book from it.

## The sandbox

Every agent container has:

- user `1000:1000`, never root;
- a read-only root filesystem;
- every capability dropped;
- `no-new-privileges`;
- the engine's default seccomp, AppArmor and SELinux settings, with any option that turns them off refused;
- no privileged mode, host namespace, bind mount, device or engine socket;
- process and memory limits, with no swap beyond the memory limit;
- no terminal;
- logging off;
- tmpfs only at `/work` (`noexec`) and `/tmp`.

The only volume is the reader's own, mounted at `/profile`. The network is either none, or the provider's internal network with `HTTPS_PROXY` set to WordPerch's egress proxy. Environment variables that point at an engine, an SSH agent or a desktop session are refused.

Volume preparation is a separate container. It runs as root with only `CHOWN`, has no network, and runs one fixed command that sets `/profile` to `0700` and gives it to the agent's user. The proxy role may not mount a volume.

### Reader volumes

A reader's volume is named `wp-agent-<provider>-<digest>`. The digest is an HMAC of the provider and reader under a server key, so the engine's lists never show who a volume belongs to. The server must keep that key stable, or readers lose their sign-ins. The volume holds the program's sign-in and nothing else. A disconnect removes it.

Codex gets a volume for each step instead, removed when the step ends. For a call, that empty volume can be [made a little early](voice-agents.md#ready-before-the-call).

### Several servers on one Podman

Two WordPerch servers run by the same Linux user, such as an everyday one and a Preview, use the same Podman storage unless one is given its own. Neither may touch what the other uses.

- **Installation id.** Each server makes a random id at its first start and keeps it in its state folder as `agent-installation.id`. It isn't secret and isn't derived from the volume key. Every container, volume and network carries it as `dev.wordperch.agent.installation`. If the file is damaged, AI programs stay off rather than run under a new id. A copy of a state folder that is run beside the original must delete `agent-installation.id` first, or both count as one server.
- **Containers.** The sweep at startup and the count that makes an update wait look only at containers with the server's own id.
- **Networks.** Each server has its own, so one server's proxy is never on another's network.
- **Volumes.** Volume names already differ, because each server has its own volume key. Removing an AI with its sign-ins, and the checks for whether an AI was used before, now also skip volumes with another id.
- **Images.** Identical images are shared. Each server names the images it uses `localhost/wordperch-in-use/<installation>:<digest>`, and removing one takes away only that server's name. The image itself goes with the last server's name. The owner's status doesn't show a program as installed when only another server uses its image.

Versions before this one (December 23, 2026) put no id on anything, and remove every WordPerch container at startup, whoever started it. **Don't run one of them on the same Podman storage as another server.** Give the second server its own storage with `WORDPERCH_PODMAN`, pointing at a script that adds `--root`, `--runroot` and `--tmpdir`.

After an upgrade, the server removes an old container only if it can prove it's its own, because the container mounts the volume of one of its readers. A normal stop already removes the rest, so there is usually nothing left. After a crash, an old proxy or tools bridge has no volume and nothing says who started it. The server leaves it alone and logs "AI containers from an earlier WordPerch version were left alone" with the container ids. In the same way, it keeps old sign-in volumes that belong to none of its readers, and AI program images built by an earlier version.

To clear them, first make sure that no other WordPerch server uses this Podman. These commands list what has no installation id:

```sh
podman ps --all --filter label=dev.wordperch.agent --format '{{.ID}} {{.Names}} {{index .Labels "dev.wordperch.agent.installation"}}'
podman volume ls --filter label=dev.wordperch.agent --format '{{.Name}} {{index .Labels "dev.wordperch.agent.installation"}}'
podman images --filter label=dev.wordperch.harness
```

Remove a line that ends without an id with `podman rm --force <container>` or `podman volume rm <volume>`. Deleting a volume signs that reader out. Remove an unused image with `podman rmi <image>`; Podman refuses while a container uses it. The networks `wp-agent-<provider>-int` and `wp-agent-<provider>-out`, which have no id in their names, can go with `podman network rm` once nothing is on them.

A server that is gone for good leaves its names on its images. Remove them with `podman rmi localhost/wordperch-in-use/<installation>:<digest>`.

### Networks

- `wp-agent-<provider>-<installation>-int` is created as an internal network. An agent on it has no route out.
- `wp-agent-<provider>-<installation>-out` is the egress network. Only the proxy joins it.

An existing network with the wrong isolation is refused rather than reused.

### Egress proxy

The runtime runs the proxy from `tools/dev/opencode/egress` in a proxy-role container as `65534:65534`. The proxy starts on the provider's egress network and then joins its internal network. Before an agent starts, the runtime checks that the proxy is attached to exactly those two networks and reads its internal IPv4 address. Agents on the internal network get `HTTPS_PROXY=http://<address>:3128`.

An `EgressPolicy` holds the recipe's hosts and the owner's open-web choice:

- **Hosts.** A host is named exactly, or as `*.example.com`, which covers subdomains only.
- **Open web.** Off unless the owner turns it on for agent tasks. When on, it sits beside the recipe's hosts and admits any other public host name.

In both cases the proxy accepts only `CONNECT` to port 443 of a host whose every address is public. Anything else gets 403. Each request is a JSON line on the proxy's output: the time, the host, the port, the decision, the reason and, for an admitted request, its mode. The mode is `allowlist` for a recipe host and `open` for the open web. A matching `close` line gives the byte counts and the duration. The runtime collects these as `EgressEvent`s and adds the provider. The proxy never sees request content, headers or credentials, and it never terminates TLS.

When either side of a tunnel ends, the proxy closes both at once. A cancelled or killed agent never leaves an upstream stream running ([#159](https://github.com/StevenBuglione/wordperch/issues/159)).

The runtime builds the proxy image `FROM scratch` from a static build of the proxy, tagged and labelled with the binary's SHA-256. Nothing is pulled.

The proxy ships with the server ([#154](https://github.com/StevenBuglione/wordperch/issues/154)). Nix builds it with the other Go helpers (`agentHelpers` in `flake.nix`) as static `linux/amd64` and `linux/arm64` binaries, with nothing downloaded, and `nix build .#wordperch-server` puts them in `libexec/wordperch/agent` beside the server (`crates/agents/src/helpers.rs`; `WORDPERCH_AGENT_HELPERS` names another folder). The server picks the build that matches the engine's architecture: on macOS and Windows, that is the architecture of the engine's Linux VM. A server without the helpers has no proxy, and agent programs then refuse to start.

### Proxy supervision

`EgressSupervisor` (`supervisor.rs`) keeps one proxy per provider running for as long as the server runs ([#176](https://github.com/StevenBuglione/wordperch/issues/176)). The server's agent host (`host.rs`) creates it when it finds a rootless engine, and closes every proxy when the server stops.

- **Start.** A provider's proxy starts the first time one of its agents asks for `url(provider)`. Nothing runs for a provider that no task has used.
- **Allow-list.** `EgressPlans` builds each provider's policy from its declaration ([#101](https://github.com/StevenBuglione/wordperch/issues/101)): the recipe's `egress` hosts, then the `network:` hosts granted to hooks of the same plugin ([#108](https://github.com/StevenBuglione/wordperch/issues/108)). Hosts that are not valid names are dropped. One plugin's hooks never widen another provider's proxy. WordPerch's built-in Claude and Codex declare no hooks, and plugins cannot yet declare agent programs, so today each proxy admits its recipe's hosts only. A provider without an agent recipe gets no proxy. Open web access is off unless `WORDPERCH_AGENT_OPEN_WEB=on`; any other value stops the server at startup. When a policy changes, the next request replaces the proxy, which does not count as a restart.
- **Health.** Every 30 seconds, and before each request for its address, the server checks that the proxy's output is still open, that the engine still reports the container, and that it sits on exactly its two networks at the address agents were given. A proxy that fails a check is removed and started again, and the restart is counted with its reason: *The proxy stopped*, *The proxy left its networks*, *The proxy's address changed* or *The container engine did not answer*.
- **Backoff.** When a start fails, the scheduled check waits 1, 2, 4 … up to 300 seconds before the next try. An agent that asks for the proxy tries at once, and is refused if the start fails.
- **What it keeps.** Counts of admitted and refused requests and the last 20 refusals, each with its time, method, host, port and reason. The proxy's own log keeps its last 1,000 lines in memory. Neither holds request content, headers or credentials, which the proxy never sees.

## Claude on the runtime

Claude runs only through `ClaudeContainers` (`wordperch_providers::claude`, [#175](https://github.com/StevenBuglione/wordperch/issues/175)). The old command-line sandbox, its bind mounts and its host-side relay are gone.

- **Image.** The Claude recipe makes `localhost/wordperch-claude:<version>-<digest>` from scratch. It holds the verified binary at `/opt/claude/claude`, the glibc loader and libraries, the trust store and a `claude` user (`1000`, home `/tmp`). The image carries the binary's SHA-256 as a label. Before every run, `ClaudeContainers` checks that label against the verified install. An image name instead of a local image ID is refused.
- **Sign-in.** Each reader's sign-in lives in their own volume at `/profile` (`CLAUDE_CONFIG_DIR`). A disconnect removes the volume only after Claude reports that it is signed out.
- **Network.** Claude joins only `wp-agent-claude-<installation>-int`. The way out is the proxy, which admits `anthropic.com`, `claude.ai` and `claude.com` and their subdomains.
- **Limits.** Each run is a new agent container, with 2 GiB of memory and 256 processes.

### On the server

The server runs readers' Claude through its Claude provider ([#175](https://github.com/StevenBuglione/wordperch/issues/175)). It is the only way the server starts Claude:

- **Verified image.** Every request asks `RecipeImages` for the current verified recipe image. The image must still be on the engine under its recorded ID and labels (#177). The run then starts the program version and SHA-256 recorded at build time, and `ClaudeContainers` checks the image's own label against that SHA-256.
- **Proxy.** Each run's `HTTPS_PROXY` is the supervised proxy's address, `AgentEgress.url("claude")` (#176). It admits the hosts Claude's recipe declares, the same ones as before.
- **Volumes.** Each reader has one volume, named with a key kept in the state folder (`agent-volume.key`, owner-only) so a restart finds the same volumes. A new volume is prepared by the volume helper, `tools/dev/opencode/prepare`. It ships with the server beside the proxy and is built into a `FROM scratch` image at `/bin/sh`. It is not a shell: it runs only the sandbox's fixed ownership step and refuses anything else, so preparing a volume needs no downloaded image. The same program is in the image as `/bin/tar`, where it only unpacks the server's archive into the volume.
- **Read-only sign-ins.** Only Claude's own sign-in and sign-out mount the reader's volume writable. Every other run (status, Explain) mounts it read-only. Claude starts through `/opt/claude/launch`, WordPerch's launcher (`tools/dev/opencode/claudelaunch`), which ships with the server and is added to Claude's image beside the unmodified program. The launcher copies the volume into the container's own temporary space and runs Claude on that copy, which goes away with the container. If Claude refreshed its sign-in, the launcher reports the new `.credentials.json` to the server once Claude has ended. It sends one line on standard error, marked with a nonce that only the server knows, and the server removes that line before anything reads Claude's output.
- **Write-back.** The server accepts only that file, and only in the shape Claude keeps (`claudeAiOauth` with an access token, a refresh token and an expiry, and nothing else). The account recorded in the run's copy must be the account recorded in the volume. It then runs `launch store <sha256>` in a short container with the volume writable and no network. That step replaces the file atomically, under a lock, only if the volume still holds the file the run started from. When two runs refresh the same sign-in at once, one is saved and the other is dropped, so an older token never replaces a newer one. A refused or dropped file leaves the volume as it was. Nothing else in the copy is kept. The file is never logged, printed or recorded. Recent runs show only "Sign-in refresh · Saved" with its time, or why it wasn't saved. An image without the launcher can't keep sign-ins read-only, so it is refused until it is rebuilt.
- **Volumes stay the server's.** Docker, which ran agent programs until #307, copied an image's folder, with its owner, into an empty volume mounted over it. That undid the volume helper's preparation for Claude's image, which has its own `/profile`. Every reader volume is now mounted with `NoCopy`, and the sandbox gate refuses a mount without it. It also checks after creation that a volume asked for read-only is read-only.
- **Refused, never moved.** Without a rootless engine, a verified image, the proxy or the volume helper, each request is refused with the reason, and the reader sees `claude_unavailable`. Nothing falls back to another program or to a host process.
- **Turned on by installing it.** Installing Claude from the [marketplace](plugin-marketplace.md#installing-an-ai), or `WORDPERCH_AI_PROVIDERS=claude` as before, lists Claude for readers' sign-in (#101) and their study choices (#191), as `account:claude` on Haiku with an `allowance` charge. The route is listed even when Claude can't run, and then refuses every request with the reason.
- **Image source.** An installation the owner chose always comes first: `WORDPERCH_CLAUDE_PROGRAM` (one of Anthropic's published builds, unwrapped and unpatched), `WORDPERCH_CLAUDE_GLIBC` (the folder with the loader and C libraries) and, optionally, `WORDPERCH_CLAUDE_TRUST_STORE`. That plan is marked unmanaged, so the owner updates the program. Without one, the server downloads the version its [recipe](agent-recipes.md) names, but only after the owner approves Anthropic's download. The default is not approved. The image is built and qualified on the next check, or when the owner selects **Update**.
- **Last runs.** `AgentRuns` keeps each program's last 20 runs in memory: what each was for (`status`, `sign_in`, `sign_out`, `explain`, or `credentials` for a sign-in written back), when it started, how long it ran and how it ended (`completed`, `failed`, `stopped`, `refused`, or `discarded` for a refreshed sign-in that lost to a newer one), with the reason. No run names a reader or keeps what Claude printed. `GET /api/v2/admin/agent-runtime` carries them as each harness's `runs`. **AI and X-Ray** shows the newest six under **Recent runs**, for example "Claude · Explain · 7 minutes ago · Finished in 6 s" or "Claude · Sign-in · Refused: The proxy stopped".

## Recipe images

`RecipeImages` (`images.rs`) builds, verifies, updates and rolls back each agent program's image ([#177](https://github.com/StevenBuglione/wordperch/issues/177)).

- **Recipe.** The approved versions are [recipe files](agent-recipes.md), bundled or fetched from a registry the owner trusts. The server turns a provider's `HarnessRecipe` into an `ImageRecipe` (`image_recipe`): the program, its version, the vendor's published SHA-256 and a revision. The revision is a digest of the whole recipe, so any change to it gives a new tag, `localhost/wordperch-<program>:<version>-<revision>`. A recipe that publishes only a signature is refused until WordPerch can check signatures.
- **Source.** A `ProgramSource` supplies the program's bytes. A local source reads a program already installed on the server, such as the one Anthropic's installer placed. The vendor download is another source, used only for vendors the owner has [approved](agent-recipes.md#downloads). Whatever the source, the bytes must match the checksum in the recipe (SHA-256, or SHA-512 where the vendor publishes only that), or nothing is built. The program is never modified.
- **Build.** The image is built locally `FROM scratch`, or from an approved base pinned by digest that is already on the engine. Nothing is pulled. A recipe may name only a base on the approved list. WordPerch approves none yet, so every image is built from scratch, and a recipe that names a base fails its update with "The recipe's base image is not on the approved list". The program's layout supplies the files around it. Every image carries `dev.wordperch.harness`, `dev.wordperch.harness.version`, the recipe revision and the program's SHA-256, so the owner's status (#178) sees it.
- **Update.** A candidate replaces the working image only after it passes the qualification smoke test that the caller supplies: a synthetic Explain, the canary files, a refused tool and the sign-in status. If it fails, the candidate is removed, the working image stays, and the reasons are returned for the owner. The removal retries for up to 10 seconds, because the container the smoke test ran in can hold the image for a moment after it stops. After a passing update, the image before is kept for rollback, and older images of the program are removed unless [another server](#several-servers-on-one-podman) uses them.
- **Ledger.** The image ledger records each program's current and previous image in one private file, replaced atomically. Each image is recorded by its content-addressed ID, together with the program, version, recipe revision and program SHA-256 it was built from. Entries written before these records existed are checked by their program label alone.
- **Verified before use.** `verified(program)` hands out the current image only if three things hold. First, the engine still has that exact ID: an image is looked up by its ID, so a rebuilt or retagged image cannot stand in for it. Second, its labels still match the record. Third, the server still trusts the key its recipe was signed with, and for a program from a plugin that key is the digest of the running plugin. Otherwise it refuses with the reason, and `current` returns nothing. Agent launchers start from `verified`. A question refused here logs one warning with the program and one of `image_untrusted`, `image_missing`, `image_changed` or `image_unrecorded`, which is also its `wordperch.ai.reason`.
- **Repair.** `repair(program)` rebuilds an image that is gone or no longer trusted, from the saved download when the checksum is the same. It doesn't wait for a quiet moment, because nothing can start from such an image. If the image before was built for the plugin that runs now, it returns to that one without building. It never runs under terms the owner hasn't accepted. The server repairs at start-up and after every change of a plugin (`mending.rs`), and an update waits for the result. A repair that fails is tried again after 15 minutes, not a day.
- **Rollback.** It swaps the current and previous images after checking the previous one the same way. The image it ran is kept, so the owner can switch back.
- **What the owner sees.** Each harness in `GET /api/v2/admin/agent-runtime` carries `image` and `previous`: the digest, version, recipe revision and program SHA-256, and whether the image still matches. **AI and X-Ray** shows "Claude image · 2.3.0 · recipe 8c2e41f0 · sha256:4f1c9a07d2e8" under **Sandbox details and activity**. When a previous image is kept, the program's own sheet offers to go back to it. That calls `POST /api/v2/admin/agent-runtime/{program}/rollback`. That route answers 409 `rollback_unavailable` with the reason when there is nothing usable to go back to, and it never runs at the same time as an update.

### Update schedule

`ImageUpdates` runs the checks for the server ([#154](https://github.com/StevenBuglione/wordperch/issues/154)).

- **Daily, only when idle.** By default each program is checked once a day. The check builds a missing image, but it replaces a working one only when the admin asked or [automatic updates](plugin-marketplace.md#automatic-updates) are on. A check builds the image only if the recipe changed, then verifies and qualifies it. While any agent container of that program is running, the check waits and tries again 15 minutes later, so an image is never replaced under a reader's request.
- **Manual.** Set `WORDPERCH_AGENT_UPDATES=manual`, and checks run only when the owner asks with `POST /api/v2/admin/agent-runtime/{program}/update`. That request also waits for idle.
- **What the owner sees.** The last check of each program is shown: `updated`, `unchanged`, `failed` with its reasons, or `waiting_for_idle`. A failed check keeps the working image. While a check runs, the harness also carries `installing`: its phase (`waiting`, `downloading`, `building` or `checking`), with the bytes received and, while the program file itself downloads, the total. It is kept in memory and is gone once the check ends. Withdrawing the download approval stops a running download, removes the partial file and records no failure. Settings → AI and X-Ray shows the schedule and any failed or waiting check, read-only on TV.
- **Qualification hook.** Claude's qualification checks that the image reports the recipe's version, and that Claude reports signed out in an empty volume. Its `checks` list holds the rest of the qualification: a synthetic Explain, the canary files and a refused tool. Those need a signed-in reader, so they run on a candidate before its recipe is published, against a stand-in for the vendor ([qualification](agent-recipes.md#qualifying-a-new-version)).
- **Claude's source.** Downloading Anthropic's releases waits for the owner's approval, and their signatures aren't checked: the recipe carries the published SHA-256. Until then Claude's image comes only from the installation named by `WORDPERCH_CLAUDE_PROGRAM` (see *On the server*). Without it, each check fails with "Automatic downloads of this program aren't turned on yet". A refused installation fails with Claude's refusal, such as a wrapper script or a build that is not one of Anthropic's. Nothing is downloaded or built, and the working image, if any, stays.

## Verified on the workstation, December 14, 2026

Docker was still an engine then. The [Podman service](#verified-on-linux-december-21-2026) section has the current checks.

On December 14, 2026 the live checks ran on rootless Podman and rootless Docker, using the local `alpine:3.22` image and synthetic text. No image was downloaded. Inside the agent container, on both engines:

- the user was `1000:1000`;
- `CapEff` and `CapPrm` were zero;
- `NoNewPrivs` was 1 and `Seccomp` was 2 (filter);
- writing to the root filesystem failed and writing to `/work` worked;
- `pids.max` and `memory.max` matched the request;
- there was no default route with no network or on the internal network;
- no engine socket was present;
- standard input reached the program.

Two synthetic readers each saw only their own `/profile`, owned by `1000` with mode `700`. A note written by one survived to that reader's next run and was absent from the other's. `destroy` stopped a running container and it was gone from the engine. After the run, neither engine had any `wp-agent` container, volume or network left.

The live checks also cover the proxy, volume import and image builds. The proxy check used a proxy built from the current source with the local Go. Through it, `example.com:443` was let through, while `github.com:443` and `example.com:80` got 403. A direct connection from the internal network was refused. The log held exactly those three decisions. Every logged decision carried its time and provider. With open web access on beside `example.com`, both `example.com:443` and `example.org:443` connected, logged as `allowlist` and `open`, and `example.org:80` still got 403. An agent that held a tunnel open was then destroyed, and the proxy closed the upstream connection at once. An imported volume belonged to `1000` with its modes kept, and an image built from scratch carried its labels.

Readers' Claude on the server's path (#175) ran on both engines the same day. It used the stand-in Claude (`tools/dev/opencode/claudestub`), the launcher, the volume helper and the proxy, each built from the current source with the local Go. The stand-in's recipe image was built, qualified and verified, and its runs went through the server's Claude provider. The synthetic tasks ran in order: status, Explain signed out, a wrong and a good sign-in code, status, Explain, a cancelled Explain, a second reader, and sign-out. They gave the same results, and the same run log, as on the in-memory engine. On the read-only sign-in, also on both engines:

- a rotated sign-in was written back, and the next run saw it;
- a malformed sign-in, and another account's, were refused, and the volume kept its sign-in;
- of two runs that refreshed the same sign-in at once, one was saved and the other dropped;
- a run's write to `/profile` failed, because the volume was read-only.

No Claude container was left after the run. A volume the helper prepared stayed writable for an image with its own root-owned `/profile`, and a read-only mount refused every write. Before these fixes, Docker gave the empty volume back to root, and a sign-in that waited for its code never received it.

A synthetic recipe image was then built, verified, updated and rolled back on both engines (#177). Its base was the engines' own `alpine:3.22`, pinned by digest and approved for that test only. The run went as follows:
- The same recipe without the approval built nothing.
- The image passed its smoke test, was handed out by `verified` and ran.
- A candidate that failed its check left the working image in place and was removed.
- A second update kept the first image as the previous one.
- Both images reported matching records.
- Rollback returned to the first image, which ran again.
- No image was left behind.

The supervised proxy was checked the same way (#176). It was killed from outside WordPerch, and the next health check started a new container and counted one restart. Through the new proxy, `example.com:443` connected and `github.com:443` got 403. That refusal appeared in the owner's state.

On the same day, the Claude lab's `--check` passed on both engines without an account. Its probe ran in Claude's exact container as `1000`, with these results:

- No host path was visible, out of 23.
- The root filesystem was read-only and `/work` was empty.
- The probe was the only process.
- Direct connections were refused.
- Through the proxy, `api.anthropic.com:443` and `claude.ai:443` connected, while `example.com:443`, `github.com:443` and `api.anthropic.com:80` got 403.

Claude then reported `SIGNED_OUT` in a new empty volume. One `--status` on rootless Podman moved the kept lab sign-in into its volume and reported `PLAN` with no new sign-in. No plan request was made.

## Owner status

The server answers `GET /api/v2/admin/agent-runtime` for the owner only. It asks the Podman service at most every 10 seconds.

The owner's **AI and X-Ray** page starts with **AI programs**, one row for each of Claude, ChatGPT and OpenRouter, plus any from plugins. Each row says one thing: Installed with its version, Update available, Not installed, Waiting to start, Downloading with the percentage and size, Building, Checking it works, Couldn't install with the reason, or Needs Podman. **Install** shows the vendor's terms first, and **Cancel** stops an install. The page asks the server every second while something installs and every 20 seconds otherwise. Selecting a row opens its details, where the owner can go back to the previous version or turn the program off. If Podman isn't ready, the reason is above the list, as is "AI programs now run only in Podman. Readers who signed in to one before need to sign in again", until someone signs in.

**Sandbox details and activity** opens the rest: Podman's version, with "Rootless" on Linux or "Virtual machine" on macOS, the images, the recipe registry and the recent runs.

With an engine, it also has a **Network access** block, from the response's `egress` list:
- **One row per provider's proxy:** "Running · 48 allowed, 3 refused", "Starts when first needed", "Restarting" or "Not running".
- **One sentence** when the server restarted a proxy ("Your server restarted the Claude proxy once. Last time: the proxy stopped.") or cannot start it.
- **The last refusals,** newest first across every proxy, at most six: the site, the program and the reason in words, such as "Not a site this program may use" or "Points into your own network".

Readers and TVs do not see this block.

## macOS

[#179](https://github.com/StevenBuglione/wordperch/issues/179). On macOS Podman runs its containers in a Linux virtual machine that belongs to the signed-in user, who starts it with `podman machine start`. Detection marks it `virtualMachine`. It may run as root inside its own machine, and that is not root on the host, so it is accepted. WordPerch doesn't manage the machine yet (#307). The machine can reach only what the engine shares from the host, and that is the user's own files. Every container setting in the sandbox still applies inside the machine.

| System | Places, in order of preference | Ownership |
| --- | --- | --- |
| macOS | Podman 5 machine at `$TMPDIR/podman/podman-machine-default-api.sock`, then Podman 4 machine under `~/.local/share/containers/podman/machine` (`podman.sock`, `applehv/podman.sock`, `qemu/podman.sock`) | The socket must belong to the server's user. Without `/proc`, the user id is read from a new temporary file. |

The server runs on Linux and macOS. Windows engines, which listen on named pipes, aren't supported.

### Verified on a Mac, before Docker was removed

These checks used Docker Desktop, which is no longer an engine. The Podman machine hasn't been checked on a Mac yet.

On December 14, 2026, the checks ran on an M1 Mac mini with 16 GB, macOS 26.4 (25E246), with Docker Desktop 4.67.0.

**Stopped engine.** At first Docker Desktop's engine was not running, but its socket file was still at `~/.docker/run/docker.sock`, owned by the user.
- Detection on the Mac's own folders found that socket and got no answer. It reported "Docker or Podman is installed but not running on your server. Start it, then check again" and started nothing.
- The detection tests passed on the Mac, including refusing to start anything without an engine and finding the user id without `/proc`.

**Running engine.** Docker Desktop was then started: engine 29.3.1, API 1.54, `linux/arm64`, kernel 6.12.76-linuxkit, cgroup v2. It reports seccomp and cgroupns, and not rootless.
- Detection on the Mac's own folders reported Docker, version 29.3.1, `virtualMachine`, with no rootful warning and no consent asked.
- The live sandbox checks passed against `~/.docker/run/docker.sock` with `arm64` `alpine:3.22` and synthetic text only. Inside the agent container:
  - the user was `1000:1000`;
  - `CapEff` and `CapPrm` were zero, `NoNewPrivs` was 1 and `Seccomp` was 2;
  - the root filesystem was read-only and `/work` was writable;
  - `pids.max` and `memory.max` matched the request;
  - there was no default route, either with no network or on the internal network;
  - no engine socket was present, and standard input arrived.
- Two synthetic readers each saw only their own `/profile`.
- `destroy` stopped and removed a running agent.
- An imported volume belonged to `1000`, and an image built from scratch carried its labels.
- Afterwards no `wp-agent` container, volume or network was left.

The three egress-proxy checks were skipped: the Mac has no proxy build, and no internet of its own for the allowed host.

How it ran:
- The Mac's Docker Desktop cannot reach the internet. So the `arm64` `alpine:3.22` image (`sha256:08875776…`) was fetched on the workstation into a separate archive and loaded on the Mac with `docker load`.
- Docker Desktop's earlier instance had hung, so it was quit and started fresh. It was stopped again after the checks. The image stays on the Mac.


On December 14, 2026 the Claude lab's `--images` passed on rootless Podman and rootless Docker without an account. The lab's smoke test covers only what needs no plan: Claude's own `--version`, and a signed-out status in an empty volume. On each engine:

- The recipe image was built from the installed, verified program, and it carried the harness, version and digest labels.
- A candidate with a deliberately failed check left the working image in place and was removed.
- A program that did not match the recipe was never built.
- A second passing update kept the first image for rollback.
- Rollback returned to the first image, and Claude ran from it.

No lab image was left behind.

## Verification

The runtime's tests use a fake engine that replays recorded engine transcripts (`tests/fixtures`) on Podman's API:

```sh
tools/dev/cargo nextest run -p wordperch-agents -p wordperch-testkit
```

They cover the sandbox gate and read-back, reader volumes, image builds, the egress proxy and its supervision. [`tests/integration/agent_engine.py`](../../../tests/integration/agent_engine.py) runs the live checks on the Podman programs you name. Tests never find a real engine on their own.

## Next slices

1. Done: Claude on the runtime ([#175](https://github.com/StevenBuglione/wordperch/issues/175)), on the server from its verified image behind its proxy, with its last runs in Admin (see *On the server*).
2. Done: the egress proxy container ([#176](https://github.com/StevenBuglione/wordperch/issues/176)). It ships with the server (#154), and the server supervises one per provider and shows its state and refusals to the owner (see *Proxy supervision*). Turning its log into task receipts comes with #155.
3. Done: recipe images with verification, update and rollback ([#177](https://github.com/StevenBuglione/wordperch/issues/177)). Images are checked against their build record before use, bases must be approved, and the owner sees each image and can roll back. The daily, idle-only schedule, the owner's manual update and the qualification hook are in the server (#154). The vendor download is built and off until the owner approves a vendor, and the Explain, canary, tool-refusal and sign-in checks run on candidates ([recipes](agent-recipes.md), #307).
4. Done: the owner's status for the engine and each harness ([#178](https://github.com/StevenBuglione/wordperch/issues/178), see *Owner status*). Recipe images and Claude's lab image carry the two harness labels.
5. Podman only, with a private service on Linux: done (#307). [Signed recipes and program downloads](agent-recipes.md): done, with the registry, key and vendor approvals left to the owner. Next there: a managed machine on macOS, and Windows.
6. Move the OpenCode lab launcher onto the runtime.
