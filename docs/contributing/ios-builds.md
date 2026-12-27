# Fast iPhone builds

How `tools/dev/flutter-native iphone`, `tools/dev/flutter-native simulator` and `tools/release/flutter-archive` reuse work, what they never reuse, and how long each kind of build takes. For what the builds are for, see the [Apple section of the client guide](flutter-client.md#apple-simulators-and-builds).

## How long a build takes

Measured on December 22, 2026 on an M1 Mac mini (8 cores, 16 GB, Xcode 26.6, Flutter 3.50.3), with one build at a time. Each figure is the median of three runs. Before, every build started from nothing in a new folder, so one figure covers every row.

| Unsigned development build, `flutter-native iphone` | Before | Now |
| --- | --- | --- |
| Clean | 85 s | 84 s |
| Nothing changed | 85 s | 8 s |
| Only Dart changed | 85 s | 48 s |
| Only Swift changed | 85 s | 10 s |
| New worktree with the same sources | 85 s | 9 s |

| Release archive, `flutter-archive` (unsigned) | Before | Now |
| --- | --- | --- |
| Clean | 97 s | 83 s |
| Next release, with a new build number and changed Dart code | 97 s | 64 s |

| Simulator build, `flutter-native simulator` | Before | Now |
| --- | --- | --- |
| Clean | Not measured | 53 s |
| Nothing changed | Not measured | 10 s |
| Only Dart changed | Not measured | 13 s |

The first of three clean builds took about ten seconds longer than the other two, before and now. A new worktree whose Dart code differs took 49 s in one run. The app is the same size as before, 34 MB, and an archive still holds all six debug symbol files.

Where the time goes in a clean archive before this work, from one timed log:

| Step | Time |
| --- | --- |
| `flutter pub get` | 1 s |
| Project configuration | 12 s |
| `pod install` | 0.5 s |
| Swift package graph and checkout | 7 s |
| Swift and Objective-C packages and the app's own code | about 24 s |
| Dart code, assets, symbols and packaging | about 50 s |

And now, from one run of each on December 26, 2026, on the same Mac with the reader as it is today:

| Step | Archive, clean | Archive, repeated | Development build, clean | Development build, repeated |
| --- | --- | --- | --- | --- |
| Sources | 1 s | 1 s | 1 s | 1 s |
| `flutter pub get` | 2 s | 1 s | 1 s | Skipped |
| Project configuration, with `pod install` | 15 s | 6 s | 13 s | Skipped |
| Xcode: Swift package graph | 3 s | 1 s | Not separate | Not separate |
| Xcode: Swift and Objective-C code | 25 s | 8 s | Not separate | Not separate |
| Xcode: Dart code, assets, symbols and packaging | 76 s | 65 s | Not separate | Not separate |
| Xcode in all | 104 s | 75 s | 97 s | 8 s |
| All of it | 122 s | 83 s | 112 s | 9 s |

Only the build number differed in the repeated archive, and nothing in the repeated development build. These totals can't be compared with the medians of December 22 further up: the reader has grown since, each build ran once, and the Mac was still indexing files during the first archive. Dart code is now most of an archive, and it is compiled from nothing every time on purpose.

Every iPhone, simulator and archive build now ends with a `Time:` line that gives the seconds for each step: waiting for another build, sources, packages, project configuration, pods, Xcode, and the checks or the copy of the app. A development build that skips the packages and the project configuration leaves them out. The log of a signed release has the line too. Xcode's step includes the Dart code.

Signing hasn't been timed since these changes. The last signed archives before them, builds 229 to 241, took 93 to 108 s in all.

A changed Dart file costs about 40 seconds whatever else is reused: Flutter compiles the whole reader to one kernel file (23 s) and then to machine code (17 s), and release mode has no incremental form of either step.

## What a build reuses

| Kept | Development build | Signed or unsigned release archive |
| --- | --- | --- |
| Copy of the sources (the stage) | Yes, updated by content | Yes, updated by content |
| `flutter pub get`, project configuration, `pod install` | Skipped while their inputs and results are unchanged | Always run, with the lockfile enforced |
| Downloaded Swift packages | Yes | Yes |
| Dart results | Yes | No, always compiled from nothing |
| Xcode's build products | Yes, except the finished app | No, always built from nothing |
| Xcode's compilation cache | Yes, shared by all worktrees | Yes, a cache of its own |

- **The stage.** `tools/dev/flutter-stage.sh` copies the reader's sources into a folder that stays between builds. It compares files by content, keeps the date of unchanged ones and removes files that are gone. Studio, the experiments, sample jackets and signing files are never copied.
- **One address for every worktree.** Compilers write the path of the sources into their results, so a result from one folder is useless in another. Every worktree on the Mac therefore builds in `~/.cache/wordperch/ios-builds.noindex/<target>/current`. When another worktree builds, the last one's folder is moved to `parked` and comes back the next time. A worktree that has never built starts from a copy of the last one used, so it only builds what differs. The four most recent are kept, and those of removed worktrees are cleared.
- **The compilation cache.** Xcode looks up a compiler's result by everything that went into it: sources, headers, settings, paths and the compiler itself. A changed input can't find an old result.
- **One build at a time.** Each folder has a lock. A second build says it is waiting.
- **Starting clean.** A different Xcode, Flutter SDK or CocoaPods, or a change to these scripts, empties the folder first. So does a release archive that didn't finish and pass its checks. To force a clean build, remove `~/.cache/wordperch/ios-builds.noindex`.
- **Flutter's seal.** Flutter signs its framework before it removes assets that are gone, so a deleted asset would stay listed in the seal. Each development build therefore puts the assets together again, which takes no measurable time.

Folder names end in `.noindex` so Spotlight doesn't index them while the compiler runs.

## Releases stay separate

A signed release uses `~/WordPerchReleases/reuse.noindex`, which no development or unsigned build touches. Its Dart code, assets, Xcode products and app are built from nothing every time. It keeps the downloaded packages and its own compilation cache. All checks run on the finished app as before: signature, bundle ID, version, build number, platform and required binaries, then the device helper's checks before installation.

An iPhone release is built for every household build number, even when only the server changed. The number is part of the app: Info.plist holds it, the Dart code shows it in Settings, and the updater refuses a phone whose installed build differs from the server's. Skipping the build would mean weakening that check. The archive starts with the server build and runs beside it, so the update waits for it only if it finishes last.

## Prove that nothing stale is left

```sh
tools/dev/remote run mac --role ios -- tools/dev/verify-ios-reuse
python3 tools/dev/test_flutter_stage.py
```

The first command takes about twelve minutes and uses folders of its own, so its clean builds find nothing cached and other worktrees keep their builds. It builds on the Mac from a copy of the checkout, then adds, changes and deletes a Dart file, a Swift class, an asset, an Info.plist key, the version and the build number. It looks inside the app after each build, checks the seal of Flutter's framework, and compares reused builds with clean ones: every file, Info.plist, every asset, and the symbols and sections of every binary. The second runs anywhere in half a minute, with stand-ins for Flutter, CocoaPods and Xcode. Run both after changing the scripts or upgrading Flutter or Xcode.

After changing the release scripts, also run their tests. They need no Mac, phone or server and take under a minute:

```sh
python3 tests/integration/test_release.py
python3 tests/integration/test_household.py
python3 tests/integration/test_ios_folders.py
```

## Clear old folders on the Mac

```sh
tools/dev/remote run mac --role ios -- python3 tools/release/ios-folders
```

This lists the release folders in `~/WordPerchReleases`, the Xcode folders of builds whose sources are gone, and the source copies `tools/dev/remote` made in `~/wordperch-remote`, with their sizes. It removes nothing. To remove what it marks as removable, take the installed build from `tools/release/household status --iphone` and add `--delete --installed <build>`. The newest finished release, the installed one, unfinished signing jobs and anything touched in the last day always stay. Add `--expect <folder>` for each folder you agreed to, and nothing goes if the list has changed since. It can't be undone.

A source copy no job has used for three days is listed as finished. It goes only when you name it: add `--copy <name>` for each one, first without `--delete` to see the list. A copy with a running job or a Git repository stays, and so does `wordperch-v2`. Xcode folders that don't say what they were built from stay too, unless they hold only logs and an index.

To empty the build output of your own worktree's copy and keep the copy, run Flutter's clean from that worktree:

```sh
tools/dev/lock mac -- tools/dev/remote run mac --role ios -- bash -c 'cd apps/flutter && PATH="$HOME/.cache/wordperch/sdk-3.50.3/flutter/bin:$PATH" flutter clean'
```

These two commands also run when the Mac has less free space than a build needs. The clean has to be exactly this line: with another word, a second command or `--with`, it's refused like a build.

## Tried and left out

| Idea | Why not |
| --- | --- |
| Sharing Xcode's DerivedData between archives | `xcodebuild archive` empties its products first, so everything native compiled again. With nothing changed, an archive took 52 s that way and 40 s with the compilation cache. |
| Mapping folder names out of the compilation cache | Works for Objective-C. For Swift, Xcode's App Intents step then can't find the sources and the build fails. One address for every worktree does the same job for both. |
| `-skipPackageUpdates` and `-onlyUsePackageVersionsFromResolvedFile`, alone and together | No measurable difference once the packages are there (6.0 to 6.4 s with them, 6.1 to 6.8 s without). |
| Compiling Dart before Xcode starts | Not built. An estimated 7 to 13 s off a release archive, which runs beside the server build. It needs the exact settings Xcode passes to Flutter and a way to make Xcode wait, both of which could break with a Flutter upgrade. |
| Leaving out the photo picker packages (SDWebImage, DKPhotoGallery, TOCropViewController and others) | `file_picker` 10 brings them in through its Swift package with no option to leave them out. The CocoaPods option doesn't apply. They now come from the cache. |
| Lower optimization for development builds | The unsigned iPhone build is used to judge how the reader feels, so it stays as fast as a release. |
