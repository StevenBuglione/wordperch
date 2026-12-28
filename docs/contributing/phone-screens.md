# Seeing phone screens on Android

[`tools/dev/look`](../../tools/dev/look) gives each worktree an Android phone with the iPhone's size and safe areas, a sample server and ports of its own. Several agents or people can use it at once. It picks the machine, and it needs no simulator and no Mac.

Run it from your worktree:

```bash
tools/dev/look build                      # builds this worktree's app on a builder
tools/dev/look start                      # a phone of 402 x 874 points at 3x
tools/dev/look open                       # installs the app, signs in on a sample library, opens Home
tools/dev/look shot home.png              # 1206 x 2622 pixels
tools/dev/look tap 130 830                # points, not pixels
tools/dev/look hold 200 400               # a long press; add milliseconds for another length
tools/dev/look drag 200 700 200 250 250   # the last number is milliseconds
tools/dev/look type "some words"
tools/dev/look key BACK
tools/dev/look dark                       # the app's own Appearance setting; `light` changes it back
tools/dev/look textsize 1.3
tools/dev/look screen                     # the words on screen with their places in points
tools/dev/look settle                     # waits until the screen stands still
tools/dev/look stop                       # your phone only
```

A free phone starts in 5 to 20 seconds. The first `open` takes about 25 seconds and later ones about 5. A build takes from 2 to 15 minutes, depending on how busy the builders are.

- **Names.** A phone has the name of your worktree's folder. For a second one, put `--name second` before every command.
- **Stopping.** `stop` refuses a phone that another worktree started, unless you name it: `tools/dev/look stop NAME`. A phone stops itself after 20 minutes without a command, and when the program that keeps it ends.
- **Waiting.** When every place is taken, `start` waits for one. `tools/dev/look list` shows who has a phone and which machines are reserved.
- **After `screen`.** Run `open` again. `screen` turns on Android's accessibility tree, and the reader then keeps its controls visible until the app restarts.
- **Older branches.** A branch without `tools/dev/look` can use another worktree's copy by its full path. The app still comes from the worktree you run it in.

## Motion

```bash
tools/dev/look film turn.mp4 4 "drag 350 450 60 450 200" "wait 1" "tap 200 400"
tools/dev/look frames 4 "drag 200 700 200 250 250"
```

`film` records the full screen while the steps run and prints the app's own frame times for the same moment. It needs `ffmpeg`, except for a `.webm` file. `frames` prints only the times.

For frame times, use `build --profile` and `open --profile`, on a machine nobody else starts a phone on:

```bash
tools/dev/look reserve MACHINE 30 "timing a page turn"   # others are told why; it ends by itself after 30 minutes
tools/dev/look release MACHINE
```

A reservation doesn't stop builds or phones that already run there. Compare frame times only with each other: same machine, same steps, several runs of each app, in turns. Even on a quiet machine, the profile app had 2 to 13 late frames of about 50 to 110 in the same scroll. In two sessions it drew without a pause on a page that stood still, and then had no late frames at all. The cause isn't known. Run `frames 3` without steps first: it must say "nothing moved". If it doesn't, stop the phone and start again.

## When the app freezes

On these emulated phones the app sometimes stops for good, mostly while the keyboard rises or falls. Android may then say "WordPerch isn't responding". Suspect the emulator first: `tools/dev/look stop`, then `start` and `open` again.

When a sign-in or a wait for a word fails, `look` reads the app's threads itself. It says whether this is the emulator's freeze and keeps the threads in `state/NAME/threads.txt`.

In any other case, look at the threads before you stop the phone. Run this in the folder outside Git that holds the phones. `state/NAME/phone.json` has the phone's `port`, and `adb` uses the next number:

```bash
ANDROID_ADB_SERVER_PORT=5941 ADB_VENDOR_KEYS=$PWD/keys device/sdk/platform-tools/adb -s 127.0.0.1:PORT_PLUS_1 \
  shell 'su 0 debuggerd -b $(pidof com.wordperch.app.preview)' >threads.txt
```

It is the emulator's fault when `RenderThread`, which draws Android's own parts, stands in `qemu_pipe_read`, called from `vkQueueWaitIdle` and `vkQueueSubmit`, each time you look. Android is then waiting for an answer that the emulator doesn't give. The thread that draws the app, `1.raster`, is idle, waits for a lock in `vulkan.ranchu.so`, the emulator's Vulkan driver, or waits in that driver for the emulator too. If `RenderThread` stands anywhere else, look for the cause in the app.

On 2026-12-24 two builds opened and closed the keyboard in Search 405 times each, on three machines. The older one, `80e4c31bc`, froze 9 times and the newer one, `bf84a849a`, 14 times. That difference can be chance. Of these freezes, 22 were recorded with their threads, and all 22 were this one. About 2.3 GB of the phone's memory was free each time.

On 2026-12-26, 2 of 15 sign-ins froze the same way, during the fade to Home as the keyboard closed. On 2026-12-27 a sign-in with build 295 did too. The same day build 298 did on the sign-in page of a new emulator, the ninth time the keyboard opened there. Android said "WordPerch isn't responding", and its own report shows the main thread waiting for `RenderThread`.

No setting that was tried is better, so `look` keeps its own:

- **Impeller off** (`--ez enable-impeller false` when the app starts) froze 2 times in 150.
- **Android's own parts through OpenGL** (`setprop debug.hwui.renderer skiagl`) didn't freeze in 145 on one machine. But the app crashed several times as it started, in Android's `libEGL.so`.
- **The emulator's other graphics modes** (`-gpu`) weren't tried. Each needs a snapshot of its own.

## What a picture can tell you

On 2026-12-24, Home, Library, a book's menu, Chats and Settings were compared with the iPhone simulator (iOS 27.2), in light and dark and with the same code. Glass was within 5 levels of 255, and positions matched to 1 point. Trust layout, spacing, safe areas, colours, covers, shadows, glass, the fade behind the clock and menus.

Check these on an iPhone:

- **Letters.** The iPhone uses its system font and Android uses Inter. Words were up to 10% wider or 4% narrower, so check line breaks and cut-off words there.
- **Scrolling.** Android has its own fling, and stretches at the end of a page where the iPhone bounces.
- **Page turns and speed.** Judge the order and shape of a movement here, and how smooth it feels on a phone.
- **Smooth backgrounds.** Android shows a very faint line 341 points from the left and from the top, and slightly stronger grain.
- **The system's own parts.** Dynamic Island, status icons, keyboard, haptics, back gesture, text selection, voices and share sheets.

## Set up the machines

The phones, apps, sample library and state lie in one folder outside Git, on a disk with room. It is `look` in the `dir` of the machine marked `local = true` in the [private inventory](../../tools/dev/machines.example.toml), or the folder in `WORDPERCH_PHONES`.

| In the folder | What it is |
| --- | --- |
| `phones.toml` | The machines that run phones, best first |
| `device` | This computer's phone: `sdk`, `avd` and `home`, laid out like `bundle`, with [`runner.sh`](../../tools/dev/phone/runner.sh) and [`console.py`](../../tools/dev/phone/console.py). Its `adb` serves every phone |
| `bundle` | The emulator as plain files, for machines without Nix |
| `keys` | The `adbkey` pair that the phones know, also in each `home` |
| `sample/server`, `sample/checkout` | The server every phone signs in to, with the web reader, fixtures and plugins of the same commit |
| `sample/library` | The made-up library, `full.json`, and its covers in `full` |
| `apps`, `state` | Built apps by worktree, and running phones. `look` makes these |

`phones.toml` has one table for each machine, under its name in the inventory:

```toml
[workstation]
phones = 2            # phones at once
leave_gb = 8          # memory to leave for other work, beside 4 GB for each phone
port = 5710           # the first of two loopback ports for each phone; machines must not share any
folder = "phones"     # in the home folder there; this computer uses device
```

A machine needs KVM, an NVIDIA card with its Vulkan driver, `python3` and key-only SSH. Its ports stay on loopback and are forwarded over SSH.

`bundle` holds:

- `sdk`: the Android SDK's `emulator`, `platform-tools`, an empty `platforms` and the API 36 `default` x86-64 system image. `sdk/emulator/emulator` is a small start script that puts `lib64`, `lib` and `$LOOK_DRIVER_LIBS` on the library path and runs the real program.
- `lib`: the loader and system libraries that those programs name.
- `avd/Look.avd/config.ini`: a phone of 1206 x 2622 pixels at density 480.
- `home`: the `adbkey` pair.

Then, for each machine:

```bash
nix shell nixpkgs#patchelf -c tools/dev/phone/machine install MACHINE
tools/dev/phone/machine prepare MACHINE
```

`install` copies the bundle and points its programs at the copied loader. `prepare` starts the phone once, gives it the iPhone's safe areas and saves the snapshot that every phone starts from. It refuses while a phone runs there. Run `prepare` for this computer too.

The sample server is one set for every phone, whatever branch its app comes from. To replace it, build the server and the [web reader](README.md#choose-a-client) from a clean checkout, and run this there:

```bash
tools/dev/phone/machine sample target/release/wordperch apps/flutter/build/reader
```

`tools/dev/look open` prints which commit the sample server is from. Replace it when an app needs something newer: a page that "can't be loaded right now" on a phone may only be missing from an old sample server.

A `local.env` in the machine's folder can set what its graphics driver needs, and `install` leaves it alone. `VK_ADD_DRIVER_FILES` or `VK_DRIVER_FILES` names the Vulkan driver, `LOOK_DRIVER_LIBS` a folder with its libraries, and `LOOK_FEATURES` more emulator features, such as `,VulkanAllocateHostMemory`.
