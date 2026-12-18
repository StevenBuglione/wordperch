# Working on several items at once

WordPerch work used to run one item at a time in one checkout. A full screen render took about 47 minutes on a single JVM. A household update held the checkout on `origin/main` until it finished. Emulators and paired devices were used without coordination. This guide lets several agents, in any coding harness, or people work in parallel without stepping on each other. It uses four tools:

| Tool | What it does |
| --- | --- |
| [`tools/dev/task`](../../tools/dev/task) | Gives each backlog item its own worktree and branch, and can claim the issue on the board |
| [`tools/dev/lock`](../../tools/dev/lock) | Serializes shared devices and machines across every worktree |
| [`tools/dev/remote`](../../tools/dev/remote) | Sends a build or check to another machine in your private inventory |
| [`tools/release/household-detached`](../../tools/release/household-detached) | Runs a household release in the background from its own clone |

The rules in [AGENTS.md](../../AGENTS.md) still apply to every task: Conventional Commits, the checks for the area, and publishing each finished task to `main`.

## Run one task

```bash
tools/dev/task start 63 --type feat --claim   # prints the worktree path
cd ../wordperch-tasks/63-turn-a-selection-in-notes
# work, then run the checks for the area (AGENTS.md and the contributor guide)
git fetch origin && git rebase origin/main && git push origin HEAD:main
tools/dev/task finish 63                       # removes the worktree once its commits are on main
```

- **Claiming.** `--claim` moves the issue to In progress on the [project](https://github.com/users/StevenBuglione/projects/1). Before starting, skip any issue that is already In progress, or that `tools/dev/task list` shows on this machine.
- **One owner.** Each task has exactly one agent or person. To hand a task over, pass the worktree path. Don't start a second worktree for the same issue.
- **Setup.** Each worktree gets the `.android-sdk` link the Android build needs, and its own Rust build folders ([Rust development](rust.md#build-folders-and-disk-space)).
- **Publishing.** Rebase on `origin/main` just before pushing. If the push is rejected because `main` moved, fetch, rebase and rerun the checks your change touches. Never force-push.

### Check before and after pushing

One gate checks `main`, so task lanes don't each run the full suite.

- **Before pushing,** after a clean rebase, run:
  - compilation for every target your change touches (desktop, Wasm, Android, and iOS when shared UI changes);
  - the tests of the modules you changed;
  - renders of only the scenes you changed (`WP_PARITY_ONLY=...`).

  A new migration also needs `wordperch-store`'s `continuity` and `interrupted` tests. A change to the server's library, reading or access paths also runs `tools/verify household` on this computer: it starts a real Kavita, which the builders can't download. Build the server (`tools/dev/cargo build -p wordperch-server -p wordperch-content-helper`, with `WORDPERCH_RUST_SERVER` naming it) and the reader (`tools/dev/flutter-reader`) from the same tree first, and run it as the household build does: `CHROME_BIN=$(which chromium) WORDPERCH_READING_LOAD_SECONDS=90 tools/verify household`. The Nix store's Playwright Chromium stalls the Wasm reader on Home on the NixOS workstation, and the longer allowance covers a loaded machine. A change to `tools/release` still runs its full household checks first.
- **After pushing,** don't rerun the full suite. `tools/dev/main-gate` runs it once for each new `main` commit on a builder:
  - For commits containing the Kotlin web host, it runs `check` for every module, `verifyWebDistribution` and the Android debug build.
  - After the Kotlin host is removed, it runs `tools/dev/flutter-gate` through the same builder. This requires Flutter 3.47.4 on the builder’s path or in `~/.cache/wordperch/flutter-review/sdk/bin`, plus the Android SDK, JDK 17, Git, Python and rsync. Install it on a builder with `tools/dev/remote run <machine> -- python3 tools/dev/builder-setup --flutter`, which checks Google's published SHA-256. It runs its independent checks side by side in lanes (Rust, Flutter review then Android, the web reader, and the comparison of two Rust servers), and prints how long each step took. Run the command locally first to check the server, contract tests, Dart formatting, generated files, analysis, Flutter tests and fresh web and unsigned Android packages. No signing or device installation runs here.
  - results: one line per commit in `~/.cache/wordperch/main-gate.log`. A household update of a commit the gate passed skips that suite and only builds and smoke-tests the packages.
- **When the gate fails,** the lane whose commit broke it fixes forward at once, and the other lanes keep going. Household updates take only commits the gate passed.

### How many at once

On one workstation, run about one build-heavy task per 6 cores and 24 GB of memory, so four on a 24-core, 128 GB machine. Browser checks and documentation work are light; run those alongside.

Never run `gradlew --stop`, `pkill java` or `pkill -f gradle`, and never kill a Gradle or Java process you didn't start. `--stop` stops every daemon of that Gradle version for the whole user, so it ends other worktrees' builds and tests with exit 143. To stop your own run, end only the processes your command started.

If builds start swapping or a render shard fails with an out-of-memory error, stop a task, not a shard. `tools/dev/task list` shows what is running on this machine.

### Check the screens

Run `tools/dev/flutter-review check` in the current checkout. For [side-by-side review](../../apps/flutter/README.md), run `tools/dev/flutter-review build` once, then `tools/dev/flutter-review rebuild` after Dart changes. Only the first command that builds the comparison needs the pinned Kotlin checkout. The baseline generator writes to the frozen checkout, so run a single generator there at a time.

## Shared devices and machines

Hold the matching lock for any command that uses one of these. A lock is released when the command exits, even after a crash. `tools/dev/lock --status` shows who holds what.

| Lock | Covers |
| --- | --- |
| `emulator-tv`, `emulator-phone` | The disposable Android TV or phone AVD and its adb serial |
| `bravia` | The paired household TV. Installing still needs the owner's authorization |
| `iphone` | The paired iPhone |
| `mac` | Xcode builds, simulators and signing on the Mac |
| `household` | Anything that touches `~/wordperch-stable` (the updater also has its own lock) |

```bash
tools/dev/lock emulator-tv -- python3 tests/integration/flutter_native.py tv
```

- **Browser checks need no lock.** `tests/integration` starts its fixture server on a free port, so several can run at once.
- **adb.** Always pass `-s <serial>` and never restart the adb server. Other tasks may be using it.

## Other machines

List the machines you're willing to use in `~/.config/wordperch/machines.toml`, starting from [`machines.example.toml`](../../tools/dev/machines.example.toml).

The file names hosts and accounts, so it stays private. Never copy it, its hostnames or its addresses into the repository, an issue or a pull request.

```bash
tools/dev/remote list
tools/dev/remote run mac --role ios -- xcodebuild -version
tools/dev/remote run builder -- tools/dev/flutter-review check
```

- **How `run` works.** It copies the worktree's tracked and untracked files (not ignored ones) to the machine with rsync, then runs the command over key-only SSH. With `--back` it copies results home.
- **Who accepts work.** A machine needs the `build` role, or the role named with `--role`, and it must not be marked `no-dev`.
- **Single-slot machines** are locked per job.
- **Credentials stay at home.** Don't put Kavita keys, provider credentials or household files on a builder.
- **Room to build.** `run` refuses a machine whose home has less than `min_free_gb` free (25 GB by default). A build keeps about 17 GB of Gradle caches, and a full disk breaks whatever else the machine runs.

### Add a Linux builder

1. Authorize your SSH key for an account on the machine, and add it to the inventory without the `build` role.
2. Install the toolchain into that account's `~/wordperch-tools`, with no sudo. This accepts Google's Android SDK license, so get the machine owner's agreement first:

   ```bash
   tools/dev/remote setup builder --accept-android-license
   ```

   It installs Temurin JDK 17 and the Android SDK packages `tools/android/sdk.nix` pins, checking each download against its published checksum. It then writes `env.sh`, which `remote` sources before every command. The Android build uses that JDK and SDK.
3. Install the Rust and Flutter toolchains there with `tools/dev/remote run builder --role "" -- python3 tools/dev/builder-setup --rust` and `--flutter`, run a small build such as `tools/dev/rust-gate check`, then add the `build` role.

**Machines without internet.** Mark a machine `relay = true` when its network can't reach the internet. For the length of each job, its HTTPS downloads then go through your computer:
- A relay on your computer accepts only HTTPS tunnels.
- SSH forwards the relay to the machine's loopback port `relay_port`.
- `https_proxy` and `JAVA_TOOL_OPTIONS` point Gradle, the SDK manager and Python at it.

Each slot gets its own relay port (relay_port, then the next ports up), so its slots run at once. Nothing on the machine's own network settings changes.

| Machine role | Use it for | Never |
| --- | --- | --- |
| Workstation (also the household host) | Task worktrees, emulators, browser checks, release jobs | Testing development features against the reading installation |
| Mac | iOS compilation, simulators and signed archives, one job at a time | General Gradle work while an archive is signing |
| Spare Linux builders | Rust and Flutter tests, renders, packaging | Anything needing the household data or paired devices |
| The household server, wherever it runs | Releases through `tools/release/household` | Development builds or experiments |

## Household releases without blocking work

`household update` builds from a checkout sitting on `origin/main`, so a release started from a development worktree holds that checkout for the whole batch. Before promoting, it checks that `main` still contains the tested commit. Pushes made during the batch are fine; a rewritten `main` stops it. Since M10 removed the Kotlin server from `main`, `household update` can't build the server from `main`: the household keeps its installed Kotlin build until the owner authorises a migration to the Rust server.

Run releases from their own clone instead:

```bash
tools/release/household-detached --dry-run       # preview only, contacts no device
tools/release/household-detached --tv            # server, browser and iPhone, then the paired TV
```

- **The clone.** The script keeps one at `../wordperch-release`, or `WORDPERCH_RELEASE_CLONE`. It fetches `origin/main` only when a release starts.
- **The unit.** It starts `household update --wait`, then `push-tv` if you passed `--tv`, as one transient systemd user unit. It returns at once. `push-tv` refuses unless the server is ready and running the build it would install, so a failed update never moves the TV ahead of the server.
- **Following it.** It prints the unit name, a `journalctl` command and the batch's `household follow` command.
- **Pushing during a release is fine.** The release clone keeps the commit it started with, and the batch ships that commit. The next batch picks up what was pushed meanwhile.

A release still needs the owner's authorization. Batch verified fixes into one release; don't release per task. Report each target separately from the journal: server, browser, iPhone and TV. See [deploy/household](../../deploy/household/README.md).

## Coordinating

One session acts as the coordinator. It:
- picks work as the [planning guide](planning.md) describes;
- starts a task per independent item;
- checks finished tasks' evidence;
- batches releases.

Each task session follows "Run one task". Good lanes to run side by side, because they touch different areas:
- shared UI in `ui/screens`;
- server and storage in `crates`;
- Intelligence and voice under `docs/v2.0/intelligence`;
- documentation or decisions;
- device checks that need a lock.

Two tasks that change the same files should run one after the other.
