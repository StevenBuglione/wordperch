# Flutter design and review plan

[Design objective #288](https://github.com/StevenBuglione/wordperch/issues/288) tracks design review. This is a working agreement. The delivery record below separates the first implementation from future acceptance criteria.

**First decision**  Can the phone bar become a player and return without losing the reader’s place, even on the iPhone web app? Prove that in one real Flutter journey before redesigning the rest of the app.

[Studio objective](https://github.com/StevenBuglione/wordperch/issues/282) · [Open PR #287](https://github.com/StevenBuglione/wordperch/pull/287) · [Apple design system](https://developer.apple.com/videos/play/wwdc2025/356/) · [Apple Liquid Glass](https://developer.apple.com/videos/play/wwdc2025/219/)

## Start from the real application

The remote main branch was at `d8310a226` when reviewed. [Studio at 0f86d0524](https://github.com/StevenBuglione/wordperch/blob/0f86d0524/docs/contributing/studio.md) includes four commits beyond that revision. Resolve the Studio review first. Develop on its reviewed base if the merge is pending, then reconcile with main once. Keep the old visual design as a reversible comparison until individual replacements are approved.

The new Studio already runs `ReaderApplication` against disposable data. It has hot reload, a gallery, a component catalog, five journeys, manual takeover, comparison and replay links. Extend it. Keep HTML studies as private reference evidence. No second Flutter demo app, routing framework, state library, backend work or native rewrite is proposed.

## A design conversation that produces a reproducible change

1. **Set up a scene.** Pick the display, journey, step, theme, type size, accessibility and input. Capture the current Flutter view. In the local review host, attach the corresponding Apple recording, including the screen scale and useful time range. Use a private reference that shows the full gesture on phone and tablet. Include finger travel in the time window.
2. **Point to the problem.** Add a pause control for the specific transition under review. Inspect before, quarter, halfway, three quarters, settled and cancelled states. Provide a slow replay plus actual-speed replay. Let a reviewer pin a location and say what feels wrong. The host drives a real gesture or an injected presentation clock. Keep the network, speech and reading clocks independent.
3. **Change one decision.** Use temporary, typed, bounded overrides for the affected role, such as the active tab lens, title tracking or player spacing. Capture A and B. Compare at equal size, then take over and use each version. Show which other screens consume the changed role. Real scrolling and input decide the winner.
4. **Keep the result.** Promote the chosen values to the kit, clear overrides and replay from a fresh launch. Save the approved component states, journey and selected motion checkpoints with their revision. Delete losing variants. A new default must still work with user preferences.
5. **Review on hardware.** A hot reload is the fastest design loop. A versioned private Preview build is the device loop. Show its revision outside the reading canvas and keep the last good build available. Use the iPhone Home Screen PWA and separate BRAVIA Preview. Check an actual iPad at both orientations before calling tablet behavior final.

**Example feedback**  “On the iPhone, at halfway through the downward scroll, the chapter disappears before Search separates. Keep the chapter legible until the new bar settles.”

The proposed feedback link adds a build revision, component, transition phase, input and variant to the existing synthetic setup link. Only allowlisted values may travel in it. Store private annotations locally. Never put a book identifier, title, query, cover, account, draft or device address in an exported link.

**Two data sources, one rendering path.** Public Studio and automated tests use deterministic synthetic fixtures. Privately, open the same Flutter widgets through a separate local review launch with the owner’s cached Kavita thumbnails, local opaque aliases and illustrative progress. Keep private art out of the Studio bundle, screenshots in Git, public issues and test output. Use Preview for the live library. No account credentials in Studio, and no access to the household database from design tools.

## What the first Flutter review must show

| State | Behavior to approve |
| --- | --- |
| Reading only | Home, Library, Ask when permitted, Notebook and Search in one connected bar. Large phone title and profile. No empty transport. Preserve the optional resume shortcut for people who enabled it. |
| Listening | A genuine active or paused session gets a single transport above the bar. It takes precedence over the resume shortcut. A title and chapter stay visible. Starting playback always takes an explicit action. |
| Scrolling | Only the active vertical page can minimize the bar. Horizontal shelf swipes, keyboard inset changes, bounce at an edge and programmatic restoration cannot trigger it. The selected destination contracts left, Search moves right and the transport settles between them. Give the bar separate collapse and return thresholds to avoid flicker. |
| Searching | One Search destination. Keep the original tab, query, focused result and shelf offsets. When Search is current, the leading control returns to the previous destination. Avoid duplicate Search controls or a second search history. |
| Expanding | The same jacket travels into the player. The title and controls settle once. Pause stays geometrically centered. A short pull reverses, a committed pull returns to the same compact or expanded bar. Back closes the top layer once. |
| Multitasking | Rotate, resize, open a citation or type in Notebook. Preserve the current book, draft selection and audio cursor. A dock never competes with the composer or keyboard. |
| Unavailable | Respect restricted Ask, optional Authors and Series, custom order, disabled labels, inaccessible books and missing art. Stop and clear playback on account change. Never show stale or private material on a shared screen. |

Reference measurements at the 402 × 874 phone size are approximately a 20-point side margin, a 62-point bar and a 48-point transport with an 8-point gap. These are starting geometry for that capture. Fit to safe areas, type and content elsewhere. Use the Music recordings for interrupted pulls and restoration, TV for contextual actions and Books for the reading controls. Reference media stays private.

## The material decision

The [Flutter shader filter API](https://api.flutter.dev/flutter/dart-ui/ImageFilter/ImageFilter.shader.html) requires Impeller. Test support with `ImageFilter.isShaderFilterSupported`. WebAssembly does not unlock that API. A shader drawn over a known texture is a different operation from filtering arbitrary live content behind a control. [Flutter explains the distinction](https://docs.flutter.dev/ui/design/graphics/fragment-shaders).

| Candidate | Why consider it | Decision |
| --- | --- | --- |
| [liquid_glass_widgets 1.31.0](https://pub.dev/packages/liquid_glass_widgets/versions/1.31.0) · [MIT](https://pub.dev/packages/liquid_glass_widgets/license) | Minimizing navigation, inline accessory, movable selection and lighter rendering options. The declared SDK floor fits Flutter 3.47.4. | Trial first behind a private integration. Its [minimizable bar](https://pub.dev/documentation/liquid_glass_widgets/latest/widgets_surfaces_glass_tab_bar/GlassTabBar/GlassTabBar.minimizable.html) needs a test for five connected tabs becoming two endpoints and a player. Search must not appear twice. |
| [liquid_glass_shader 0.4.1](https://pub.dev/packages/liquid_glass_shader) · [MIT](https://pub.dev/packages/liquid_glass_shader/license) | Refraction, blur and opaque modes. Smaller integration surface if we need our own geometry. | Second choice if the complete bar cannot meet the behavior contract. |
| [glass 3.0.1](https://pub.dev/packages/glass) · [BSD-3-Clause](https://pub.dev/packages/glass/license) | Simple material effect with blur and tint fallback. | Reference for the cost of a simpler implementation. |
| [liquid_glass_renderer 1.0.0-dev.3](https://pub.dev/packages/liquid_glass_renderer) · [Apache 2.0](https://pub.dev/packages/liquid_glass_renderer/license) | Advanced shape blending. Full rendering depends on the preview Flutter GPU path. Web uses an imitation. | Defer. The dependency and renderer risk is too high for the first pass. |

**Decision test.** Compare WordPerch’s own bounded blur, tint and rim treatment with the first candidate on the same bar. Test full and reduced motion, legibility over light and dark covers, first interaction, reverse drag, held remote input, web Wasm and JS fallback, and a native profile build. Measure before choosing. If the package handles optics but distorts the gesture or focus path, keep our layout and use only the surface. If it brings no clear benefit, retain the Flutter baseline. Pin at most one additional glass package, keep its notices, record the reason and re-run the same comparison before upgrades. Check the release bundle for shader assets and offline startup. See the trial record below for the first web result.

**Three render paths, one layout.** Use optical glass only where supported and fast. Make the PWA treatment excellent with bounded frost, directional edge light, a responsive highlight and the existing softly colored cover field. Use opaque tonal controls for reduced transparency or slower hardware. Do not change target size, label contrast or gesture behavior between paths. Avoid whole-screen readback and repeated live blurs on scrolling covers. Share [backdrop filters](https://api.flutter.dev/flutter/widgets/BackdropFilter-class.html) only when their inputs and bounds permit. Never blur the reading page or editor body as decoration.

### First material trial · #289

On Flutter 3.47.4 a separate Wasm build of `liquid_glass_widgets` 1.31.0 exercised `GlassTabBar.minimizable` with the five destinations in order, Home selected, a title in `bottomAccessory` and an explicit minimize and restore action. In Chromium this configuration collapsed to the Home control alone. We need the active destination, transport and Search to stay usable together. This result concerns that configuration only. It does not establish the package's performance on a phone.

[GlassSurface](../../apps/flutter/lib/ui/glass_surface.dart) clips sampling to the control. In the dark portrait phone layout the dock uses a shorter blur than controls above print or covers so the artwork stays visible when it scrolls under the tabs. The dock blends a tinted blur with a small amount of the original image. The compact buttons use the tab material. The mini player uses a longer blur with less unfiltered detail so shelf titles stay behind the chapter caption. Both treatments use one backdrop filter per surface. Solid and high contrast remove backdrop sampling.

[GlassTabs](../../apps/flutter/lib/ui/glass_tabs.dart) keeps one focus and press target per destination. On the dark glass phone bar [PhoneTabTrack](../../apps/flutter/lib/ui/phone_tab_track.dart) moves a lens over the symbols and labels. Only the portions inside its rounded edge take the accent and magnification. A held slide previews, release selects and cancellation returns. Tapping across screens keeps the same dock mounted. A second tap continues from the current position and size. Reduced motion skips the lift and snaps to whole destinations.

[PhoneBar](../../apps/flutter/lib/reader/phone_bar.dart) uses one reversible 350 ms transition for a docked session. [DockScroll](../../apps/flutter/lib/reader/dock_scroll.dart) measures vertical drag travel for each route independently. The controls contract once the drag has traveled 32 points and the page has scrolled more than 48 points. Reversing by 16 points, returning to the start or tapping Navigation restores them. Programmatic scrolling and keyboard changes do not trigger contraction. Book details and collection pages observe the scroll on their own route. The underlying shelf keeps its position.

[PhoneTabFold](../../apps/flutter/lib/ui/phone_tab_fold.dart) uses the selected destination and Search as the two ends of the compact bar. Labels fade as the surfaces separate. The player narrows before descending, keeping the controls on both sides reachable. The same animation runs backwards from its current progress on a reversal. Reduced motion goes directly to the requested position.

During a lift, [PhoneTabGlass](../../apps/flutter/lib/ui/phone_tab_glass.dart) uses a clipped [matrix filter](https://api.flutter.dev/flutter/dart-ui/ImageFilter/ImageFilter.matrix.html) centered in the selection’s own coordinate space. It magnifies the underlying artwork by up to 26%. The artwork enlarges uniformly. At rest the extra backdrop filter leaves the tree.

[PhoneTabInk](../../apps/flutter/lib/ui/phone_tab_ink.dart) enlarges the symbol and label with the track and bends their strokes near the moving edge. It paints only that small foreground into a local texture. Each shift updates a [triangle mesh](https://api.flutter.dev/flutter/dart-ui/Canvas/drawVertices.html) while reusing the texture. A change to the label, layout or pixel density clears the texture. The centered label and children requiring compositing use normal painting. The rim draws last. The press target suppresses its own pointer highlight while the selection passes over it, preserving keyboard focus. Color separation at the edge and device performance remain open for [#294](https://github.com/StevenBuglione/wordperch/issues/294).

[Workspace](../../apps/flutter/lib/reader/workspace.dart) owns a [listening dock](../../apps/flutter/lib/reader/listening_dock.dart) for just this signed-in session. Minimize transfers the existing reader and controller. Expansion takes them back. Opening another book first pauses and saves the parked reader. A failed save holds the paused session for retry. Closing the workspace tears down the parked session. The [interactive route](../../apps/flutter/lib/reader/player_pull.dart) drives the transition from drag progress and handles cancellation. For an upward drag on a portrait phone, [PlayerLift](../../apps/flutter/lib/reader/player_lift.dart) keeps the jacket under the finger until release. Its preview and the open stage share [listening metrics](../../apps/flutter/lib/reader/listening_layout.dart) and [transport controls](../../apps/flutter/lib/reader/listening_controls.dart). Only the active surface accepts focus, taps or accessibility actions. A cancelled lift leaves the session in the dock. Studio drives the upward gesture through Flutter pointer events and the downward gesture through the reader route. Only the [Studio driver](../../apps/flutter/lib/studio/driver.dart) and review host expose phase selection.

## Engineering ownership

Use the reviewed [Flutter architecture](https://github.com/StevenBuglione/wordperch/blob/0f86d0524/docs/contributing/flutter-architecture.md) and [Flutter’s guidance on separating views and state](https://docs.flutter.dev/app-architecture/recommendations). Extend the existing kit as the first journey requires it. Do not build an entire speculative library.

| Responsibility | Existing location under apps/flutter/lib | Change and guardrail |
| --- | --- | --- |
| Theme and accessibility | `ui/tokens.dart`, `tones.dart`, `typography.dart`, `access_scope.dart` | Name roles for navigation, editorial titles, body, controls, captions and reading. Set spacing, optical insets, radius, elevation and text metrics once. Resolve actual values from constraints, accessibility, palette and input. Never persist a package enum. |
| Glass | `ui/glass_surface.dart`, `ui/glass_tabs.dart` | Keep one WordPerch surface interface. Confine third-party rendering imports to an internal adapter. Use a regular, clear or solid treatment by role. Limit clear glass to sparse controls on reliably dark imagery. No blanket replacement of ordinary panes. |
| Symbols | `ui/wp_symbol.dart`, `ui/wp_glyph.dart`, `ui/navigation_mark.dart` | Keep existing icon identifiers usable. Add semantic roles and optical variants. Use filled, balanced tab symbols and lighter toolbar strokes. Draw original book-specific symbols when needed, with matched alignment and weight. Keep brand artwork outside the interface. |
| Motion and input | `ui/motion.dart`, `ui/press.dart`, `ui/reader_slider.dart` | Define transitions by purpose. One progress value drives shape, position and opacity in each coordinated transition. Widgets own focus, ticker, drag and cancellation. Domain state changes only on commit. |
| Layout | `ui/adaptive.dart`, `presets.dart`, `reader/workspace_frame.dart` | Derive a small set of layout decisions from usable constraints, insets, text scale, keyboard and explicit input. Retain one content tree when chrome moves. Audit the existing width-based TV fallback. A 1920 px desktop never acquires display privileges or remote behavior from width. |
| Destinations and search | `reader/workspace.dart`, `primary_bar.dart`, `destinations.dart`, `navigation.dart`, `search/search_route.dart` | Keep the existing Navigator, retained tabs and route identities. Derive the selected visual item from navigation state. Search can look like a fifth tab while remaining the existing search flow. Use the previous destination on return. Preserve account and activity access even when the sidebar is closed. |
| Narration | `reader/listen_view.dart`, `listen_controller.dart`, `reading_page.dart`, `reading_session.dart`, `resume_strip.dart` | A normal exit releases the Listen controller and the reading session. Explicitly distinguish minimizing, leaving the reader and ending playback. Give a minimized session one account-scoped owner above those views. Never hold a disposed reading session, run two speakers, double-save position or change the current background-pause policy. |
| Features | `reader/`, `ui/editor/`, `domain/`, `data/` | Compose with small widgets. Keep business rules, connection state and storage out of the kit. Use existing injection and narrowly scoped listeners. Preserve AppFlowy’s editor instance, selection and undo when switching layouts. |
| Review | `studio/`, Studio host and tests | Studio injects fixtures and exposes review controls. A production screen must not import Studio, reference recordings or archived experiments. Extend dependency checks to reject glass package imports outside its adapter. |

**Component definition of done.** Each shared component has a named owner, typed inputs, events and accessibility semantics, a catalog example using the actual widget, and tests for supported states. A second use should share meaningful behavior or appearance. Keep feature-specific logic local. Avoid a single adaptive widget with dozens of flags. For example, the tab group receives visible destinations, current selection, accessory state and callbacks. It knows nothing about accounts, routes or book fetching.

**Upgrade strategy.** Keep Flutter 3.47.4 and the existing lockfile as the trial baseline. Evaluate a renderer upgrade separately from visual changes. Keep the package-free treatment usable and preserve attribution. Retire superseded code once the replacement passes its journey. An experiment must have a named decision and removal point.

## Visual language

- **Color and composition.** Start with the last book only. A crisp centered jacket has priority over every effect. Reuse `CoverLight` for a low-resolution background, clamp brightness and saturation around type, and fade to a quiet reading surface. Keep Continue Reading and Recently Added separate. Use artwork, spacing and type to establish hierarchy. Test missing, late, near-white, red, low-light, long-title and square artwork.
- **Typography.** Use the platform system face on Apple targets where available and verified. Keep bundled Inter as the controlled cross-platform face and Newsreader for long-form editorial text. Preserve reader type preferences. Inspect actual rendered weights, baselines, line breaks, numerals, diacritics and fallback glyphs at 1×, 2× and 3×. Test both long localizations and right-to-left layout. Never scale the entire toolbar down to hide overflow.
- **Icons.** The first proof sheet should show Home, Library, Ask, Notebook, Search, sidebar, Back, More, Resume, bookmark, chapters, X-Ray, display, play, pause and skip in context. Compare 17, 20, 24 and 28 point renderings plus TV sizes. Check silhouette, stroke, negative space, optical centering and selected state. Use [Apple’s symbol principles](https://developer.apple.com/sf-symbols/) as visual guidance. Keep artwork portable and licensed for each platform.
- **Movement.** Start with 90–140 ms presses, 200–260 ms tab and search changes, 240–320 ms panels, 320–440 ms player transitions and 380–460 ms cover travel. Direct manipulation follows the finger. Animate only the remaining distance on release. Reversals start at the current frame. Avoid overshoot, repeated flashes and duplicate content. Follow the [motion standard](https://github.com/StevenBuglione/wordperch/blob/d8310a226/docs/tv-redesign/motion-standard.md). Reduced motion resolves immediately. Opaque controls remain an independent choice.
- **Input.** Show a distinct state for the current tab, a remote or keyboard focus target, a pointer hover and a press. Support complete non-gesture paths. Keep phone and tablet touch areas at least 44 logical points on iOS and 48 logical pixels on Android. Menus originate at their trigger. A sheet handles downward dismissal only after inner scrolling reaches the top. Restore focus to its opener.

## All twelve displays

Use the [preset file](https://github.com/StevenBuglione/wordperch/blob/0f86d0524/apps/flutter/lib/presets.dart) for reproducible review. Use [available constraints](https://docs.flutter.dev/ui/adaptive-responsive/best-practices) for production layout. Sweep intermediate widths as well as the named presets.

| Preset | Composition | Required interaction evidence |
| --- | --- | --- |
| iPhone · 402 × 874 | Large leading title, profile, connected five-item bar and conditional transport | Collapse, reverse, cancel, bottom safe area and keyboard on the Home Screen PWA |
| Android phone · 360 × 800 | Same hierarchy with compact spacing and full touch targets | No label clipping, system Back and cancelled gesture |
| Phone landscape · 874 × 402 | A single lower band with navigation and transport side by side when they fit | Respect cutouts, short height and the on-screen keyboard. Keep the first shelf heading readable |
| iPad portrait · 834 × 1194 | Centered top tabs and a temporary sidebar. Comfortable single page | Open sources, rotate and return to the same selected passage |
| iPad landscape · 1194 × 834 | Sidebar button, tabs and Search grouped centrally. A pinned sidebar replaces the tabs. Player below | Toggle sidebar and inspector without resetting content. Compare with the recorded 1180 × 820 iPad at equivalent scale |
| Android tablet · 800 × 1280 | Touch-first navigation and a single readable column | Test window resizing, keyboard and long labels |
| Android landscape · 1280 × 800 | Expandable supporting pane and centered work area | Preserve draft and focus during split-screen resize |
| Small landscape · 1024 × 600 | Short hero and one temporary working panel | No stacked toolbars. Reach all controls with keyboard open |
| Large landscape · 1366 × 1024 | Optional history and sources around a width-limited workspace | Collapse both while keeping source, editor selection and undo |
| Web · 1440 × 900 | Centered navigation, in-place Search, anchored menus and circular shelf arrows | Pointer, wheel, Tab, Escape, browser Back and 1920-wide desktop check |
| Narrow web · 600 × 760 | Compact top bar, one working pane, secondary actions under More | Resize past breakpoints with a live query, long title and open details |
| BRAVIA · 1920 × 1080 | Remote-first top navigation, clear focus, spacious content and a lower contextual tray | From Resume, move to shelves, open a book, return to its focused cover and reach every action without a phone. Respect display restrictions |

## Delivery order and sign-off

[First review #289](https://github.com/StevenBuglione/wordperch/issues/289) depends on the [Studio integration #287](https://github.com/StevenBuglione/wordperch/pull/287). Keep changes reviewable until each journey is accepted. [Discovery #290](https://github.com/StevenBuglione/wordperch/issues/290), [reading #291](https://github.com/StevenBuglione/wordperch/issues/291), [Ask and Notebook #292](https://github.com/StevenBuglione/wordperch/issues/292), [accounts #293](https://github.com/StevenBuglione/wordperch/issues/293) and [hardware qualification #294](https://github.com/StevenBuglione/wordperch/issues/294) are separate decisions.

| Step | Deliverable | Exit decision |
| --- | --- | --- |
| 0 · Establish the baseline | Reconcile PR #287. Replay one existing journey, record the exact build and preserve current options and Back behavior. | The same change appears in Studio and Preview. No new visual baseline is implied. |
| 1 · Prove the system | One Flutter navigation and player journey with existing theme, a focused symbol sheet, motion inspection, two glass treatments and actual cached covers in the private review. | Pick the treatment after the PWA, iPad and BRAVIA checks. Decide whether the package earns its place. |
| 2 · Navigation and discovery | Finalize shell, Home, Library, Search, details, author, series and metadata. Test alternate shelf origins and wide hero composition. | Select a cover, open chapters and return to the same item. Approve the browsing and focus paths. |
| 3 · Reading and listening | Page, Focus, Listen, one mode switch, X-Ray, displays, contents, PDF and comic tools. | No autoplay. Black Focus shows only the word and chapter progress. Changing typography or modes preserves the passage. Exit takes one step. |
| 4 · Ask and Notebook | Carry passage context into the same conversation. Adapt existing sources, study results, voice presentation and editor controls. | Ask, inspect a citation, save a draft and return to the same line. Preserve keyboard and editor state. Keep unimplemented capabilities labeled as experiments. |
| 5 · Account and quality | Account menu, preferences, sign-in surfaces, owner-only administration, unavailable and error states. | Verify role restrictions, fallback presentation and the final matrix. Retire duplicate surfaces only after approval. |

**Review cadence.** Work through a whole interaction before expanding to the next feature. During an edit, hot reload and run focused component or controller checks. At a meaningful checkpoint, check the affected screens across all 12 displays, then batch the [existing Studio checks](https://github.com/StevenBuglione/wordperch/blob/0f86d0524/docs/contributing/studio.md#verification-record), architecture checks, browser journeys and release isolation. Use approved synthetic captures only for regression comparisons. Revisit downstream screens only when shared components they use change.

**Visual acceptance.** Each review includes the current and proposed states, one original reference, full-speed and slow playback, an interrupted gesture, poor or missing artwork, dark and paper palettes, increased contrast, 150% type and reduced motion. Exercise screen-reader names, order and actions. Check keyboard traversal, remote focus, touch and pointer behavior where they apply. Require no hidden essential action, duplicate selection, blocked last row, unintended playback, lost draft, lost reading place or dead end.

**Performance acceptance.** Measure cold entry, warm scrolling, fast tab changes and repeated player transitions on the same hardware and assets. Record build, renderer, display rate, memory, dropped frames and p95 frame interval. Compare the simplest glass treatment with the candidate. At 60 Hz one refresh is about 16.7 ms, at 120 Hz about 8.3 ms. Treat these as targets and check visible hitches separately. Use [profile builds on native hardware](https://docs.flutter.dev/perf/ui-performance) and release PWA traces. Report browser animation callbacks separately from displayed frames. If the optical layer causes repeatable missed frames or loss of contrast, step down the material and preserve the interaction.

**First review.** Open Home, enter Library, search, open a book, resume, start Listen, minimize, scroll, return to the player, cancel a partial pull, complete it and go back. Repeat without audio. On the iPad, change the sidebar midway. On TV, perform the entire path with directional keys. Save the first approved reference only after the owner can reproduce it without the script.

## Mobile recovery plan for #288

[Review order](https://github.com/StevenBuglione/wordperch/issues/288#issuecomment-7882491414) · [Evidence by build](studio-review.md)

Review the 402 × 874 iPhone first. Finish one interaction in the shared Flutter reader and Studio before widening it. The current decision is whether opening a book, reading, listening and returning to the shelf feel continuous. Use **Home → Read from Home** with the standard sample. **Book details → Explore the book** takes the longer author, series and linked note path. Direct Resume stays available. Compare the original Navigation and Study compositions at the same width. Use the private Music recording for the dock, Books for the page and TV for the information sheet.

| Order | Decision | Evidence to require |
| --- | --- | --- |
| 1 · #289 | Does the same book stay in view? | Compare headline weight, colour, glyphs and contrast over contrasting jackets. Drag from full player to dock, reverse, release and reopen. The book, play state and selected shelf stay together. |
| 2 · #290 | Can a reader choose a book or resume immediately? | Home, Library, Search, author, series, book, chapters and return. Include strong non-book search matches, long catalogues, several unfinished volumes, long titles and missing artwork. |
| 3 · #291 | Can the reader change tools without losing their place? | Page, Focus, Listen, X-Ray, fixed layouts, menus and display options. Compare before, during and after motion. Check no autoplay, black Focus and the same passage after reflow. |
| 4 · #292 | Is the question's scope clear? | One composer through Ask, passage, book and thread. Check keyboard, citations, expansion and draft return. Treat voice presentation separately from live qualification. |
| 5 · #292 | Does study help explain the book? | Show the selected recap style, evidence and explanation separately. Check an incorrect quiz answer and a character connection against a cited passage. Use representative samples within existing contracts. |
| 6 · #292 | Can writing continue without a change of context? | Follow an excerpt into a note. Check editing, undo, revision, save, dismissal and return to the source. Test selection outside the scripted route. |
| 7 · #293 | Is there a material usability or access problem? | Freeze preference styling. Check empty, offline, recovery, restricted, sign-in and owner paths. Respect existing account and device boundaries. |
| 8 · #294 | Is it ready for a decision? | Keep before and after, a normal-speed recording, interrupted gesture and reduced-motion alternative. Record unmatched references. Check accessibility, physical input, rendering and performance separately. |

Review the 360 × 800 phone next, then 874 × 402 landscape. Follow with the other presets individually. A shared widget change may require regression checks elsewhere. Those checks do not confer visual approval. Batch engineering checks after meaningful changes and keep real library artwork, device captures and host addresses private.
