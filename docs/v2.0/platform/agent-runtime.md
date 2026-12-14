# Agent runtime

**Implementation record · December 14, 2026 · [#154](https://github.com/StevenBuglione/wordperch/issues/154).** The [core boundary](core-boundary.md) puts sandbox enforcement in core. Agent programs such as Claude Code, Codex, Antigravity and OpenCode run only in containers that core starts. This record covers the first slice: the server-side runtime that finds the engine, shapes every container, refuses anything weaker and checks the engine kept the shape. The code is in `shared/intelligence/src/main/kotlin/wordperch/intelligence/sandbox`.

## What it does

| Part | Behaviour |
| --- | --- |
| Engine API client (`EngineApi.kt`) | Speaks the Docker Engine API over the engine's Unix socket. Rootless and rootful Docker and Podman all serve it. WordPerch never runs the engine's command-line program and never pulls an image. |
| Engine detection (`Engines.kt`) | Looks only at the standard sockets. Order of preference: rootless Podman, rootless Docker, then rootful Podman and Docker. A rootless socket must belong to the server's user, and the engine must report that it runs rootless. Podman's compatible `/info` can omit that, so Podman's own API is asked. A rootful engine is refused unless the owner allows it, and then it always carries a warning that its socket is root-equivalent. With no engine, the status is "Needs Docker or Podman on your server". |
| Sandbox shape and gate (`Sandbox.kt`) | Builds the create request for three roles: agent, volume preparation and egress proxy. The gate refuses any request that is missing or weakens a setting before the container exists. |
| Read-back | After the engine creates the container, its inspection must show every setting. A failed check removes the container unstarted. Podman's compatible API lists dropped capabilities by name rather than `ALL`, so for Podman the runtime reads the bounding and effective capability sets from Podman's own API. |
| Runtime manager (`AgentRuntime.kt`) | Resolves local images, makes per-reader volumes, creates the internal and egress networks, and starts attached containers. It also sweeps leftover containers at startup. Nothing starts without an engine, and there is no host-process fallback. |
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

## Verification

```sh
# Unit tests use an engine in memory. The live checks run only when the sockets are named, because tests cannot find them.
tools/dev/gradlew :shared:intelligence:test --tests 'wordperch.intelligence.sandbox.*' \
  -Pwordperch.test.engines=/run/user/$(id -u)/podman/podman.sock,/run/user/$(id -u)/docker.sock
```

The live checks need `alpine:3.22` already present on each engine.

## Next slices

1. Move `ClaudeSandbox` and `ContainerClaude` onto this runtime, so Claude runs through the same gate and read-back. Claude's own image, its sign-in on the reader's volume and the Anthropic allowlist then replace the bind mounts and the host-side relay.
2. Run the egress proxy as a container on both networks. It must log every request and honour the owner's open-web decision. It should also replace the lab's Go proxy (`tools/dev/opencode/egress`).
3. Build recipe images from a `HarnessRecipe`, with verification, update and rollback.
4. Add the Settings status for the engine and each harness, with the rootful warning.
5. Check engines on macOS and Windows.
6. Move the OpenCode lab launcher onto the runtime.
