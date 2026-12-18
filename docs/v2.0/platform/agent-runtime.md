# Agent runtime

**Implementation record · December 14, 2026 · [#154](https://github.com/StevenBuglione/wordperch/issues/154).** The [core boundary](core-boundary.md) puts sandbox enforcement in core. Agent programs such as Claude Code, Codex, Antigravity and OpenCode run only in containers that core starts. This record covers the server-side runtime that finds the engine, shapes every container, refuses anything weaker and checks the engine kept the shape. It also covers the egress proxy container and Claude, the first program to run on the runtime ([#175](https://github.com/StevenBuglione/wordperch/issues/175)). The code is in `shared/intelligence/src/main/kotlin/wordperch/intelligence/sandbox`.

## What it does

| Part | Behaviour |
| --- | --- |
| Engine API client (`EngineApi.kt`) | Speaks the Docker Engine API over the engine's Unix socket. Rootless and rootful Docker and Podman all serve it. WordPerch never runs the engine's command-line program and never pulls an image. |
| Engine detection (`Engines.kt`) | Looks only at the standard places for the server's operating system (`EngineDiscovery.standard`). On Linux the order of preference is rootless Podman, rootless Docker, then rootful Podman and Docker. A rootless socket must belong to the server's user, and the engine must report that it runs rootless. Podman's compatible `/info` can omit that, so Podman's own API is asked. A rootful engine is refused unless the owner allows it, and then it always carries a warning that its socket is root-equivalent. macOS and Windows are described [below](#macos-and-windows). With no engine, the status is "Needs Docker or Podman on your server". If an engine's socket is there but nothing answers, it is "Docker or Podman is installed but not running on your server. Start it, then check again". |
| Sandbox shape and gate (`Sandbox.kt`) | Builds the create request for three roles: agent, volume preparation and egress proxy. The gate refuses any request that is missing or weakens a setting before the container exists. |
| Read-back | After the engine creates the container, its inspection must show every setting. A failed check removes the container unstarted. Podman's compatible API lists dropped capabilities by name rather than `ALL`, so for Podman the runtime reads the bounding and effective capability sets from Podman's own API. |
| Runtime manager (`AgentRuntime.kt`) | Resolves local images, makes per-reader volumes, creates the internal and egress networks, and starts attached containers. It also sweeps leftover containers at startup. Nothing starts without an engine, and there is no host-process fallback. An attached container's input and output run at the same time over the engine socket, so a program that waits for its input before it prints anything, such as Claude's sign-in, still gets it (#175). |
| Local images (`AgentRuntime.buildImage`, `Tar.kt`) | Builds an image `FROM scratch` through the engine's `/build`, from files WordPerch hands it in a tar archive, with `pull=0`. Nothing is pulled. The tag must be under `localhost/`. |
| Volume import (`AgentRuntime.importVolume`) | Fills a new reader volume from a tar archive. Unpacking runs inside an agent container, as the agent's user, with no network. A failed import removes the volume. |
| Egress proxy (`Egress.kt`) | Starts the proxy as its own container and logs every request (see [Egress proxy](#egress-proxy)). |
| Status (`RuntimeStatus.kt`, [#178](https://github.com/StevenBuglione/wordperch/issues/178)) | Read-only. Reports the engine (kind, version, rootless), the rootful warning, and for each harness whether its recipe's version is installed. It only lists images that carry the `dev.wordperch.harness` label, and reads their `dev.wordperch.harness.version` label. It never creates, pulls or starts anything. The report names no socket path, image id or account. |
| Process adapter (`ContainerProcess.kt`) | Presents a started container as a `java.lang.Process`: standard input in, the engine's multiplexed output split back into standard output and standard error, and the exit code. The container is removed when it stops. `destroy` kills and removes it. Output is held in bounded pipes, so a stalled reader holds the container back instead of filling the server's memory. |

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

### Networks

- `wp-agent-<provider>-int` is created as an internal network. An agent on it has no route out.
- `wp-agent-<provider>-out` is the egress network. Only the proxy joins it.

An existing network with the wrong isolation is refused rather than reused.

### Egress proxy

`startEgress` runs the proxy from `tools/dev/opencode/egress` in a proxy-role container as `65534:65534`. The proxy starts on the provider's egress network and then joins its internal network. Before an agent starts, the runtime checks that the proxy is attached to exactly those two networks and reads its internal IPv4 address. Agents on the internal network get `HTTPS_PROXY=http://<address>:3128`.

An `EgressPolicy` holds the recipe's hosts and the owner's open-web choice:

- **Hosts.** A host is named exactly, or as `*.example.com`, which covers subdomains only.
- **Open web.** Off unless the owner turns it on for agent tasks. When on, it sits beside the recipe's hosts and admits any other public host name.

In both cases the proxy accepts only `CONNECT` to port 443 of a host whose every address is public. Anything else gets 403. Each request is a JSON line on the proxy's output: the time, the host, the port, the decision, the reason and, for an admitted request, its mode. The mode is `allowlist` for a recipe host and `open` for the open web. A matching `close` line gives the byte counts and the duration. The runtime collects these as `EgressEvent`s and adds the provider. The proxy never sees request content, headers or credentials, and it never terminates TLS.

When either side of a tunnel ends, the proxy closes both at once. A cancelled or killed agent never leaves an upstream stream running ([#159](https://github.com/StevenBuglione/wordperch/issues/159)).

`buildEgressImage` builds the proxy image `FROM scratch` from a static build of the proxy, tagged and labelled with the binary's SHA-256. Nothing is pulled.

The proxy ships with the server ([#154](https://github.com/StevenBuglione/wordperch/issues/154)). Nix builds it with the other Go helpers (`agentHelpers` in `flake.nix`) as static `linux/amd64` and `linux/arm64` binaries, with nothing downloaded, and `nix build .#wordperch-server` puts them in `libexec/wordperch/agent` beside the server (`crates/wordperch-agents/src/helpers.rs`; `WORDPERCH_AGENT_HELPERS` names another folder). The server picks the build that matches the engine's architecture: on macOS and Windows, that is the architecture of the engine's Linux VM. A server without the helpers has no proxy, and agent programs then refuse to start. Until M10, the Kotlin server's `:services:server:egressJar` built the same programs into `lib/wordperch-egress-*.jar`.

### Proxy supervision

`EgressSupervisor.kt` keeps one proxy per provider running for as long as the server runs ([#176](https://github.com/StevenBuglione/wordperch/issues/176)). The server's `AgentEgress` (`services/server/.../providers/AgentEgress.kt`) creates it when it finds a rootless engine, and closes every proxy when the server stops.

- **Start.** A provider's proxy starts the first time one of its agents asks for `url(provider)`. Nothing runs for a provider that no task has used.
- **Allow-list.** `EgressPlans` builds each provider's policy from its declaration ([#101](https://github.com/StevenBuglione/wordperch/issues/101)): the recipe's `egress` hosts, then the `network:` hosts granted to hooks of the same plugin ([#108](https://github.com/StevenBuglione/wordperch/issues/108)). Hosts that are not valid names are dropped. One plugin's hooks never widen another provider's proxy. WordPerch's built-in Claude and Codex declare no hooks, and plugins cannot yet declare agent programs, so today each proxy admits its recipe's hosts only. A provider without an agent recipe gets no proxy. Open web access is off unless `WORDPERCH_AGENT_OPEN_WEB=on`; any other value stops the server at startup. When a policy changes, the next request replaces the proxy, which does not count as a restart.
- **Health.** Every 30 seconds, and before each request for its address, the server checks that the proxy's output is still open, that the engine still reports the container, and that it sits on exactly its two networks at the address agents were given. A proxy that fails a check is removed and started again, and the restart is counted with its reason: *The proxy stopped*, *The proxy left its networks*, *The proxy's address changed* or *The container engine did not answer*.
- **Backoff.** When a start fails, the scheduled check waits 1, 2, 4 … up to 300 seconds before the next try. An agent that asks for the proxy tries at once, and is refused if the start fails.
- **What it keeps.** Counts of admitted and refused requests and the last 20 refusals, each with its time, method, host, port and reason. The proxy's own log keeps its last 1,000 lines in memory. Neither holds request content, headers or credentials, which the proxy never sees.

## Claude on the runtime

Claude runs only through `ClaudeContainers` ([#175](https://github.com/StevenBuglione/wordperch/issues/175)). The old command-line sandbox, its bind mounts and its host-side relay are gone.

- **Image.** `ClaudeImage.build` makes `localhost/wordperch-claude:<version>-<digest>` from scratch. It holds the verified binary at `/opt/claude/claude`, the glibc loader and libraries, the trust store and a `claude` user (`1000`, home `/tmp`). The image carries the binary's SHA-256 as a label. Before every run, `ClaudeContainers` checks that label against the verified install. An image name instead of a local image ID is refused.
- **Sign-in.** Each reader's sign-in lives in their own volume at `/profile` (`CLAUDE_CONFIG_DIR`). A disconnect removes the volume only after Claude reports that it is signed out.
- **Network.** Claude joins only `wp-agent-claude-int`. The way out is the proxy, which admits `anthropic.com`, `claude.ai` and `claude.com` and their subdomains.
- **Limits.** Each run is a new agent container, with 2 GiB of memory and 256 processes.

### On the server

The server runs readers' Claude through `AgentClaude` ([#175](https://github.com/StevenBuglione/wordperch/issues/175)). It is the only way the server starts Claude:

- **Verified image.** Every request asks `AgentImages.verified("claude")` for the current recipe image. The image must still be on the engine under its recorded ID and labels (#177). The run then starts the program version and SHA-256 recorded at build time, and `ClaudeContainers` checks the image's own label against that SHA-256.
- **Proxy.** Each run's `HTTPS_PROXY` is the supervised proxy's address, `AgentEgress.url("claude")` (#176). It admits the hosts Claude's recipe declares, the same ones as before.
- **Volumes.** Each reader has one volume, named with a key kept in the state folder (`agent-volume.key`, owner-only) so a restart finds the same volumes. A new volume is prepared by the volume helper, `tools/dev/opencode/prepare`. It ships with the server beside the proxy and is built into a `FROM scratch` image at `/bin/sh`. It is not a shell: it runs only the sandbox's fixed ownership step and refuses anything else, so preparing a volume needs no downloaded image.
- **Read-only sign-ins.** Only Claude's own sign-in and sign-out mount the reader's volume writable. Every other run (status, Explain) mounts it read-only. Claude starts through `/opt/claude/launch`, WordPerch's launcher (`tools/dev/opencode/claudelaunch`), which ships with the server and is added to Claude's image beside the unmodified program. The launcher copies the volume into the container's own temporary space and runs Claude on that copy, which goes away with the container. If Claude refreshed its sign-in, the launcher reports the new `.credentials.json` to the server once Claude has ended. It sends one line on standard error, marked with a nonce that only the server knows, and the server removes that line before anything reads Claude's output.
- **Write-back.** The server accepts only that file, and only in the shape Claude keeps (`claudeAiOauth` with an access token, a refresh token and an expiry, and nothing else). The account recorded in the run's copy must be the account recorded in the volume. It then runs `launch store <sha256>` in a short container with the volume writable and no network. That step replaces the file atomically, under a lock, only if the volume still holds the file the run started from. When two runs refresh the same sign-in at once, one is saved and the other is dropped, so an older token never replaces a newer one. A refused or dropped file leaves the volume as it was. Nothing else in the copy is kept. The file is never logged, printed or recorded. Recent runs show only "Sign-in refresh · Saved" with its time, or why it wasn't saved. An image without the launcher can't keep sign-ins read-only, so it is refused until it is rebuilt.
- **Volumes stay the server's.** Docker copies an image's folder, with its owner, into an empty volume mounted over it. That undid the volume helper's preparation for Claude's image, which has its own `/profile`. Every reader volume is now mounted with `NoCopy`, and the sandbox gate refuses a mount without it. It also checks after creation that a volume asked for read-only is read-only.
- **Refused, never moved.** Without a rootless engine, a verified image, the proxy or the volume helper, each request is refused with the reason, and the reader sees `claude_unavailable`. Nothing falls back to another program or to a host process.
- **Turned on by the operator.** `WORDPERCH_AI_PROVIDERS=claude` lists Claude for readers' sign-in (#101) and their study choices (#191), as `account:claude` on Haiku with an `allowance` charge. The route is listed even when Claude can't run, and then refuses every request with the reason.
- **Image source.** Until the vendor download is approved, Claude's image is built only from an installation the owner chose: `WORDPERCH_CLAUDE_PROGRAM` (one of Anthropic's published builds, unwrapped and unpatched), `WORDPERCH_CLAUDE_GLIBC` (the folder with the loader and C libraries) and, optionally, `WORDPERCH_CLAUDE_TRUST_STORE`. Nothing is downloaded. The plan is marked unmanaged, so the owner updates the program. The image is built and qualified on the next check, or when the owner selects **Update**.
- **Last runs.** `AgentRuns` keeps each program's last 20 runs in memory: what each was for (`status`, `sign_in`, `sign_out`, `explain`, or `credentials` for a sign-in written back), when it started, how long it ran and how it ended (`completed`, `failed`, `stopped`, `refused`, or `discarded` for a refreshed sign-in that lost to a newer one), with the reason. No run names a reader or keeps what Claude printed. `GET /api/v2/admin/agent-runtime` carries them as each harness's `runs`. **AI and X-Ray** shows the newest six under **Recent runs**, for example "Claude · Explain · 7 minutes ago · Finished in 6 s" or "Claude · Sign-in · Refused: The proxy stopped".

The developer [Claude lab](https://github.com/StevenBuglione/wordperch/blob/337dcb69a751f28594397e3bdcaa7b81f43d4de7/tools/dev/claude_reader_lab.py) runs the same code. It builds the Claude image, the proxy image and a probe image from local files, and compiles the proxy and probe with the local Go. Its first run moves a copy of the kept lab sign-in from the old host folder into the lab reader's volume. It leaves the folder as it was.

## Recipe images

`RecipeImages` builds, verifies, updates and rolls back each agent program's image ([#177](https://github.com/StevenBuglione/wordperch/issues/177)).

- **Recipe.** The server turns a provider's `HarnessRecipe` into an `ImageRecipe` (`imageRecipe()`): the program, its version, the vendor's published SHA-256 and a revision. The revision is a digest of the whole recipe, so any change to it gives a new tag, `localhost/wordperch-<program>:<version>-<revision>`. A recipe that publishes only a signature is refused until WordPerch can check signatures.
- **Source.** A `ProgramSource` supplies the program's bytes. `LocalProgram` reads a program already installed on the server, such as the one Anthropic's installer placed. The vendor download is another source. None ships yet, because it needs the owner's approval. Whatever the source, the bytes must match the recipe's SHA-256, or nothing is built. The program is never modified.
- **Build.** The image is built locally `FROM scratch`, or from an approved base pinned by digest that is already on the engine. Nothing is pulled. A recipe may name only a base on the approved list (`AgentImages.APPROVED_BASES`). WordPerch approves none yet, so every image is built from scratch, and a recipe that names a base fails its update with "The recipe's base image is not on the approved list". The program's layout supplies the files around it: `ClaudeImage.layout` for Claude. Every image carries `dev.wordperch.harness`, `dev.wordperch.harness.version`, the recipe revision and the program's SHA-256, so the owner's status (#178) sees it.
- **Update.** A candidate replaces the working image only after it passes the qualification smoke test that the caller supplies: a synthetic Explain, the canary files, a refused tool and the sign-in status. If it fails, the candidate is removed, the working image stays, and the reasons are returned for the owner. The removal retries for up to 10 seconds, because the container the smoke test ran in can hold the image for a moment after it stops. After a passing update, the image before is kept for rollback, and older images of the program are removed.
- **Ledger.** `FileImageLedger` records each program's current and previous image in one private file, replaced atomically. Each image is recorded by its content-addressed ID, together with the program, version, recipe revision and program SHA-256 it was built from. Entries written before these records existed are checked by their program label alone.
- **Verified before use.** `verified(program)` hands out the current image only if two things hold. First, the engine still has that exact ID: an image is looked up by its ID, so a rebuilt or retagged image cannot stand in for it. Second, its labels still match the record. Otherwise it refuses with the reason, and `current` returns nothing. Agent launchers start from `verified`.
- **Rollback.** It swaps the current and previous images after checking the previous one the same way. The image it ran is kept, so the owner can switch back.
- **What the owner sees.** Each harness in `GET /api/v2/admin/agent-runtime` carries `image` and `previous`: the digest, version, recipe revision and program SHA-256, and whether the image still matches. **AI and X-Ray** shows "Claude image · 2.3.0 · recipe 8c2e41f0 · sha256:4f1c9a07d2e8" and, when one is kept, "Kept for rollback" with a **Roll back** button. The button calls `POST /api/v2/admin/agent-runtime/{program}/rollback`. That route answers 409 `rollback_unavailable` with the reason when there is nothing usable to go back to, and it never runs at the same time as an update.

### Update schedule

`ImageUpdates` runs the checks for the server ([#154](https://github.com/StevenBuglione/wordperch/issues/154)).

- **Daily, only when idle.** By default each program is checked once a day. A check builds the image only if the recipe changed, then verifies and qualifies it. While any agent container of that program is running, the check waits and tries again 15 minutes later, so an image is never replaced under a reader's request.
- **Manual.** Set `WORDPERCH_AGENT_UPDATES=manual`, and checks run only when the owner asks with `POST /api/v2/admin/agent-runtime/{program}/update`. That request also waits for idle.
- **What the owner sees.** The last check of each program is shown: `updated`, `unchanged`, `failed` with its reasons, or `waiting_for_idle`. A failed check keeps the working image. Settings → AI and X-Ray shows the schedule and any failed or waiting check, read-only on TV.
- **Qualification hook.** `claudeQualification` checks that the image reports the recipe's version, and that Claude reports signed out in an empty volume. Its `checks` list holds the rest of the qualification: a synthetic Explain, the canary files and a refused tool. Those need a signed-in reader, so they are supplied by the caller.
- **Claude's source.** Downloading Anthropic's releases, and checking their signatures, wait for the owner's approval. Until then Claude's image comes only from the installation named by `WORDPERCH_CLAUDE_PROGRAM` (see *On the server*). Without it, each check fails with "Automatic downloads of this program aren't turned on yet". A refused installation fails with Claude's refusal, such as a wrapper script or a build that is not one of Anthropic's. Nothing is downloaded or built, and the working image, if any, stays.

## Verified on this workstation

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

Readers' Claude on the server's path (#175) ran on both engines the same day. It used the stand-in Claude (`tools/dev/opencode/claudestub`), the launcher, the volume helper and the proxy, each built from the current source with the local Go. The stand-in's recipe image was built, qualified and verified, and its runs went through `AgentClaude` and `ClaudeReaders`. The synthetic tasks ran in order: status, Explain signed out, a wrong and a good sign-in code, status, Explain, a cancelled Explain, a second reader, and sign-out. They gave the same results, and the same run log, as on the in-memory engine. On the read-only sign-in, also on both engines:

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

The server answers `GET /api/v2/admin/agent-runtime` for the owner only. It looks for an engine at the standard sockets, at most every 10 seconds. A rootful engine is reported with its warning; whether agents may use it stays the runtime's decision.

The owner's **AI and X-Ray** page in the browser starts with an **Agent programs** block:
- **Containers:** "Podman (rootless)", "Docker (rootless)", "Docker (rootful)" (or Podman), "Docker Desktop (virtual machine)" or "Podman (virtual machine)" on macOS and Windows, or "Not available". An engine in the user's own virtual machine never shows the rootful warning.
- **The rootful warning**, in plain words, when it applies.
- **One row per harness:** Ready, Update available, Not installed, or Needs Docker or Podman.
- **When no harness can run,** one sentence: tasks that use tools need Docker or Podman (or an installed program), and everything else still works.

With an engine, a **Network access** block follows, from the response's `egress` list:
- **One row per provider's proxy:** "Running · 48 allowed, 3 refused", "Starts when first needed", "Restarting" or "Not running".
- **One sentence** when the server restarted a proxy ("Your server restarted the Claude proxy once. Last time: the proxy stopped.") or cannot start it.
- **The last refusals,** newest first across every proxy, at most six: the site, the program and the reason in words, such as "Not a site this program may use" or "Points into your own network".

The Playground scenes `admin-containers-ready`, `admin-containers-rootful`, `admin-containers-vm` and `admin-containers-unavailable` render the four states. The ready scene shows a running proxy with a restart and three refusals, and the rootful scene a proxy that cannot start. Readers and TVs do not see this block.

## macOS and Windows

[#179](https://github.com/StevenBuglione/wordperch/issues/179). On both systems the engine runs its containers in a Linux virtual machine that belongs to the signed-in user. Detection marks such an engine `virtualMachine`. It may run as root inside its own machine (Docker Desktop does), and that is not root on the host. So it is accepted without the rootful consent and warning. The machine can reach only what the engine shares from the host, and that is the user's own files. Every container setting in the sandbox still applies inside the machine.

| System | Places, in order of preference | Ownership |
| --- | --- | --- |
| macOS | Podman 5 machine at `$TMPDIR/podman/podman-machine-default-api.sock`, then Podman 4 machine under `~/.local/share/containers/podman/machine` (`podman.sock`, `applehv/podman.sock`, `qemu/podman.sock`), then Docker Desktop at `~/.docker/run/docker.sock` | The socket must belong to the server's user. The shared `/var/run/docker.sock` is only a link to some user's socket, so it is not a candidate. Without `/proc`, the user id is read from a new temporary file. |
| Windows | Named pipes `\\.\pipe\podman-machine-default`, `\\.\pipe\dockerDesktopLinuxEngine`, `\\.\pipe\docker_engine` | A pipe has no owner to compare. Its access list admits only its owner (and, for Docker Desktop, the `docker-users` group), so a refused connection is skipped. Podman can answer on `docker_engine`. The engine's own version report then names it Podman, so its capabilities are read from Podman's API. |

`NamedPipeTransport.kt` speaks the same HTTP/1.1 as the Unix socket, one request per connection. It opens the pipe for overlapped I/O, so reading a container's output never blocks writing its input. Standard input ends with a zero-length message, which is how the engines' pipe servers read a closed write side. **This transport has not run on Windows.** It is tested only with an in-memory pipe. Before Windows is supported, the live checks must pass there, including the end of standard input.

### Verified on a Mac

On December 14, 2026, the checks ran on an M1 Mac mini with 16 GB, macOS 26.4 (25E246) and Temurin 25.0.4, with Docker Desktop 4.67.0.

**Stopped engine.** At first Docker Desktop's engine was not running, but its socket file was still at `~/.docker/run/docker.sock`, owned by the user.
- Detection on the Mac's own folders found that socket and got no answer. It reported "Docker or Podman is installed but not running on your server. Start it, then check again" and started nothing.
- The detection and pipe tests passed on the Mac's Java: 14 tests, including refusing to start anything without an engine and finding the user id without `/proc`.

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
- The Mac's Gradle cache lacks two library jars, and `--offline` refused to fetch them. So the test classes and jars were built on the workstation, and JUnit ran on the Mac directly.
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

The Gradle checks below ran on the Kotlin runtime, archived with the Kotlin server at `337dcb69`. The Rust runtime (`crates/wordperch-agents`) is tested against a fake engine with `tools/dev/cargo nextest run -p wordperch-agents`; its live engine checks, and `tools/dev/claude_reader_lab.py` used below, were archived with the Kotlin server and need porting to Rust before the next live run.

```sh
# Unit tests use an engine in memory. The live checks run only when the sockets are named, because tests cannot find them.
tools/dev/gradlew :shared:intelligence:test --tests 'wordperch.intelligence.sandbox.*' \
  -Pwordperch.test.engines=/run/user/$(id -u)/podman/podman.sock,/run/user/$(id -u)/docker.sock
```

The live checks need `alpine:3.22` already present on each engine. For the proxy checks, build the proxy with the local Go and name it. Without that, only the first proxy check runs, on the lab's `localhost/wordperch-egress:r3` image where it exists.

```sh
(cd tools/dev/opencode && CGO_ENABLED=0 GOPROXY=off GOFLAGS='-trimpath -buildvcs=false' go build -o /tmp/egress ./egress)
tools/dev/gradlew :shared:intelligence:test --tests 'wordperch.intelligence.sandbox.*' \
  -Pwordperch.test.engines=/run/user/$(id -u)/podman/podman.sock,/run/user/$(id -u)/docker.sock -Pwordperch.test.egress=/tmp/egress
```

```sh
tools/dev/claude_reader_lab.py --check                              # Podman, no account
WORDPERCH_CLAUDE_ENGINE=docker tools/dev/claude_reader_lab.py --check
tools/dev/claude_reader_lab.py --images                             # recipe image, failed update, rollback; no account
```

Detection on this computer's own standard places, with no socket named, runs when you say what to expect: `ready`, `none` or `not-running`. Only this check sees the real home and temporary folder.

```sh
tools/dev/gradlew :shared:intelligence:test --tests 'wordperch.intelligence.sandbox.LiveDetectionTest' -Pwordperch.test.detect=ready
# On a Mac with Docker Desktop running and arm64 alpine:3.22 loaded:
./gradlew :shared:intelligence:test --tests 'wordperch.intelligence.sandbox.Live*' \
  -Pwordperch.test.detect=ready -Pwordperch.test.engines=$HOME/.docker/run/docker.sock
```

## Next slices

1. Done: Claude on the runtime ([#175](https://github.com/StevenBuglione/wordperch/issues/175)), on the server from its verified image behind its proxy, with its last runs in Admin (see *On the server*).
2. Done: the egress proxy container ([#176](https://github.com/StevenBuglione/wordperch/issues/176)). It ships with the server (#154), and the server supervises one per provider and shows its state and refusals to the owner (see *Proxy supervision*). Turning its log into task receipts comes with #155.
3. Done: recipe images with verification, update and rollback ([#177](https://github.com/StevenBuglione/wordperch/issues/177)). Images are checked against their build record before use, bases must be approved, and the owner sees each image and can roll back. The daily, idle-only schedule, the owner's manual update and the qualification hook are in the server (#154). Still to do: the vendor download source and signature checks (they need the owner's approval), and the Explain, canary and tool-refusal checks for the hook (they need a signed-in reader, #155).
4. Done: the owner's status for the engine and each harness ([#178](https://github.com/StevenBuglione/wordperch/issues/178), see *Owner status*). Recipe images and Claude's lab image carry the two harness labels.
5. Done on macOS: detection and the live checks with Docker Desktop (#179). Windows is designed and tested with stand-ins only; its live checks wait for Windows hardware.
6. Move the OpenCode lab launcher onto the runtime.
