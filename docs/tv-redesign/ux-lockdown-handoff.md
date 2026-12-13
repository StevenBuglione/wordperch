# UI lockdown: handoff

> For the subsequent work on `codex/premium-reader`, see [Shared player and library review](premium-reader.md). It covers the current controls, live Kavita preview and device checks. The list below records the starting point on `ux-lockdown`.

Branch `ux-lockdown`, 2026-12-11. This is the working state of the reader redesign and how to keep going. The design itself, with the reasoning, is in [the proposal](ux-lockdown-proposal.md); section numbers below (R1, A, N…) refer to it.

## The direction, in short

WordPerch should feel like **the Apple TV app, for reading**, on every device: reading is playback, and the controls stay out of the way until asked for.

**The reader's three modes, in this order:**
1. **Focus**, one word at a time. This is the main mode.
2. **Listen**, the voice reads while the text follows along.
3. **Page**, a regular e-reader with the usual e-reader features.

**Controls:** the same small set in every mode, floating over the content as Liquid Glass. They use [Kyant's backdrop library](https://github.com/Kyant0/AndroidLiquidGlass) (`io.github.kyant0:backdrop`).

**What the owner decided (2026-12-11):**
- **Focus shows only the word.** No sentence under it while playing. It distracts, and it was moving the word.
- **Settings are condensed** into a small glass menu, never more buttons on the playback controls.
- **Phone landscape** gets a proper player mode.
- **AI chapter recap:** yes, labelled "Written by AI from what you've read".
- **Auto-continue:** go on to the next chapter after 10 seconds in Focus and Listen.
- **Focus typeface:** Inter by default, with a choice offered as a setting.
- **The TV supports Liquid Glass too.** The owner is updating the BRAVIA's Android version.

Standing design rules:
- Newsreader for book text, Inter for controls.
- Gold is used only for the reading position.
- One white focus on TV.
- Say "your server" or "Home Library", never a host name.
- No fake features: a menu row exists only if the setting exists.
- "Done" means prototype-vs-real comparisons on each device, reviewed by the owner.

## Done on this branch

| What | Where |
|---|---|
| Deps: backdrop 2.0.2, Compose Hot Reload 1.3.0 | `gradle/libs.versions.toml`, root `build.gradle.kts`, `ui/kit/build.gradle.kts`, `ui/catalog/build.gradle.kts` |
| Android compiles against API 37.2, which backdrop needs; the SDK now includes platform 37.2 | `apps/android/build.gradle.kts`, `build-logic/.../wordperch.kmp.gradle.kts`, `tools/android/sdk.nix` |
| **Glass kit:** `LocalGlass`, `rememberWpGlass()`, `Modifier.wpGlassSource()`, `Modifier.wpGlass(shape, tint)`; plain translucent fallback when nothing is recorded | `ui/kit/.../Glass.kt` |
| **R1 Focus:** focus letter pinned on a fixed point; ticks and word slot at fixed heights; long words shrink to fit; nothing but the word and a gold hairline while playing; swipe = sentence back/ahead | `TouchReader.kt` (`FocusReader`, `PinnedWord`) |
| **R1 on TV:** same pinned word; left/right = sentence; up/down = pace, shown briefly; sentence and hints only when paused | `TvReader.kt` (`TvFocus`) |
| **R4 control layer:** back + Focus·Listen·Page switch on top; one glass card at the bottom (book, chapter, speed chip, settings, scrubber, transport or Page's actions); compact one-row layout on short screens | `ReaderChrome.kt` (`ReaderControlLayer`, `ModeSwitch`) |
| **R5 settings menu:** compact glass menu with values and drill-down; Focus, Listen and Page each have their own rows; Page's **•••** holds Search, Bookmark, X-Ray, Notebook, About | `ReaderChrome.kt` (`GlassMenu`), `TouchReader.kt` (`focusMenu`, `pageMenu`), `Listen.kt` |
| **R2 Listen:** large synced-lyrics text with the shared layer | `Listen.kt` (`TouchListen`) |
| Reader paints edge to edge under the status bar | `WordPerchApp.kt` |
| **Playground** (live window) and renderer additions | `ui/catalog/.../Playground.kt`, `Render.kt`, `tools/dev/playground.sh` |

**Verified:**
- **Renders:** phone, phone landscape, tablet and web, for Focus (playing and paused), Focus's menu, Listen, Page's controls, Page's menu with Layout open, and the ••• menu.
- **Android:** the debug build installs and shows the glass layer on the phone emulator (API 36).
- **Hot Reload:** edits to `ui/kit` and `ui/screens` reload into the open Playground.

**Not verified:**
- The BRAVIA, which needs the owner's OK.
- Android API 31–32, where blur works but the lens effect needs API 33.
- iOS.
- The web (wasm) build.

## What's left, in order

1. **TV control layer (R4 on TV).** `TvReader.kt` still has the old pill row and panels. The TV needs the same layer, driven by the remote:
   - One white focus, moving row by row.
   - Select on the settings icon opens `GlassMenu`.
   - Back closes the menu first.

   The touch shots fail on TV in the renderer (no pointer input), so TV shots need key steps.
2. **R7 chapter ends.**
   - A "Next chapter" countdown card with 10-second auto-continue in Focus and Listen.
   - A chapter-end card.
   - The **AI chapter recap**: a new chapter-scoped, cached, spoiler-safe endpoint beside `services/server/.../assistant/Debrief.kt`. Debrief stays AI-free; the recap is labelled.
   - A **3-question chapter quiz**. Today "Quiz me" covers the whole book (`CatchUpAsk.QUIZ`, `AskParts.kt` `PartQuiz`).
   - Replaces today's "That was Chapter n" banner, which shows only when the debrief has moments: `TouchReader.kt` around the `ended` state, and `TvReader.kt`.
3. **R6 phone landscape player mode:**
   - Let the reader rotate (`AndroidPlatform.canLockPortrait`, `reader.portrait`).
   - Lay out Listen and Page for landscape. Focus and the controls already adapt.
4. **R1 extras:**
   - Drag on the right edge for speed.
   - Optional voice sync in Focus.
   - A Focus typeface setting (Inter default, Newsreader option).
5. **N navigation:** glass tab bar, Search as a round button, a "Now reading" mini bar, and tabs that keep their place.
6. **M motion:** spring tokens in `ui/tokens`, and transitions between screens and modes. Today the app has almost no motion; the new layer adds springs to the mode switch and menus.
7. **Cleanups:**
   - Remove now-unused `ControlsPanel`, `ControlButton`, `PhoneBar`, `TabletBar` and `FocusRound`.
   - Fix the edge-to-edge colour for Sepia and Paper. `WordPerchApp` fills with the app canvas, not the reader theme's page colour.
   - Update the parity goldens once the owner signs off.

## Live testing

### The Playground (live window)

```bash
tools/dev/playground.sh
```

The Playground opens a window with every real screen against the sample library (`design/fixtures/sample.json`):
- **Device:** Phone 402×874, Phone landscape 874×402, Tablet 1194×834, TV 1920×1080, Web 1440×900.
- **Screen:** Focus, Listen, Page, Page with controls, Display, Contents, Chapter end, Book finished, Home, Library, Book, Search, Notebook, Settings.

It uses the app's own tours (`model.tour = "reader:75:focus"` and so on).

Saving any file in `ui/kit` or `ui/screens` recompiles and reloads into the open window in a few seconds. State is kept; use "Restart screen" to start a screen over.

**Switching it from a script:** write lines to `ui/catalog/build/playground.go`, and the window applies them when the file changes:
```bash
printf 'device=TV\nscreen=Focus\n' > ui/catalog/build/playground.go
```

**Screenshotting just its window** on Hyprland:
```bash
grim -g "$(hyprctl clients -j | python3 -c 'import json,sys;[print("%d,%d %dx%d"%(*c["at"],*c["size"])) for c in json.load(sys.stdin) if "Playground" in c["title"]]')" shot.png
```

Gotchas, each of which cost time:
- **Run it from a normal desktop terminal.** A sandboxed shell can't reach the display, and a Gradle daemon started inside a sandbox can't open windows either; run `tools/dev/gradlew --stop` first if that happened.
- **NixOS libraries.** The JetBrains Runtime that Hot Reload uses needs extra X libraries on NixOS. `tools/dev/gradlew` now supplies them.
- **Hot Reload's helper crashes.** The error is "Module with the Main dispatcher had failed to initialize". It means a library or the display is missing; check `ui/catalog/build/run/desktopMain/shutdown.log`.
- **Missing X0 link.** On 2026-12-11, Xwayland's `/tmp/.X11-unix/X0` link had vanished, leaving only `X0_`, so no window could open on `:0`. `playground.sh` restores the link.
- **Wayland-native mode doesn't work.** `-Dawt.toolkit.name=WLToolkit` fails with "Can't lock DrawingSurface"; use Xwayland.

### Static renders (reviewable images, every frame)

```bash
WP_LIVE=1 WP_PARITY_ONLY=focus,focus-paused,focus-menu,listen,reader-controls,page-menu,page-menu-layout,page-more tools/dev/gradlew :ui:catalog:render
```

The images land in `ui/catalog/build/catalog/<frame>-<shot>.png`, for frames `phone`, `phone-landscape`, `tablet`, `tv` and `web`.

**Defining shots:** shots live in `Render.kt`. Each can `tap` a point, then `clicks` controls by label or text, which is how a shot opens a menu and then a row inside it.

Gotchas:
- **Java 21.** The render and playground tasks run on Java 21 because backdrop is built for it.
- **Don't add `-q`.** A failed render then says nothing.
- **Clashes with the Playground.** If a render dies with `ClassNotFoundException` while the Playground is reloading, the two builds wrote the same class folder at once; run it again.
- **TV fails on touch shots.** The TV reader takes keys, not taps.

### Emulators and devices

- **Build and install:**
  ```bash
  tools/dev/gradlew :apps:android:assembleDebug
  ```
  then `adb -s emulator-5554 install -r apps/android/build/outputs/apk/debug/android-debug.apk`. Use the phone, tablet and TV emulators against the **sample server**, never the owner's real server.
- **Tours:** `adb -s <serial> shell am start -n com.wordperch.app/.MainActivity --es wp.tour <spec>`. The sample server's book IDs differ from the fixture's, so open a book from Home there.
- **The owner's BRAVIA TV** runs a frozen stable build that the owner reads on. Never rebuild, restart, install on or uninstall from it, and never stop its services. Use it only when the owner says so, and only read its Android version after their update.
- **Always** pass `adb -s <serial>`, and never run `adb kill-server`.

## Things never to put in this public repo

- **Apple screenshots** (the `design-refs/` folder): they're copyrighted.
- **The private Pencil file** `docs/tv-redesign/pen/Wordperch-TV-v2.pen`: it's marked skip-worktree.
- **The design review page** `docs/tv-redesign/pen/local-library/review/`.
- **Private covers and reports.**
- **Dev keys, cookies and claim codes** from `.dev-stack*`.
