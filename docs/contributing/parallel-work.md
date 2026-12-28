# Working on several items at once

This guide lets several agents, in any coding harness, or people work in parallel without stepping on each other. It uses six tools:

| Tool | What it does |
| --- | --- |
| [`tools/dev/board`](board.md) | Shows what to pick up, and claims, updates and closes issues |
| [`tools/dev/task`](../../tools/dev/task) | Gives each backlog item its own worktree and branch, and can claim the issue on the board |
| [`tools/dev/lock`](../../tools/dev/lock) | Serializes shared devices and machines across every worktree |
| [`tools/dev/remote`](../../tools/dev/remote) | Sends a build or check to another machine in your private inventory |
| [`tools/dev/look`](phone-screens.md) | Gives each worktree an Android phone to look at, on whichever machine has room |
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

- **Claiming.** `--claim` assigns the issue to you and moves it to In progress with [`tools/dev/board`](board.md). It refuses an issue that isn't Ready or that someone else holds. Before starting, skip any issue that is already In progress, or that `tools/dev/task list` shows on this machine.
- **One owner.** Each task has exactly one agent or person. To hand a task over, pass the worktree path. Don't start a second worktree for the same issue.
- **Setup.** Each worktree gets the `.android-sdk` link the Android build needs, and its own Rust build folders ([Rust development](rust.md#build-folders-and-disk-space)).
- **Publishing.** Rebase on `origin/main` just before pushing. If the push is rejected because `main` moved, fetch, rebase and rerun the checks your change touches. Never force-push.

### Check before and after pushing

Each change meets the full suite once: in the gate. Task lanes and the round that joins them don't run it as well.

- **On a task branch,** run only the tests of what you changed, and the ones that could notice it. The full suite on a branch proves nothing about `main`, because the branch is joined with others first.
- **Joining several branches,** run the short checks, then let the gate judge the joined commit before it is pushed: `tools/dev/main-gate --commit HEAD`. When it passes, push that same commit. The gate has already judged it and doesn't run again, and a commit that fails never reaches `main`.
- **A single small change** can still go to `main` after its own tests, and the gate checks it there.

- **Before pushing,** after a clean rebase, run:
  - compilation for every target your change touches (the server, the web reader, Android, and iOS when native code changes);
  - the tests of the crates and Flutter code you changed (`tools/dev/cargo nextest run -p <crate>`, `flutter test <file>`), not the whole suite.

  A new migration also needs `wordperch-store`'s `continuity` and `interrupted` tests. A change to the server's library, reading or access paths also runs `tools/verify household` on this computer: it starts a real Kavita, which the builders can't download. Build the server (`tools/dev/cargo build -p wordperch-server -p wordperch-content-helper`, with `WORDPERCH_RUST_SERVER` naming it) and the reader (`tools/dev/flutter-reader`) from the same tree first, and run it as the household build does: `CHROME_BIN=$(which chromium) WORDPERCH_READING_LOAD_SECONDS=90 tools/verify household`. The Nix store's Playwright Chromium stalls the Wasm reader on Home on the NixOS workstation, and the longer allowance covers a loaded machine. A change to `tools/release` still runs its full household checks first.
- **After pushing,** don't rerun the full suite. `tools/dev/main-gate` runs it once for each new `main` commit on a builder:
  - It runs `tools/dev/flutter-gate` on the builder. This requires Flutter 3.50.3 on the builder’s path or in `~/.cache/wordperch/flutter-review/sdk/bin`, plus the Android SDK, JDK 17, Git, Python and rsync. Install it on a builder with `tools/dev/remote run <machine> -- python3 tools/dev/builder-setup --flutter`, which checks Google's published SHA-256. It runs its independent checks side by side in lanes, which the top of that file lists, and prints how long each step took. A lane that needs what another one makes, such as the server's binaries or the web reader, waits for just that. After a failure everything that can still run does, in the other lanes and in the same one, so one run shows all there is to fix. The app's tests run in groups, each in its own copy of the app (`tools/dev/flutter-tests`), because one `flutter test` compiles its files one after another. A second builder (`MAIN_GATE_HELPER`, `posidon` unless you name another, empty for none) runs two of the eight groups meanwhile, from the same commit. Together the two machines must have run every file, and a test skipped on the second one fails, because it may be skipped for what is missing there. A failure names the file, the test, the machine and the commit. When the second machine is full or can't be reached, or stops before its tests have a result, the first one runs those groups too. Whole files are split, never one file, and a file that no group ran fails the check. When a file becomes slow, run `tools/dev/flutter-tests --record` on the gate's builder, so that the groups stay even. Run the command locally first to check the server, contract tests, Dart formatting, generated files, analysis, Flutter tests and fresh web and unsigned Android packages. No signing or device installation runs here.
  - Beside the builder, the gate's own clone runs the few tests a builder can't, such as those that read the Git history (`tools/dev/test-files run --clone`). A failure there is named `clone` in the log.
  - The gate also copies the builder's web reader back and opens its JavaScript build in Chromium (`tools/dev/test-files run --reader`), because the builders have no browser. Safari before 26.2 and browsers without WebGL run that build, and its whole numbers are JavaScript's: `1 << 32` is 0 there. The same step scrolls Library under its glass in the real Firefox, with invented books and no server, and fails above 200 ms a frame (`tests/integration/reader_firefox.py`). Beside the builder, from the start, the clone also runs the Flutter tests in `apps/flutter/test/browser` (`run --app-browser`), which check what only a browser's own storage can show, such as that one reader's data stays hidden from the next. They run in a copy of the app, print the browser's engine and version, and take under a minute. A failure in either is named `browser`, and `run --browser` runs both. It needs Chromium or Chrome on the path, or `CHROME_BIN`, Firefox on the path or `FIREFOX_BIN`, and Flutter on the path or in `~/.cache/wordperch/sdk-3.50.3/flutter`. Without Chromium or Flutter it fails and says which. Without Firefox it says "no Firefox here", names that check as not run and goes on. The gate adds `--every`, so there the missing check is a failure.
  - The builder opens the web reader at phone and wide sizes in Chromium and WebKit 27.2, both from the Nix shell `browsers` (`tools/dev/test-files run --pages`, the lane `pages`). `pages` in [tests/gate.toml](../../tests/gate.toml) is the short list for every commit: it must stay within about five minutes beside the other lanes. It includes `flutter_links.py`, which proves with a stand-in account that opening a link never asks an AI anything. The other page checks, under `daily`, run once a day on a commit that passed everything else. Six run at once: each browser draws on two or three cores there, and with eight Home took 15 seconds to open. A failure there doesn't hold up the push: the commit's line still says `PASS` and ends with `daily pages failed:` and the scripts, and the gate prints the same. Each later commit repeats those scripts, and says so again, until they pass. Fix them the same day. A builder without Nix says `PAGES NOT CHECKED`. No builder has Firefox, so that check says `NOT RUN`.
  - A check finds a button by the app's own words, through their key: `WORDS.clientCloseBook` from `tests/integration/wording.py`. A renamed button then changes nothing, and a dropped key fails `tools/dev/test-files check`. A script that opens a browser can't be listed as run by hand unless it also needs a device or a container.
  - Once a day, a commit that passed everything else also has its [coverage floors](rust-architecture.md#coverage-floors) checked. A failure is named `coverage`, and each later commit is checked until the floors hold.
  - No test file is left out quietly. `tools/dev/test-files` finds and runs every `test_*.py`, `*.test.mjs` and Go test. Any other test file must be in [tests/gate.toml](../../tests/gate.toml), which says what runs it or why the gate doesn't: a browser, a device, a container engine. `tools/dev/test-files check` fails on a file that is in neither, in under a second. It also fails on a Dart file in `apps/flutter/test` that `flutter test` would pass over: one with tests but another name than `*_test.dart`, one only for a browser outside `test/browser`, or one whose `impeller` tag the second run wouldn't find. A Rust test file counts only when a crate has it, which the [architecture tests](rust-architecture.md#what-the-gate-rejects) check. A skipped test is named with its reason. One is skipped by load: the delay a terminal program's sound device adds can only fail on a machine that isn't too busy to judge it.
  - It needs 5 GB free on this computer for what comes back (`MAIN_GATE_MIN_FREE_GB`). With less it says `no space on this computer` and starts nothing, and a disk that fills during the last copy is named the same way in the log.
  - results: one line per commit in `~/.cache/wordperch/main-gate.log`. The command has no `status`: the word after it names the builder, and one that isn't a builder in the inventory starts nothing. A household update of a commit the gate passed skips that suite and only builds and smoke-tests the packages.
  - **How long each of the app's tests took** is in `~/.cache/wordperch/main-gate-<commit>.reports`, one compressed report for each group, for the last ten runs. Compare two of them when the gate gets slower. A run is no failure without them.
  - **A failure that only a busy machine causes,** such as one difference in time in the comparison, can be repeated once: `tools/dev/main-gate --again --commit REV`. It repeats the lanes the log names, and the browser and coverage steps that had no turn because of them. When they pass, the log has a new line for the commit, `PASS … | repeated: compare browser | first run <time> failed: compare`, and a household update takes the commit. Both outputs stay, the second as `main-gate-<commit>.again.out`. It refuses a commit whose last record isn't a failure with named lanes, a second repeat, also after one that was interrupted, and a failure of the lints, the format, the analysis or a build (the lanes `build`, `ship`, `android` and `reader`). Say in the issue what failed first. A test that fails like this more than once needs fixing.
- **When the gate fails,** the lane whose commit broke it fixes forward at once, and the other lanes keep going. Household updates take only commits the gate passed.

### How many at once

On one workstation, run about one build-heavy task per 6 cores and 24 GB of memory, so four on a 24-core, 128 GB machine. Browser checks and documentation work are light; run those alongside.

The Android host's Gradle build shares its daemons between worktrees. Never run `gradle --stop`, `pkill java` or `pkill -f gradle`, and never kill a Gradle or Java process you didn't start. `--stop` stops every daemon of that Gradle version for the whole user, so it ends other worktrees' Android builds with exit 143. To stop your own run, end only the processes your command started.

If builds start swapping or fail with an out-of-memory error, stop a task. `tools/dev/task list` shows what is running on this machine.

### Check the screens

Run `tools/dev/flutter-review check` in the current checkout. For [side-by-side review](../../apps/flutter/README.md), run `tools/dev/flutter-review build` once, then `tools/dev/flutter-review rebuild` after Dart changes.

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
tools/dev/remote run mac --role ios -- tools/dev/flutter-native iphone
tools/dev/remote run builder -- tools/dev/flutter-review check
```

- **How `run` works.** It copies the worktree's tracked and untracked files (not ignored ones) to the machine with rsync, then runs the command over key-only SSH. With `--back` it copies results home, and a copy that fails makes the run fail and says why.
- **One folder per checkout.** The copy goes in a folder named after the worktree's own folder, and that folder remembers which checkout it belongs to. `run` refuses a second checkout with the same name instead of mixing their files, so give one of them another name. A checkout you deleted gives its folder up, with the builds in it, but only when none of its jobs is waiting or still running there. A builder folder from before this rule belongs to the first checkout that uses it.
- **Who accepts work.** A machine needs the `build` role, or the role named with `--role`, and it must not be marked `no-dev`.
- **Single-slot machines** are locked per job.
- **iPhone builds** on the Mac reuse each other's work across worktrees, and a new worktree starts from the last build. See [Fast iPhone builds](ios-builds.md), which also covers clearing old folders there.
- **Credentials stay at home.** Don't put Kavita keys, provider credentials or household files on a builder.
- **Room to build.** `run` refuses a machine whose home has less than `min_free_gb` free (25 GB by default). A build keeps several gigabytes of Rust, Flutter and Gradle caches, and a full disk breaks whatever else the machine runs.

### Limits on a builder

A single test that never stops asking for memory once made a builder unreachable for everyone. So on Linux `tools/dev/remote` runs every job, tests included, under limits that systemd enforces:

- **One job** gets at most 60% of the machine's memory and no swap. Set `job_memory` in the inventory to change it.
- **All WordPerch jobs together** get at most 85%, so the machine always keeps enough to answer you.
- **Time.** A job is stopped after three hours. Set `job_minutes` to change it.

On a builder with plenty of memory, set `memory_tmp = true`. Each job then keeps its temporary files in memory, where they count towards its limit, and tests that create databases don't wait for the disk. On a busy builder, creating one database took 15 to 21 seconds on disk and 0.1 seconds in memory.

With `--first`, a job gets ten times the share of any other WordPerch job while both want the processors, and leaves them alone otherwise. Only the main gate uses it. It counts only among WordPerch jobs: your own programs on the machine keep their share. Without it, one large build beside the gate took a fifth of the machine from it.

With `--no-wait`, `tools/dev/remote run` exits with 75 when every place on that machine is taken, so a script can try another machine.

At the memory limit, the kernel stops the largest process, which is normally the runaway test. That can take a few minutes, and `tools/dev/cargo` then tries the test once more with the standard compiler. The rest of the job carries on, that test fails, and the output ends with `Stopped at the memory limit`. If the command still ends with 0, the job exits with 98, because a program that lost a process can report success. Run it again. A machine that can't set these limits refuses the job. It needs systemd 254 or later and a user session. A Mac has no systemd, so its jobs run without them.

Stopping `tools/dev/remote`, with Ctrl+C or from the program that started it, also ends that job on the other machine, and no other job there. When the network drops for a moment, the job goes on and its output arrives late. After five silent minutes the connection counts as lost and the command fails. It then tries to end the job too, which works only if the machine can be reached again.

### Copies leave by themselves

`tools/dev/remote` keeps a copy of each checkout on the builder, with the builds in it. Before a job, at most once an hour, it removes the copies no job has used for three days (`tools/dev/remote-tidy`). The next job of such a checkout sends its files again and builds from the start, so bring results home with `--back`. The copy of a running job stays, and so does the main gate's.

It removes only folders that `tools/dev/remote` made and marked. Your own folders beside them stay. Don't keep anything in a copy that you want to have later.

To see what would go on a builder, without removing anything:

```bash
ssh builder 'python3 - wordperch-remote --dry-run' < tools/dev/remote-tidy
```

### Keep the Mac for iPhone and iPad builds

A Mac is the only machine that can build the iPhone and iPad app, so give it the `ios` role and not `build`. `tools/dev/remote` then refuses to send it server, plugin, web or Android builds. Build those on another machine, and copy a finished web reader or server to the Mac if a test there needs one.

### Build on your own computer too

List this computer in the inventory with `local = true`, and `tools/dev/remote run here -- COMMAND` queues jobs on it like on any builder. Each job runs in a copy of the worktree under `dir`, so put that on a disk with plenty of room. `slots`, `job_cpus` and `job_memory` keep the rest of the machine free, and the jobs give way to your own programs whenever the processor is busy.

The jobs run in Bubblewrap without your session, Podman, Docker or the folders you list in `hide`. That matters if you also read with WordPerch here: a server started by a test removes its user's WordPerch containers, and without the sandbox that includes your own server's. Work that needs containers or `systemd-run` goes to another builder. Their `/tmp` is a folder under `dir` too, so a job can't read files you left in the real one.

Anything you start without `remote` has none of this. Limit a test you don't trust yet yourself:

```bash
systemd-run --user --scope -p MemoryMax=4G -p MemorySwapMax=0 timeout 150 tools/dev/cargo test -p <crate>
```

### Add a Linux builder

1. Authorize your SSH key for an account on the machine, and add it to the inventory without the `build` role.
2. Install the toolchain into that account's `~/wordperch-tools`, with no sudo. This accepts Google's Android SDK license, so get the machine owner's agreement first:

   ```bash
   tools/dev/remote setup builder --accept-android-license
   ```

   It installs Temurin JDK 17 and the Android SDK packages that `tools/android/flutter-sdk.nix` and `sdk.nix` pin, including the NDK and CMake, checking each download against its published checksum. It then writes `env.sh`, which `remote` sources before every command. The Android build uses that JDK and SDK. It never adds to the SDK: `tools/dev/flutter-native` stops and names any missing package before it starts. On a builder set up earlier, run the same command again to add what is new.
3. Install the Rust and Flutter toolchains there with `tools/dev/remote run builder --role "" -- python3 tools/dev/builder-setup --rust` and `--flutter`. `--rust` also installs PDFium and the time zones that the tests load. On a builder set up earlier, `--libraries` adds only those. Then run a small build such as `tools/dev/rust-gate check`, then add the `build` role.

**Machines without internet.** Mark a machine `relay = true` when its network can't reach the internet. For the length of each job, its HTTPS downloads then go through your computer:
- A relay on your computer accepts only HTTPS tunnels.
- SSH forwards the relay to the machine's loopback port `relay_port`.
- `https_proxy` and `JAVA_TOOL_OPTIONS` point Gradle, the SDK manager and Python at it.

Each slot gets its own relay port (relay_port, then the next ports up), so its slots run at once. Nothing on the machine's own network settings changes.

| Machine role | Use it for | Never |
| --- | --- | --- |
| Workstation (also the household host) | Task worktrees, emulators, browser checks, release jobs | Testing development features against the reading installation |
| Mac | iOS compilation, simulators and signed archives, one job at a time | Other builds while an archive is signing |
| Spare Linux builders | Rust and Flutter tests, renders, packaging | Anything needing the household data or paired devices |
| The household server, wherever it runs | Releases through `tools/release/household` | Development builds or experiments |

## Household releases without blocking work

To shorten the install, run `tools/release/household prepare origin/main` while the main gate checks that commit. It [builds everything and installs nothing](../../deploy/household/README.md#prepare-an-update-ahead-of-time).

`household update` builds from a checkout sitting on `origin/main`, so a release started from a development worktree holds that checkout for the whole batch. Before promoting, it checks that `main` still contains the tested commit. Pushes made during the batch are fine; a rewritten `main` stops it.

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
- the Flutter clients in `apps/flutter`;
- server and storage in `crates`;
- Intelligence and voice under `docs/v2.0/intelligence`;
- documentation or decisions;
- device checks that need a lock.

Two tasks that change the same files should run one after the other.
