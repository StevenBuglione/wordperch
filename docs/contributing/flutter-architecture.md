# Flutter client architecture

The Flutter app in `apps/flutter` is WordPerch's only client: the browser reader and PWA, Android, Android TV, iPhone, iPad and WordPerch Studio. It talks to the Rust server through the generated Dart client. Keep the server's database migrations, authorization and data formats intact.

See [WordPerch Studio](studio.md) for the screen inventory, review workflow and shared components.

## Dependency direction

- Connected screens live under `apps/flutter/lib/reader`. Keep their visual primitives in `lib/ui` and domain logic in `lib/domain`. A view renders state and forwards intent. Put disposable focus, animation, selection and scroll controllers next to their widget. Move independent portions of a page into widget types with their own rebuild boundaries. A single class that knows the whole app or a sequence of functions building a large subtree is a reason to split a change. See [Flutter widget design](https://api.flutter.dev/flutter/widgets/StatefulWidget-class.html) and [rendering costs](https://docs.flutter.dev/perf/best-practices).
- The composition root injects the API into ReaderApplication. Use constructor injection or an existing [Provider](https://pub.dev/packages/provider) scope for dependencies. Use feature-scoped ChangeNotifier or ValueNotifier where observation helps, immutable snapshots for values and selectors for hot paths. Keep catalog ranking and business rules testable without a widget tree. Use [collection](https://pub.dev/packages/collection) for stable ordering, grouping and equality. Keep new responsibilities in feature models. Only archived experiments use the old Playground session. This follows [Flutter's architecture recommendations](https://docs.flutter.dev/app-architecture/recommendations). Introducing [Riverpod](https://pub.dev/packages/flutter_riverpod) alongside Provider would create two ownership and invalidation models.
- Bind views to available width, height, safe area, keyboard and input. A preview preset controls a test viewport. TV is a deliberate input and privacy mode. Check [adaptive design](https://docs.flutter.dev/ui/adaptive-responsive/best-practices) and [keyboard, pointer and traversal](https://docs.flutter.dev/ui/adaptive-responsive/input). Support explicit clicks as well as gestures, reduced motion and stable focus. Keep text editable with a physical keyboard.
- Keep sample data and synthetic search history under `lib/studio`. The generated wire models belong to the data layer. Never treat sample IDs as server IDs. Construct new private stores at each account boundary. Stop playback and cancel in-flight requests on reader change. Never retain private queries on a shared TV.
- The [historical inventory](../../tests/fixtures/flutter/routes.json) maps prototype names to Dart identifiers. The [Studio catalog](../../apps/flutter/lib/studio/catalog.dart) links directly to reader routes. Each route needs a reachable view, a back path, a tested state change and per-display evidence. Keep transitions and shared styles in the kit.

## When the server refuses a request

A 401 on one request doesn't mean the reader was signed out: a plugin add-on or an administrator route can refuse someone who is still signed in. `SignedInCheck` asks `/me` before `ReaderApplication` does anything. The workspace and its open pages stay as they are while the same reader is signed in, or while `/me` can't be reached. Only a reader who is signed out, or a different reader, starts it again. After an answer it waits 30 seconds before asking again, and asks only if another request was refused in the meantime, so a real sign-out in that time is noticed at the end of it.

## Package decisions and qualification

Pin the SDK and package lock for review. Use [flutter_lints](https://pub.dev/packages/flutter_lints), strict analysis and behavior tests. Keep the Dart SDK, offline deployment, native plugins, license terms and [web build targets](https://docs.flutter.dev/platform-integration/web/wasm) in view when upgrading.

| Boundary | Decision and required evidence |
| --- | --- |
| Navigation | Keep review host events separate from app navigation. Compare the SDK Navigator and [go_router](https://pub.dev/packages/go_router) stateful shell for independent branch history, deep links, redirect after authentication, browser back, remote Back and a complete reset at logout. A URL may never grant a role. |
| Reader icons | `lib/ui/wp_symbol.dart` keeps the original 24-unit stroke paths and filled play control. `WpGlyph` uses `path_parsing` 1.1.0 from the lockfile and caches each vector. Keep the Lucide license. Use Flutter's platform glyph only when the original kit has no matching symbol. `flutter_svg` still renders bundled provider marks. Check icons in `test/visual_tokens_test.dart` and `flutter_home.py --reader`. |
| Type | Use the bundled Inter and Newsreader files. Match the source weight axis, default tracking and optical size. Apply title tracking per screen. Reader preferences and accessible text still take precedence. |
| Editor | Use [AppFlowy Editor](https://pub.dev/packages/appflowy_editor) for block editing, selection, IME and undo. WordPerch owns the versioned Paper adapter, structured study blocks and plain-text fallback. Require multiline IME, paste, keyboard, accessible selection, undo, table edits, anchored passages, export round trips and reviewed changes across platforms. Keep the server schema independent of the editor. |
| Data | Evaluate [http](https://pub.dev/packages/http) with injected transports and cancellation. Keep cookies same-origin on web and native secrets behind [secure storage](https://pub.dev/packages/flutter_secure_storage). Test [Drift](https://pub.dev/packages/drift) for per-profile durable queues, schema upgrades, browser worker availability, crash replay, conflicts and account isolation with disposable data. |
| Media and platform | Evaluate [just_audio](https://pub.dev/packages/just_audio) and [audio_service](https://pub.dev/packages/audio_service) for seek, interruption, focus, transport controls and background behavior on each supported OS. Keep platform bindings narrow with [web](https://pub.dev/packages/web) and [file_selector](https://pub.dev/packages/file_selector). Keep unsupported capabilities off the surface. |

Install a candidate when a feature exercises it. Record the tested version, platform, remaining risks and fallback with that feature. A package listing or a successful build is insufficient for native qualification.

## Nothing behind the bars

On a phone, a page's content scrolls from the top edge of the screen to the bottom edge. It passes under the clock and the controls at the top, and under the tab bar, the book player, the write button and the message box at the bottom. Only glass controls float over it. Never put a fade, gradient, scrim, solid band, blurred strip or safe-area gap between a page and its bars.

- End a scrolling page with empty space, so its last item stops above the bar: `CollectionClearance` on pushed pages, `PhoneChrome.clearanceOf` on tab pages and `DockRoom` on Chats. Don't end it with a bottom `SafeArea`, which cuts the page off above the home bar. Use `Subpage.flowing` for the same reason.
- If words behind a pill make it hard to read, change the glass in `lib/ui/phone_glass.dart` or `lib/ui/glass_surface.dart`, so every page changes together. High contrast and reduced transparency make the pills solid.
- A title has no glass, so it leaves with the page. Put it in the scrolling content, or wrap it in `RidingTitle` inside `RidingTitles` when it shares a row with buttons that stay. A title that has to stay goes in a `GlassSurface`, like the one in a chat. When every button beside the title can wait at the top of the page, put the whole row in one `RidingTitle`, like search on Chats.
- A list on a tab page starts at the top of the screen, not below the clock. Otherwise its rows vanish when they reach the clock. Build it in `ReachTop` and begin it with `StatusRoom`, or with the slivers of `PageTop` in Notebook. On pushed and settings pages, `UnderHeading` does this and the list begins with `HeadingRoom`. A `Subpage.flowing` list takes its padding from `flowInsets` instead, with the `context` the builder receives. The page's own context doesn't know the heading's height, so the first rows would sit under the title.
- `UnderFloating` is for a header whose height isn't fixed, such as a note's title with its tabs. It measures the header, and the page beneath reads the room from `HeadingRoom.inset`. Pass `floats: false` where the header sits above the page instead. Keep one widget and change that flag when the size class changes. Two different trees would discard the open answer, scroll position or draft when a window or an iPad split is resized. `test/page_resize_test.dart` checks this.
- Controls that stay while a list scrolls, such as a search field, go in a `PinnedHeaderSliver` with their own glass.
- A page's one main action stays in reach as the round button beside the tabs: the pencil on Chats, new note on Notebook. A page names it with a `SideMark`.
- Tapping the tab that is already open, or the clock on an iPhone, takes the page to its top through `climb` in `lib/reader/climb.dart`. It moves the first upright list in view, except in an open book, where `KeepsPlace` protects the reader's place. While the bar is folded, the first tap unfolds it.
- The clock, signal and battery turn light or dark to suit what is behind them. `ClockInk` looks at four spots on every frame it draws. A surface that isn't the page's own colour has to say what it is: `ToneGround` for a plain colour, `Grounded` with a `PictureGround` for a cover. The system allows one colour for the whole row, so `clockInk` picks the one that reads at more of the spots.

The open book follows the same rule on an upright phone, and so does the listening guide.

- `PhoneReadingPage` (`lib/reader/phone_reading_page.dart`) draws the page and its controls. A book opens with the controls showing, so the reader sees where they are. Scrolling down hides all of them: Back, the title, the bookmark, More and the dock. A tap or a short scroll back up brings them back. The distances are the tab bar's, from `DockScroll`. In Pages, turning a page or a tap hides them, and a tap brings them back.
- With the controls hidden, a page shows only the book. The one exception is a reader's own choice: with **Settings → Reading → Show progress in the player** on, the percentage floats in a small piece of glass.
- `PhoneClock` (`lib/ui/phone_clock.dart`) hides the phone's clock and status icons with the controls, and shows them again with the controls, under a sheet and on leaving the page. Hiding them changes the safe area on some phones, so `PhoneReadingPage` keeps the tallest top inset it has seen for that screen size. The print doesn't move.
- The controls stay while a screen reader is on (`accessibleNavigation`), and while a question about a passage is open. When hidden they stay in the accessibility tree and in the Tab order. Moving the keyboard to one of them brings them all back.
- When the chapter scrolls, `PageRoom` gives `PageBody` the whole screen and says how much space to leave before the first line and after the last. The end of the chapter stops above the dock.
- In Pages, nothing passes under a bar. `pageBottomInset` always reserves the dock's height, so a page holds the same lines whether the controls are shown or not.
- The progress line and percentage sit inside the dock.

An upright tablet, a phone on its side and a wide browser still use the older shading behind their page controls.

`test/bar_background_test.dart` opens the phone pages in every appearance, at rest and scrolled. It fails if anything is painted there, or if a page stops short of either edge of the screen. Add a new phone page to it. `test/reading_edges_test.dart` does the same for the open book in both layouts, at two widths and two text sizes, and checks that no line rests under the dock. `test/reading_controls_test.dart` checks hiding and showing the controls, the clock, the keyboard, a screen reader and Back.

`test/page_tops_test.dart` opens every phone page, sheet and menu listed in `test/support/phone_pages.dart` in the running application with sample books, a 59-point status bar and a 34-point home indicator. At rest the first content must start below the title and buttons. At the end of the scroll the last content must clear the bottom bar. `page_tops_small_test.dart` repeats this at 375 by 667 and `page_tops_large_text_test.dart` at twice the text size. Each of the three has a `_light_test.dart` twin for the light appearance, in its own file so that `flutter test` runs them side by side. A final check reads the source of `lib/reader` and fails when a class builds a page that no entry opens, so add each new page to the list, or to `unopened` with the reason. That check recognizes the shared page frames. It can't see a sheet or full-screen view built from other widgets, so add those by hand.

Set `PAGE_PICTURES` to a folder to save each page at rest, scrolled and at its end, and run the `_light_test.dart` file for the light appearance.

A cover that is loading or missing shows the book's title on a plain cover. On a phone those words are part of the picture, so they keep their size at large text. The title beside the cover grows instead.

## The Perch sign-in page

On a phone, connecting to a server and signing in are one page in `lib/reader/perch`. Tablets, the TV and wide browser windows keep `ServerStep` and the two-column `AccessPage`.

- `PerchDirector` holds the clock, the step and the bird's reactions. `NativeReader` or `ReaderApplication` owns it for as long as nobody is signed in, so the picture carries on when the step changes.
- `Stage` paints everything the openings share: the glow, rays, book, idle letters and bird. An opening is one file in `perch/openings` that overrides the hooks in `opening.dart`, plus one entry in `openings.dart`. It must match the common page from `openingEnd` on. `perch_scene_test.dart` compares the pixels in light and dark.
- `OpeningOrder` in `lib/domain` decides which opening is next. The first on a device is always the first in the list. The rest are shuffled and none repeats until all have been seen. The device keeps only that order, under `signIn.openings`. A new saved key must also be added to the allow lists in `MainActivity.java` and `AppDelegate.swift`, or the apps can't read any of their settings.
- Drawing stops in the background and behind another page, and drops to about 30 frames a second once the opening is over. Reduce Motion shows the finished page and doesn't use up an opening.
- Signing in never waits for the picture. `PerchFarewell` draws the letters over Home without taking touches.
- **Scan QR code** reads the links WordPerch already makes: the reader's address, `/reader/#/setup?code=…` and `/reader/#/join?invite=…`. `scannedCode` in `lib/native/installation.dart` accepts those and nothing else, over https only. The app then asks that server for its state, so a code never carries it. A new server gets its own step before anything is remembered or created.
- The iPhone camera is `CodeScanner.swift`, which uses AVFoundation and looks for QR codes only. It runs from the tap on the button until a code is found, the page closes or the app leaves the screen. Other devices report no scanner and hide the button. The iPhone simulator has no camera: start the app with `WORDPERCH_SCAN` set to a link, and the scanner finds that link after two seconds. Device builds leave this out.

## Screen readers behind a sheet

Flutter 3.50.3 and 3.50.4 can throw `Null check operator used on a null value` in `PipelineOwner.flushSemantics` when a sheet, dialog or menu covers a page. It involves a button scrolled out of sight on the covered page, and depends on what else on that page changes in the same frames, so it comes and goes with timing. Only a phone with a screen reader or another accessibility service on runs that code. That frame's news for the screen reader is then lost. Flutter fixed it in [flutter/flutter#192724](https://github.com/flutter/flutter/pull/192724), which isn't in a stable release yet.

`SteadySemantics` in `lib/ui/steady_semantics.dart` finishes such a frame straight away, for every sheet, dialog and menu. It keeps the identity of each item, so a screen reader stays where it was. Every entry point of the reader starts with `SteadyBinding.ensureInitialized()`. `test/steady_semantics_test.dart` opens two sheets that set it off. It also fails once Flutter no longer needs the help. Delete `SteadySemantics` then.

Playwright's WebKit on Linux shows each WebGL frame only when the next one is drawn. With Reduce Motion on, a page that changes in a single frame therefore looks stale there until the next input. A plain WebGL page without Flutter does the same, so draw another frame before a WebKit screenshot, as `study_home.py` does.

## Reproduce

Run `tools/dev/flutter-review check` for a locked package restore, format check, analyzer and Flutter tests. [Build the side-by-side review](../../apps/flutter/README.md) for visual and input checks. The sample assets are versioned with their font licenses. Never commit captures, household inventory or private data.

## Notebook package boundary

Flutter 3.47.4 requires TextInputClient.onFocusReceived. The published package lacked this callback when the review pinned it. The review pins [unmodified upstream source](https://github.com/AppFlowy-IO/appflowy-editor/tree/81427fbf5bb9a744bf59d5559a1dd57c8902ecc6). Keep the lock and pin in sync. Replace the Git dependency with a tagged release once the selected SDK, browser input, keyboard and plugin tests pass. Distribution uses the [MPL 2.0](https://www.mozilla.org/en-US/MPL/2.0/) option. About → Open source licenses identifies the exact source. Retain upstream notices, make the covered source for the shipped version available, and include any changes to covered files.

The adapter in `apps/flutter/lib/ui/editor` translates a portable Paper to and from editor nodes. A Manuscript owns selection and transactions per opened note. Only the visible route may mount its editor. The archived experiments inject ReadingBlockBuilder through the optional block registry. Preserve a useful text fallback, reference identifiers and structured metadata in both directions. Test each component in a mixed document with navigation, edits and undo. Review clipboard and keyboard support on each target before enabling it for real notes. This editor dependency does not require AppFlowy Cloud, an account or a new storage service.
