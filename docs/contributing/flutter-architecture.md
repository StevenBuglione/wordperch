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
| Reader icons | `lib/ui/wp_symbol.dart` names our own 24-unit drawings. `WpGlyph` uses `path_parsing` 1.1.0 from the lockfile and caches each vector. Keep the Lucide license while any shape from it remains in the project. `flutter_svg` still renders bundled provider marks. See [Icons](#icons). Check them in `test/symbol_rule_test.dart` and `test/label_weight_test.dart`. |
| Glass | One surface of our own, `GlassSurface` in the Flutter kit, drawn by `shaders/glass.frag`. No glass package. See [the glass](#the-glass) for what was compared and why. |
| Type | Use the bundled Inter and Newsreader files. Match the source weight axis, default tracking and optical size. Apply title tracking per screen. Reader preferences and accessible text still take precedence. |
| Editor | Use [AppFlowy Editor](https://pub.dev/packages/appflowy_editor) for block editing, selection, IME and undo. WordPerch owns the versioned Paper adapter, structured study blocks and plain-text fallback. Require multiline IME, paste, keyboard, accessible selection, undo, table edits, anchored passages, export round trips and reviewed changes across platforms. Keep the server schema independent of the editor. |
| Data | Evaluate [http](https://pub.dev/packages/http) with injected transports and cancellation. Keep cookies same-origin on web and native secrets behind [secure storage](https://pub.dev/packages/flutter_secure_storage). Test [Drift](https://pub.dev/packages/drift) for per-profile durable queues, schema upgrades, browser worker availability, crash replay, conflicts and account isolation with disposable data. |
| Media and platform | Evaluate [just_audio](https://pub.dev/packages/just_audio) and [audio_service](https://pub.dev/packages/audio_service) for seek, interruption, focus, transport controls and background behavior on each supported OS. Keep platform bindings narrow with [web](https://pub.dev/packages/web) and [file_selector](https://pub.dev/packages/file_selector). Keep unsupported capabilities off the surface. |

Install a candidate when a feature exercises it. Record the tested version, platform, remaining risks and fallback with that feature. A package listing or a successful build is insufficient for native qualification.

## Nothing behind the bars

On a phone, a page's content reaches from the top edge of the screen to the bottom edge. It passes under the tab bar, the Search circle, the book player and the message box at the bottom. Only glass controls float over it. Never paint a gradient, scrim, solid band or blurred strip between a page and its bars, and never leave a safe-area gap.

The top has one exception, and it is the iPhone's own. Content fades into the page behind the clock, as it does under a native navigation bar. `ClearTop` (`lib/ui/clear_top.dart`) draws one layer over the scrolled content. It blurs what is behind the clock and the title, and mixes it with the page's own color. That color comes from the `ToneGround` or `Grounded` around the `ClearTop`, never from what scrolls under it, and is the canvas otherwise. Wrap every phone page's scroll view in it, once, and give it `clock`, the bottom of the clock area measured from its own top.

- `lib/domain/top_veil.dart` holds the numbers, measured on iOS 27.2. How much of the page stays (`near`, `wide`, `rich`) comes from the bar in Settings and from a native sheet. How it ends (`holds`, `fall`, `ends`) follows Photos on iOS 27.2: it falls evenly to nothing 155 points from the top of the screen, with only its two ends rounded, and never changes by more than 2.9 of 255 per point. Settings and Contacts end their bars at a line instead. Every WordPerch page uses the soft end, sheets included.
- It hides the same share of whatever is behind the title. In light appearance 49% of the page's brightness is left, and in dark appearance 40%, as in an iOS 27.2 navigation bar. The fade doesn't get stronger over a dark cover, and the title doesn't turn light.
- A bar title is pure black in light appearance and pure white in dark appearance (`Tones.barInk`), as on iOS 27.2. Over a solid black page the light title has a contrast of about 5, and Apple's has 5.4: the cream page is a little darker than Apple's white. `test/bar_title_contrast_test.dart` keeps the worst case above 4.5.
- The blur is stronger than in Photos (`nearBlur`), so a row of text can't be read through a title. It stays whole to 48 points below the clock and clears over the next 40 (`blurHolds`, `blurFall`). `shaders/veil.frag` draws the blur and the color together. Without shaders, a plain gradient of the page's color takes its place. Reduce Transparency gives a solid bar with a straight edge, as iOS does.
- If a real iPhone shows slow frames while scrolling, there are two ways to make the glass and the fade cheaper. Neither is built. Blurring inside `veil.frag` saves the engine's own blur, at about 60 picture reads per pixel and a fine grain of about 3.5 of 255. Sharing one copy of the page between the header buttons and the bottom bar, through one `BackdropKey`, saved at most .19 ms a frame in the simulator. It can show a wrong picture while pages change or a header fades. Compare slow frames per screen in the device report before choosing one.
- At rest a page is untouched. The fade arrives between 6 and 16 points of scrolling. With Reduce Transparency it is the page's colour, solid to a hard edge at the bottom of the bar. Increase Contrast doesn't change it. That is what iOS does.
- Never put glass inside an `Opacity`, a `FadeTransition` or anything else that fades a layer. The glass has nothing behind it there and turns into a flat grey box. Fade it with `FadedGlass`, which passes the strength to the glass, and wrap what stands beside the glass in `BesideGlass`. `GlassWatch` in `test/support/faded_glass.dart` looks at every frame of every phone tour and fails on glass in a fading layer, and on words that stay while their glass fades. Android's own change of page still fades the whole page, glass included.
- An open book has no fade while its controls are hidden. `TopBarShown` carries that, and Apple shows none without a bar either.
- `tool/glass.dart` rejects a second fade layer, and the page checks below reject any other fade at the top or bottom of a phone page. `test/clear_top_test.dart` checks the curve and that it has no visible edge.

- End a scrolling page with empty space, so its last item stops above the bar: `CollectionClearance` on pushed pages, `PhoneChrome.clearanceOf` on tab pages and `DockRoom` on Chats. Don't end it with a bottom `SafeArea`, which cuts the page off above the home bar. Use `Subpage.flowing` for the same reason.
- If words behind a pill make it hard to read, change the glass in `lib/ui/glass_look.dart`, so every page changes together. Reduced transparency makes the pills solid, and high contrast nearly so.
- A tab page's large title leaves as the page scrolls, and the same words come back small in the middle of the row, as plain words on the fade. Only buttons are glass. `SmallTitle` draws them in the page's own ink. The words don't turn light or dark with the content on iOS 27.2 either. `TopRow` (`lib/ui/top_row.dart`) draws both from one title, with the buttons held in place. The small title is centred on the row when that clears the buttons, and otherwise starts at the leading edge, as on Library and Notebook. It never overlaps a button. At large text a tab's title shrinks to fit instead of being cut, and a book's title ends in an ellipsis. `BarRow` holds this rule, a book's page uses it too, and Chats uses `PlacedTitle` with the same `titleStart`. On Search the field takes the title's place. `test/small_titles_test.dart` checks each main page at three widths and two text sizes.
- Build a tab page in `ReachTop` and pass it that row as `heading`, and anything that stays under the row, such as a search field, as `held`. Both float over the list. The builder receives their height, and the list begins with that much empty space. Notebook uses `PageTop`, which takes the same two parts. A page that draws its own controls passes neither.
- A page that opens on a cover or a picture marks its own title with `LargeTitle` and puts an `ArrivingTitle` between the buttons. The small title appears once the marked one has passed under them.
- On settings pages the title stays. A longer heading, such as a note's, leaves with the page through `RidingTitle`. In `UnderHeading` the list begins with `HeadingRoom`. A `Subpage.flowing` list takes its padding from `flowInsets` instead, with the `context` the builder receives. The page's own context doesn't know the heading's height, so the first rows would sit under the title.
- `UnderFloating` is for a header whose height isn't fixed, such as a note's title with its tabs. It measures the header, and the page beneath reads the room from `HeadingRoom.inset`. Pass `floats: false` where the header sits above the page instead. Keep one widget and change that flag when the size class changes. Two different trees would discard the open answer, scroll position or draft when a window or an iPad split is resized. `test/page_resize_test.dart` checks this.
- Controls that stay while a list scrolls have their own glass.
- A page's one main action is a button at the top right: new chat on Chats, new note on Notebook. The space beside the tabs belongs to Search on every page.
- Tapping the tab that is already open, or the clock on an iPhone, takes the page to its top through `climb` in `lib/reader/climb.dart`. It moves the first upright list in view, except in an open book, where `KeepsPlace` protects the reader's place. While the bar is folded, the first tap unfolds it.
- The clock, signal and battery turn light or dark to suit what is behind them. `ClockInk` looks at four spots on every frame it draws. A surface that isn't the page's own colour has to say what it is: `ToneGround` for a plain colour, `Grounded` with a `PictureGround` for a cover. The system allows one colour for the whole row, so `clockInk` picks the one that reads at more of the spots. Once `ClearTop` covers the clock, the appearance decides instead, dark on a light page and light on a dark one, so the clock and the title always agree.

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

`test/page_tops_test.dart` opens every phone page, sheet and menu listed in `test/support/phone_pages.dart` in the running application with sample books, a 59-point status bar and a 34-point home indicator. At rest the first content must start below the title and buttons. At the end of the scroll the last content must clear the bottom bar. A list that reaches the clock must sit in a `ClearTop` that covers it, and nothing else may fade it. `page_tops_small_test.dart` repeats this at 375 by 667 and `page_tops_large_text_test.dart` at twice the text size. Each of the three has a `_light_test.dart` twin for the light appearance, in its own file so that `flutter test` runs them side by side. A final check reads the source of `lib/reader` and fails when a class builds a page that no entry opens, so add each new page to the list, or to `unopened` with the reason. That check recognizes the shared page frames. It can't see a sheet or full-screen view built from other widgets, so add those by hand.

Set `PAGE_PICTURES` to a folder to save each page at rest, scrolled and at its end, and run the `_light_test.dart` file for the light appearance.

A cover that is loading or missing shows the book's title on a plain cover. On a phone those words are part of the picture, so they keep their size at large text. The title beside the cover grows instead.

## Answers and models on a phone

- **Tables:** `AnswerTable` keeps a table on a phone when its header and first row fit the width at the reader's text size. Otherwise it draws a list: the first column is a heading, and each other cell is a line labelled with its column ([`answer_table.dart`](../../apps/flutter/lib/domain/answer_table.dart)). An empty first cell continues the group above. Only the first row decides, so a table never changes shape while its answer arrives, and an unfinished table waits until that row is whole. Other displays keep the table in a sideways scroller.
- **Models:** the first view of the model list holds up to five models: the one in use, those used lately and the first of each other service. They stay in the services' own order, so a choice never moves a row. **More from** opens everything a service has ([`model_words.dart`](../../apps/flutter/lib/domain/model_words.dart)).
- **What a model is for:** the line under a name comes from words in the service's own description, such as "fastest" or "complex tasks". A model with no description, or with other words, shows its name alone. Don't add names of models to these rules.

The words of the AI are set in Inter and the words of the book in Newsreader, in Chats, in Ask inside a book and in a live call. `lib/reader/answers` holds the whole answer. A reference shows the chapter number, and a tap unfolds the passage under the sentence. The server may leave out the chapter's name, the sentences around a quote and a website's name. The app then shows the number, the quote alone and the site's address, and a button is only there when it has somewhere to go. A quote of more than 110 characters arrives shortened, with an ellipsis that isn't on the page.

On an iPhone the keyboard follows a finger that is dragged down onto it. The Flutter engine moves a picture of the keyboard and hides the real one, so `lib/ui/keyboard_drag.dart` holds the space for it until the keyboard has closed or come back. The engine offers this through two text input messages without a Flutter widget. Other phones close the keyboard as soon as the chat scrolls.

## The glass

Everything that floats over a page on the phone is the same material: the bar, the player, the round buttons at the top, menus and the message box. Pages use `GlassSurface`. `tool/glass.dart`, part of `tools/dev/flutter-review check`, fails when a file outside the kit blurs or bends what is behind it, so a second recipe can't appear.

### Icons

The app draws its own icons. `WpSymbol` in `lib/ui/wp_symbol.dart` names each one by what it means, and the `symbols_*.dart` files beside it hold the drawings, on a 24-unit grid with round ends. Never copy or trace Apple's SF Symbols: their licence doesn't allow them on Android or the web.

- Test a drawing by asking whether someone who has never seen WordPerch would know what it does without its name. A plain object beats an abstract mark. Judge it at real size in a 44-point circle and in a menu: Studio's `symbols` scene shows the circles, and `step=menu` shows the menu.
- `SymbolView` draws an icon and animates when its symbol changes. `SymbolMorph` follows an animation you drive. The three reading views, bookmark on and off, play and pause, and more and close change shape. Other pairs cross-fade, as every pair does with reduced motion. An icon never triggers a haptic; the control around it does.
- An icon takes its weight from the label in its row or button, so a semibold label gets a semibold icon. An icon alone is regular. `lib/ui/label_weight.dart` finds the label when the icon is painted. Pass `weight` only to override it.
- `WpGlyph` accepts a Material icon name and draws ours, using `lib/ui/symbol_names.dart`.
- `tool/symbols.dart`, part of `tools/dev/flutter-review check`, fails when a screen draws a Material icon. `tool/symbols.allow.json` lists the exceptions that are left, and their counts may only go down.

- `lib/domain/glass_tone.dart` holds the numbers. They describe the glass of **iOS 27.2**, measured from native controls in its simulator over greys, plain colours, stripes, text and book covers. Small pieces and menus have their own tone, each for dark and light appearance, and a piece between the two sizes mixes them. Measure again after a new iOS version and change the numbers there. Every page and every platform follows. The numbers for iOS 26.5 are in the history of the same file, before the commit that names 27.2.
- The glass is two layers. The first is a **wash**, the page behind blurred by 15 to 18 points and recoloured. The second is the page itself, sharp and bent near the edge, laid over the wash with a strength that depends on how bright it is. A menu shows almost only the wash. `GlassTone` keeps a curve for each: `wash`, `cover` and `detail` turn the brightness behind into the brightness shown, and `tint` says how much colour stays.
- A shader that reads the page doesn't turn it over for OpenGL. Flutter after 3.44 does that itself, although its documentation for `ImageFilter.shader` still says otherwise. Turning it over again made glass on an Android phone without Vulkan show the page upside down. `tool/glass.dart` rejects a shader that names OpenGL.
- A piece takes its tone from its shortest side: small glass is clear, large glass has more body. A shape that has to carry words over a page while it is small can set `body` itself, from 0 (small) to 1 (large).
- The bend is a round lens. It is as strong as half the piece's shortest side and reaches 51% of that distance inward. The rim is bright at the top and bottom and absent at the sides, where a thin dark line runs just outside the edge.
- Glass keeps its appearance. In dark appearance it is dark glass with white marks, over any page, and in light appearance light glass with dark marks. iOS 26.5 changed small pieces from dark to light over a bright page. iOS 27.2 doesn't, so neither do we.
- The chosen tab's pill is part of the glass, not a colour on top of it. `GlassPane.mark` places it, and the shader darkens, deepens and softens what the glass shows there. Its icon and label are blue, and the blue brightens with the page behind it, as on iOS (`ChosenTab`).
- `lib/ui/ground_sheet.dart` answers how bright the page is at a spot, from the colours each `Grounded` part of the page reports. The clock and the small titles use it to choose light or dark marks. Pixels are never read back from the screen. A cover's own colours come from a small copy of its picture. In a browser `small_picture_web.dart` makes that copy from the cover's file, because reading it from the graphics card stopped Safari for about 55 ms in the middle of a scroll. A piece's own contents are left out through `Groundless`. Something new that covers much of a page, such as a picture, needs a `Grounded` around it, or the clock won't know about it.
- `lib/ui/glass_pane.dart` draws it. With Impeller, on iPhone and on Android devices that use it, `shaders/glass.frag` runs once for the wash and once for the sharp layer. Both share a `BackdropKey`, so the second reads the page and not the first. Two other cases can't run a shader over live content (`ImageFilter.isShaderFilterSupported` is false):
  - **The WebAssembly build in Chromium and Safari** draws the same glass another way. `lib/ui/backdrop_strip.dart` draws what lies behind a piece into a small image, blurs it and gives it to the same shader. It draws that image again only when something behind the piece or the piece itself changes.
  - **The JavaScript build, which Firefox loads, and older Android devices** get one blur with the nearest simple tone, `GlassTone.plainOn`, and a drawn rim, in the same shape and size. Nothing bends. A night menu is darker there than the real glass, so that white text keeps a contrast of at least 4.5 to 1 over any page. `test/domain/glass_tone_test.dart` checks it.
- `GlassGroup` draws neighbouring pieces in one pass. Pieces in a group run together as they meet, which is how the Search circle becomes the message box. Put buttons that share a row in one group. Fade a piece inside a group with `GlassFade`. An `Opacity` around it fades only its contents, because the group draws the glass.
- Cards and lists carry no glass. A `GlassSurface` inside something that scrolls, or on another piece of glass, draws a plain fill on the phone. A control that stays in place while the page scrolls, such as a pinned toolbar, is wrapped in `FloatingControls` and keeps its glass.
- Increase Contrast and Reduce Transparency have tones of their own, measured on iOS 27.2 like the others: the `contrast` and `solid` rows of `GlassTone`. Increase Contrast makes the glass much darker, or lighter in light appearance, and keeps a faint image of the page. Reduce Transparency hides the page and leaves only a trace of its colour. It follows the switch in our settings or the iPhone's own, which `systemWantsSolidGlass` reads when the app opens and each time it comes back. A browser that reports the preference is followed too. Safari doesn't report it: Safari 27.2 on the iPhone simulator ignores `prefers-reduced-transparency`, so in Safari the reader can't follow the iPhone's switch. The switch in our own settings still works there. Both are the readable way out when white marks sit on dark glass over a white page, where the glass of iOS 27.2 has little contrast. The fade behind the clock becomes a solid band with a hard edge under Reduce Transparency. With Reduce Motion the light under a finger appears without following it and a turn happens at once.
- `PageBlur` softens a whole page behind a lifted row. It is the only other blur of live content.
- A tablet, a wide browser and TV keep the look they had.

**Why not a package.** On December 23, 2026 we compared the packages again. We need one surface in one shape family, not a widget set.

| Package | Licence | What we found |
| --- | --- | --- |
| [liquid_glass_widgets 1.32.1](https://pub.dev/packages/liquid_glass_widgets) | MIT | 214 releases in a year, about 112,000 lines and a native iOS plugin, for some 60 widgets we would not use. Its folding bar lost our player and Search in the [earlier trial](flutter-design.md#first-material-trial--289). |
| [liquid_glass_shader 0.4.1](https://pub.dev/packages/liquid_glass_shader) | MIT | Six versions and few users. Closest in size to what we need, but no merging of neighbours. |
| [liquid_glass_renderer 1.0.0-dev.3](https://pub.dev/packages/liquid_glass_renderer) | Apache 2.0 | A pre-release that depends on the preview Flutter GPU path. |

Our shader is under 150 lines and has no dependency to keep up with. `flutter test --enable-impeller` draws it on Linux.

A layer that is clipped and then faded has its own origin, and a shader sees positions from that origin. `BentGlassLayer` works the origin out from the clips above it. Without this the glass vanishes while a page fades in.

## The phone's bottom bar

The bar follows the one iPhone apps get from the system: a capsule with Home, Library, Chats and Notebook, a separate Search circle, and the book being read in a capsule above both. The sizes were measured from a native SwiftUI sample on a 402 by 874 point screen, open and folded, and `test/domain/phone_tab_places_test.dart` keeps every piece within one point of them.

| Piece | Open | Folded |
| --- | --- | --- |
| Tabs | 290 × 62 at 21, 791 | a 48 circle at 28, 798 |
| Search | a 62 circle at 319, 791 | a 48 circle at 326, 798 |
| Book player | 360 × 48 at 21, 735 | 234 × 48 at 84, 798 |
| Selected tab | 83.7 × 54 for Home, four points inside the capsule. A tab with a longer label is wider | |

- `PortraitDock` (`lib/reader/portrait_dock.dart`) holds the places. `TabRow` (`lib/ui/phone_tab_places.dart`) divides the capsule between the tabs by the width of their labels, and neighbours overlap to fit, as on iOS 27.2. Change numbers there, not in a widget.
- `PhoneTabs` (`lib/ui/phone_tabs.dart`) draws the tabs and Search. The selection slides on a spring and stretches with its speed. A touch lifts a clear lens over the tab under the finger at once. Sliding carries it along, and lifting the finger opens the tab under it.
- Glass under a finger swells by 16 points on its longest side, with everything on it, and leans a little toward a finger that moves away. `GlassPress` holds the measurements from iOS 27.2 and `GlassHold` runs the springs. Pieces taller than 64 points, such as menus, stay as they are. In the tab bar a quick tap still rises all the way before it settles (`finishes`), so the clear lens is seen moving to the tab, as it is on iOS. Reduce Motion turns it off.
- `ScrollingPhoneBar` (`lib/reader/phone_bar.dart`) folds the bar while the page scrolls down. First the bar shrinks under the finger, evenly around the middle of the tab row, to .955 of its size over 60 points (`DockScroll.run`, `squeezed`). Then it folds. That is measured on iOS 27.2. A finger lifted earlier lets the bar spring back. That part is ours, because it wasn't recorded natively. One spring moves all three pieces, and turning back mid-way starts from where they are, at the speed they have.
- On a chat, the Search circle grows into the message box and the tabs tuck into a 50 point circle, on the same glass.
- With Reduce Motion the pieces change places at once. The labels keep their size at large text, as the system's do, and the page's text grows around them.

## Sizes, corners and springs

The kit's numbers live in `lib/ui/tokens.dart`. Colors live in `lib/ui/tones.dart`, and the glass in `lib/ui/glass_look.dart`. On a phone every page uses this one short list:

| What | Names | Values |
| --- | --- | --- |
| Text | `PhoneText` | 34 page, 28 title, 22 heading, 20 lead, 17 body, 15 second, 13 note, 10 tab: Apple's own text styles |
| Corners | `UiCorner` | 8 small, 12 cell, 18 card, 20 lifted, 24 group, 26 menu, 32 sheet, 37 full sheet, 40 floating. An open menu on a phone has 31 (`MenuDrop.corner`) |
| Edges | `UiEdge` | 20 for a page's words, 16 for its groups |
| Movement | `UiMotion.phone`, `UiSpring` | 140, 180, 220, 260, 320 and 420 ms, and the springs below |
| Danger | `Tones.danger` | One red for each appearance |

- `text(…, 16, phone: PhoneText.body)` gives the phone its size and leaves tablet, web and TV with theirs. `onPhone(context, UiCorner.card, 16)` does the same for any other number.
- `motion` moves a phone in the nearest of the six lengths. Much shorter or longer times, such as a slow glow, stay as written.
- Covers, icons, album art and letters drawn as a picture grow with their own size, so the list doesn't apply to them. Neither does text whose size the reader chose. The scenes in `lib/ui/cards` keep their own type.

`test/phone_look_test.dart` opens every page in `test/support/phone_pages.dart`, scrolls through it, and names the source line of anything outside the list. Add a new page there. Its two short lists name the drawings that are left out and why.

| Spring | Moves |
| --- | --- |
| `fold` | The bar as it folds and unfolds. `PortraitDock` lets the widths run ahead of the way down, as on iOS 27.2 |
| `slide` | The chosen tab |
| `press`, `follow` | A tab under a finger |
| `touch`, `release` | Glass swelling under a finger, and letting go |
| `turn` | The message box changing shape |
| `lower` | A sheet closing, without a bounce |
| `sheet` | A sheet opening |

- `SpringCurve` turns a spring into a curve with its own length, for a route or an animation that takes a curve.
- On a phone a menu opens through `openMenu` and `GrowingMenu` (`lib/ui/growing_menu.dart`). It swells out of its button as a drop of glass and draws back into it. `MenuDrop` (`lib/domain/menu_drop.dart`) holds the drop frame by frame: the body, the tip still on the button, how far the two melt together, and how blurred the glass, the choices and the button's icon are. The numbers come from recordings of a native menu of 250 by 188 points on iOS 27.2. Menus of other sizes follow the same rule without a recording of their own. Opening takes 480 ms and closing 500.
- `GrowingGlass` draws the glass. The choices and the icon are pictures while they move, so `shaders/drop.frag` can bend them at the edge (`lib/ui/glass_ink.dart`). A menu at rest is ordinary widgets again. The icon's picture is taken in the first frame and the choices' one frame before they start to show (`MenuDrop.writes`). The rows themselves are built in the third frame, after a light one, or in the first when a screen reader or switch control is on. The accessibility tree hears about them once the menu rests, because telling it costs as much as building them. The simulator always keeps that tree on; an iPhone does so only for VoiceOver, Switch Control or Speak Screen, so compare menu timings with that in mind. In the first the glass is still exactly the button, so nothing is missing, and building everything at once made that frame late in the simulator. The first glass button on screen loads that shader and draws it once out of sight (`ShaderSource.rehearse`), because a phone compiles a shader the first time it is drawn, and that held the first menu up for a fifth of a second in the simulator.
- A round or joined glass button turns into the menu: the menu lies over the button and the button is gone until the drop is back (`MenuSource`). This holds for glass up to 132 points wide. A menu from a row, or from a button without glass, opens beside it without a tip. The model list on Chats opens this way too. The page isn't dimmed, because iOS 27.2 doesn't dim it. With Reduce Transparency it still is, and the drop has no tip. Tablets and TV keep the earlier reveal.
- `settingsBounds` starts a full sheet, such as Settings, at the bottom of the clock area: 62 points on a 402 by 874 iPhone. Its title and close button are centered 38 points below that. Both follow a native sheet on iOS 27.2, and `test/settings_sheet_test.dart` keeps them. `FullSheet` also tells `ClearTop` that the page starts there on purpose, so the fade reads nothing from above or beside the sheet (`test/sheet_fade_test.dart`).
- With Reduce Motion, menus fade in place and sheets appear at once. An iPhone reports that setting as `MediaQueryData.reduceMotion`, not `disableAnimations`. `AccessibleInterface` joins the two, so read `MediaQuery.disableAnimationsOf` as before.
- `Haptics` (`lib/ui/haptics.dart`) names each touch feel by what it means: `selection` for a new row or value under the finger, `press` for a main button, `open` when a hold or a menu opens, `set` when something is switched, pinned or removed, `limit` at the end of a range, `success` when something is saved or finished, and `warning` when something is refused. `step` picks `selection` or `limit` for a value in a range. Two feels asked for together become one. `openMenu` already plays `open`, so a page doesn't add its own. Never play one while a page scrolls, or for something the reader didn't do. `tool/haptics.dart` stops other files calling `HapticFeedback`. iOS and Android leave feels out when the person has turned touch feedback off.
- A button that opens a menu takes `menu: true` (`Press`, `circle`, `action`, `PhoneRow`), so a hold opens the same menu as a tap. Give a list row `onLongPress` with `showLiftedMenu`. `HoldSlide` (`lib/ui/hold_slide.dart`) then follows the same finger: sliding marks a row, letting go picks it, and letting go outside picks nothing and leaves the menu open, as on iOS 27.2. A tap outside then closes it. It finds rows wrapped in `MenuChoice` or `SlideRow` inside a `SlideArea`. `HeldBar` opens the book's card upward from the mini player, and `HeldBar.below` opens it downward from a pill at the top. A hold is never the only way to an action. The tab bar has no hold menu, because pressing and sliding there moves the glass between tabs.
- Holding the bar above the tabs opens a card for the book being read (`lib/reader/held_bar.dart`). Carrying on upward opens the book from the card. `LiftedPlayer` draws the listening player on its way up, for both a hold and a pull, and `ReaderRoute.carried` tells the page how much of it was already showing.
- Corners that belong to the glass, menus and sheets are superellipses, like Apple's.

`test/domain/menu_drop_test.dart` compares the drop with Apple's recorded frames. `test/menu_growth_test.dart` checks that a menu starts at its button, fits its choices, taps once and only fades with Reduce Motion. `test/dock_squeeze_test.dart` covers the bar shrinking before it folds.

## The Perch sign-in page

On a phone, connecting to a server and signing in are one page in `lib/reader/perch`. Tablets, the TV and wide browser windows keep `ServerStep` and the two-column `AccessPage`.

- `PerchDirector` holds the clock, the step and the bird's reactions. `NativeReader` or `ReaderApplication` owns it for as long as nobody is signed in, so the picture carries on when the step changes.
- `Stage` paints everything the openings share: the glow, rays, book, idle letters and bird. An opening is one file in `perch/openings` that overrides the hooks in `opening.dart`, plus one entry in `openings.dart`. It must match the common page from `openingEnd` on. `perch_scene_test.dart` compares the pixels in light and dark.
- `OpeningOrder` in `lib/domain` decides which opening is next. The first on a device is always the first in the list. The rest are shuffled and none repeats until all have been seen. The device keeps only that order, under `signIn.openings`. A new saved key must also be added to the allow lists in `MainActivity.java` and `AppDelegate.swift`, or the apps can't read any of their settings.
- Drawing stops in the background and behind another page, and drops to about 30 frames a second once the opening is over. Reduce Motion shows the finished page and doesn't use up an opening.
- Signing in never waits for the picture. `PerchFarewell` draws the letters over Home without taking touches.
- **Scan QR code** reads the links WordPerch already makes: the reader's address, `/reader/#/setup?code=…` and `/reader/#/join?invite=…`. `scannedCode` in `lib/native/installation.dart` accepts those and nothing else, over https only. The app then asks that server for its state, so a code never carries it. A new server gets its own step before anything is remembered or created.
- The iPhone camera is `CodeScanner.swift`, which uses AVFoundation and looks for QR codes only. It runs from the tap on the button until a code is found, the page closes or the app leaves the screen. Other devices report no scanner and hide the button. The iPhone simulator has no camera: start the app with `WORDPERCH_SCAN` set to a link, and the scanner finds that link after two seconds. Device builds leave this out.

## The reading controls on a phone

Focus, Listen and Page share four glass circles on an upright phone: Close, Bookmark, the view button and More. Tablets, wide browser windows, the TV and a phone held sideways keep their own bars.

- `CornersHost` (`lib/reader/corners/host.dart`) sits above the view in `ReadingPage`. It keeps the same widget tree in all three views, so the view button's motion carries on while the page behind it changes. Don't wrap it differently for one view.
- `CornerRoom` (`corners/room.dart`) is the only place that knows where the circles are. The text's top and bottom room, the scrubber and the first-time line all read it.
- `ViewButton` splits into two more circles. `DropSplit` in `lib/domain` holds the shapes, and one `GlassPane` draws them all so that they join and part as one piece of glass. The names come out only after the circles have parted. The owner approved this timing and order on 2026-12-24, so change them only to fix a fault.
- The corners take their light or dark glass from the page's theme, and in Focus from the same colours as the canvas.
- In Focus, tapping plays and pauses, a sideways swipe moves by a sentence, dragging up or down changes the speed, and holding pauses until the finger lifts. Screen readers get the same actions by name.
- `PlacePill` (`corners/place_pill.dart`) is the glass at the top in all three views. In Focus and Page it says the book's title and, under it, the chapter's number and what is left. A chapter without a number shows its name, and the name shortens before the time does. In Listen the title already stands under the cover, so the pill only says the minutes left. The pill only ever says where the reader is.
- Tapping the pill opens the book page over the reader, growing out of the pill (`GrownFrom`). `OverReader` saves the place first and pauses Focus, while Listen keeps playing. Going back, or choosing Resume, returns to the same word. Holding the pill opens `HeldBar.below`, the card the mini player also uses, growing downward.
- `Reach` blocks touches on hidden circles but leaves them to screen readers and switch control.

`test/view_split_test.dart`, `test/reading_controls_test.dart`, `test/place_pill_test.dart` and `test/held_below_test.dart` cover these.

## The book page on a phone

The Page view is measured from Apple Books on iOS 27.2 at 402 by 874 points. Tablet, desktop web and TV keep their own page.

- `PageShape` (`lib/reader/page_shape.dart`) turns the marks in `TextBlocks` into spacing, indents and hyphens. The page numbers, the place in the book and the drawn text all come from the same `PageLayout`. A heading shrinks until its longest word fits the column, and a long word in the text breaks with a hyphen, even with hyphenation off.
- `BookPages` (`lib/reader/book_pages.dart`) counts every chapter's pages in short slices while nothing moves. Until it has counted them all, the total is an estimate and says "about". The counts are kept per book and text size under `reader.pages`. `pageOf` returns null rather than an estimate.
- `BookTurner` (`lib/reader/book_turner.dart`) decides which page comes next, across chapters too. `PagesBeside` keeps the neighbouring chapters laid out, and `ReadingSession.load` takes such a layout as `ready`, so the page that arrives is the one that was already on screen.
- `PageTurner` (`lib/reader/page_turner.dart`) moves the pages. One number says where the turn is: 0 at rest, up to 1 toward the next page and down to -1 toward the one before. The reading place changes as soon as the finger lets go, and the number is shifted by one page while the spring finishes. A touch can therefore catch any turn, and a second flick turns one page more. `TurnMotion` holds the rule for letting go.
- Curl is `shaders/curl.frag`, drawn on a picture of the page that is taken once per turn. `CurlShape` works out the fold so that the paper's edge stays under the finger. The shader is drawn once out of sight before it is needed, as the menus' shader is. Its speed on an iPhone hasn't been measured yet.
- A tap changes the page at once, with no movement, in Slide, Curl and Fast Fade. `PageZone` (`lib/domain/page_zones.dart`) gives the next page the right 40% of the screen and the previous page the left 25%. The middle shows or hides the controls. With the controls showing, a tap that turns the page also puts them away. `BookTurner` queues taps, so ten quick taps are ten pages. A touch that holds a moving page only catches it. `OwnTap` marks what keeps its own taps, such as a footnote or the end of the book.
- In Scroll, `BookScroll` (`lib/reader/book_scroll.dart`) joins the chapters above and below onto the same scroll. The chapter at the top of the page is the one being read. Crossing into it changes only the reading place, so no line moves. Tablet, desktop web and TV keep `ChapterScroll`, one chapter at a time.
- With Reduce Motion every turn is a fade.
- `WritingDirection` reads the direction from the text, because an edition doesn't record it. A book in Hebrew or Arabic turns the other way, by finger and by tapping.
- Turning or scrolling past the end of a chapter asks the server to count it as read, as Focus and Listen do. The server checks the reading record, so a jump or a quick flick through doesn't count. Going back never asks. A chapter the server doesn't count stays unmarked in Contents, without a message.
- A chapter simply ends on a phone. Crossing into another chapter saves the reading place at once (`keepPlace`). Only the last chapter has an ending, a page of its own with The End and Finish the book, and the page numbers are left out there. Nothing marks the book finished until that button is pressed. Tablet, desktop web and TV keep the buttons at the end of each chapter.

`test/page_turn_test.dart`, `test/page_taps_test.dart`, `test/book_scroll_test.dart`, `test/page_selection_test.dart`, `test/page_whole_lines_test.dart`, `test/page_shape_test.dart` and `test/book_pages_test.dart` cover these.

## Screen readers behind a sheet

Flutter 3.50.3 and 3.50.4 can throw `Null check operator used on a null value` in `PipelineOwner.flushSemantics` when a sheet, dialog or menu covers a page. It involves a button scrolled out of sight on the covered page, and depends on what else on that page changes in the same frames, so it comes and goes with timing. Only a phone with a screen reader or another accessibility service on runs that code. That frame's news for the screen reader is then lost. Flutter fixed it in [flutter/flutter#192724](https://github.com/flutter/flutter/pull/192724), which isn't in a stable release yet.

`SteadySemantics` in `lib/ui/steady_semantics.dart` finishes such a frame straight away, for every sheet, dialog and menu. It keeps the identity of each item, so a screen reader stays where it was. Every entry point of the reader starts with `SteadyBinding.ensureInitialized()`. `test/steady_semantics_test.dart` opens two sheets that set it off. It also fails once Flutter no longer needs the help. Delete `SteadySemantics` then.

Playwright's WebKit on Linux shows each WebGL frame only when the next one is drawn. With Reduce Motion on, a page that changes in a single frame therefore looks stale there until the next input. A plain WebGL page without Flutter does the same, so draw another frame before a WebKit screenshot, as `study_home.py` does.

## Reproduce

Run `tools/dev/flutter-review check` for a locked package restore, format check, analyzer and Flutter tests. The tests run twice. The second pass uses Impeller and runs only the tests that draw glass with its shader. Give such a test `@Tags(['impeller'])` and no `skip` of its own. A plain `flutter test` skips it and says why. In the check it fails if Impeller is missing. [Build the side-by-side review](../../apps/flutter/README.md) for visual and input checks. The sample assets are versioned with their font licenses. Never commit captures, household inventory or private data.

## Notebook package boundary

Flutter 3.47.4 requires TextInputClient.onFocusReceived. The published package lacked this callback when the review pinned it. The review pins [unmodified upstream source](https://github.com/AppFlowy-IO/appflowy-editor/tree/81427fbf5bb9a744bf59d5559a1dd57c8902ecc6). Keep the lock and pin in sync. Replace the Git dependency with a tagged release once the selected SDK, browser input, keyboard and plugin tests pass. Distribution uses the [MPL 2.0](https://www.mozilla.org/en-US/MPL/2.0/) option. About → Open source licenses identifies the exact source. Retain upstream notices, make the covered source for the shipped version available, and include any changes to covered files.

The phone's notebook pages don't use this editor. [Why, and how they save](../v2.0/intelligence/notebook.md#on-the-phone).

The adapter in `apps/flutter/lib/ui/editor` translates a portable Paper to and from editor nodes. A Manuscript owns selection and transactions per opened note. Only the visible route may mount its editor. The archived experiments inject ReadingBlockBuilder through the optional block registry. Preserve a useful text fallback, reference identifiers and structured metadata in both directions. Test each component in a mixed document with navigation, edits and undo. Review clipboard and keyboard support on each target before enabling it for real notes. This editor dependency does not require AppFlowy Cloud, an account or a new storage service.
