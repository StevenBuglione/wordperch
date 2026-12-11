# Design kit: from Pencil prototype to Kotlin production

This chapter plans how WordPerch keeps one design across TV, web, tablet, phone and the smaller surfaces:
- Pencil stays the place to prototype quickly.
- A shared kit makes designs portable between platforms.
- Every built screen can be checked against its design by a machine, not by eye.

It records decision **D-0** from [product features](08-product-features.md), accepted on December 9, 2026, and the changes it made to this plan.

## Goals and how we'll know

| Goal | Measured by |
|---|---|
| A new screen idea can be prototyped on all four device classes in Pencil in under a day, without drawing primitives by hand. | Kit components cover every part in the design system's component list. A screen made only of kit instances passes the kit lint. |
| Designs move between platforms without re-drawing. | One component per part, with a `device` variant axis. A screen moves between devices by switching the frame's device theme and rearranging the layout, not by re-styling parts. |
| Production matches the prototype, and the match is proven. | Every kit component and every screen in the inventory has a golden. CI fails when a Kotlin rendering drifts from its Pencil export beyond the tolerances below. |
| A design change reaches code predictably. | Each change is classified (token, component, new component, screen), and each class has a defined path and owner. |

## Where things stand

An honest audit of what the pipeline starts from.

- **Boards:** about 250 boards: 38 screens × 4 devices in Side by side, plus device-only and system boards.
  - They were drawn with scripts that copy shared parts, so they are consistent. But they are not built from Pencil components.
  - The file has only 10 reusable components (TV Pill, Top Nav, Poster and Tile, with variants).
- **Variables (before K1):** the file had 18 variables. The `v3-*` set covers the TV colors and font. They stay for the older boards, and kit components use the K1 tokens instead.
  - Device boards use raw hex values that match the design system's tokens but aren't bound to them.
  - The schema supports theme axes on variables, but the file doesn't use them yet.
- **Exports:** every board is exported to PNG and to HTML with layer IDs (`data-pencil-id`, `data-pencil-name`). The review page (`pen/local-library/prototype/devices.html`) shows them side by side and live.
- **Scripts:** the drawing helpers used so far (device frames, settings pages, skeletons, TV kit parts) live in the Pencil session, not in the repository.
- **Covers:** boards use real Kavita covers from the git-ignored `local-library`. Those images are private and must never be committed as goldens.
- **File access:** the `.pen` file is encrypted. It can be read and exported only through Pencil's tools, so CI can't open it. A deliberate export step must bridge the two.

## D-0: the UI stack per platform

**Accepted December 9, 2026.** The plan previously committed to a shared TypeScript UI, with the TV in a WebView. The product UI is now written once in **Compose Multiplatform** as WordPerch's own components. Each platform's native framework is used only where Compose can't reach.

Platform status was checked in December 2026:
- Compose Multiplatform is Stable on Android, iOS and desktop JVM.
- Its web target (Kotlin/Wasm) is Beta, with only initial screen-reader support.
- It has no official tvOS support. Only community forks and plugins exist.

| Platform | UI stack | Why |
|---|---|---|
| Android phone and tablet | Compose Multiplatform `ui/kit` and `ui/screens` | Native, stable, and the reference renderer for goldens. |
| Android TV | The same, with the TV focus system (Compose focus plus `androidx.tv` where it helps). Replaces the WebView renderer. | One focus model, real D-pad behavior, and no bundled web assets. |
| iPhone and iPad | The same, hosted in a SwiftUI shell. Swift owns the keychain, audio session, Bluetooth (Perch) and system extensions. | Compose is Stable on iOS. The existing Swift device code stays. |
| Apple TV (tvOS) | SwiftUI, using generated Swift tokens and shared Kotlin logic. Kotlin/Native has tvOS targets for non-UI code. | Compose doesn't support tvOS officially. Revisit if it does. A community tvOS port may be prototyped, but never shipped on it alone. |
| Web reader and admin | **Stays on the DOM** (the existing React and Astryx stack), styled by generated tokens. It is held to the same component contract and the same goldens. | A reader needs native text selection, browser find, screen readers and zoom. Compose for web is Beta and draws to a canvas. Revisit when it is Stable and passes C4. |
| System surfaces: widgets, Live Activities, Top Shelf, CarPlay, Siri, watchOS, Android Auto, Wear OS, media notifications | Each platform's own framework: WidgetKit, ActivityKit, TVServices, CarPlay templates, App Intents, SwiftUI for watchOS, Car App Library, Compose for Wear OS, MediaSession. | These must use the system's templates. They take tokens, not components. |
| Glasses | The existing Even and Mentra adapters, with monochrome tokens. | Hardware display. Unchanged. |

**Result:** one Kotlin component kit drives five product targets. The web and Apple's system surfaces consume the same tokens and the same goldens. Every renderer is checked against the same Pencil exports.

**Changes made to the plan for D-0:**
- **README:** the UI commitment.
- **Chapter 01:** the dependency row (Compose Multiplatform everywhere, the web included) and the repository layout (`design/kit`, `ui/*`, `apps/web-kmp`).
- **Chapter 04:**
  - The iPhone and Android TV rows.
  - The KMP domain targets (iOS and tvOS added).
  - Build boundaries 2 and 3.
  - C5, which now requires screen goldens and focus tests before the device run.
- **Chapter 06:** WP-05 builds the production Compose TV UI on WP-12's kit.

The existing Capacitor and WebView hosts stay in service until each Compose host reaches parity.

## Architecture

```mermaid
flowchart LR
    subgraph Pencil["Pencil (.pen, encrypted)"]
        V["Variables with theme axes"] --> C["Kit page: components and variants"]
        C --> S["Screens built from instances"]
    end
    S -- "export bridge (Pencil tools)" --> K["design/kit in git: tokens.json, components.json, goldens, layout.json, manifest"]
    K --> G["Generators"]
    G --> KT["ui/tokens (Kotlin)"]
    G --> SW["Swift tokens"]
    G --> CSS["CSS and Astryx theme"]
    KT --> KIT["ui/kit (Compose)"] --> SCR["ui/screens (Compose)"]
    SCR --> A["Android, Android TV, iPhone, iPad"]
    K --> V2["Verification: tokens, geometry, pixels, behavior"]
    KIT --> V2
    SCR --> V2
```

### 1. Tokens in Pencil

Bind every design value to a Pencil variable, and give the variables two theme axes:

| Axis | Values | What it switches |
|---|---|---|
| `mode` | `dark`, `paper`, `contrast` | Colors, including the reading-position gold, which is `#A86F12` on Paper. |
| `device` | `tv`, `web`, `tablet`, `phone` | Type sizes, control heights, radii, margins, gaps. |

- **Names:** semantic and dotted, matching the design system: `color.canvas`, `color.text.2`, `color.position`, `type.title.size`, `control.height`, `radius.card`, `space.margin.x`, `motion.focus.ms`.
- **Values:** one variable per token, with values per theme. A board sets `theme: {device: "phone", mode: "dark"}` on its frame, and every instance inside resolves accordingly.
- **Lint:** the kit lint (below) fails any kit component that uses a raw color or size where a token exists.
- **What Pencil can bind (found in K1):**
  - Variables bind to fill, stroke, font family, font size, font weight, line height, corner radius, gap and padding.
  - Pencil **drops variables on width and height without an error.** Size tokens such as `control.height` and `well.size` therefore can't be bound.
  - Those sizes are set per `device` variant of each component instead. The kit lint compares them against `tokens.json`.

### 2. Components in Pencil

Make a **Kit** page holding one component per part in the design system's component table: Nav pill, Tab bar, Button, Chip, Cover, Progress, Card, List row, Settings row, Switch, Segmented, Search field, Popover, Sheet, Banner, Large title, Sidebar, State block, Skeleton, Avatar, Orb, plus the Ask catalog parts.

- **Variants:** each component is a `variants` node with these axes:
  - `device`
  - `state`: `idle`, `focused` (TV), `selected`, `dimmed`, `disabled`, `pressed`
  - kind axes where needed, such as `kind: primary | secondary` for Button.
- **Slots:** containers (Card, Popover, Sheet, State block, Settings group) expose slots, so a screen fills them with instances rather than detaching the component.
- **Metadata (the code contract):** every component carries `metadata`:
  - `type: "wp-component"`
  - `compose`: the Kotlin name, e.g. `WpButton`
  - `props`: name, type and the layer each prop drives
  - `a11y`: role and label template, e.g. `"{title}, {author}, {progress}"`
  - `focus`: focusable or not, and its order within the component
  - `rtl`: mirror or keep

  This metadata is how the exporter knows what to generate and test.
- **Layer names are test handles:** the names already in use (`Button · Continue reading`, `Row · …`, `Card · …`) become the Compose `testTag` of the matching node. The exporter rejects duplicate names inside one component.
- **Covers in goldens:** the Cover component has a `source` axis: `kavita` (real covers, for human review only) and `fixture` (a typographic stand-in drawn in Pencil, with the title and a flat color). Exports for git always use `fixture`.

### 3. Prototyping speed in Pencil

- **Templates:** one frame per device class (TV 1920 × 1080, web 1440 × 900, tablet 1194 × 834 and portrait, phone 402 × 874). Each has the device theme set, the safe margins as guides, and the navigation already placed.
- **Sample data:** one fixture set, matching the design system's copy rules (Dune, Chapter 7, 38%, 38 notes, about 8 h 40 m left). It lives in `design/fixtures/sample.json`, and both the Pencil scripts and the Kotlin screen fixtures read it. A prototype and its built screen then show the same words.
- **Scripts in the repository:** move the drawing helpers into `design/pencil/scripts/`, rewritten to place kit instances instead of raw frames:
  - Device frames.
  - The settings-page generator.
  - Skeletons.
  - The TV parts.
  - Paper conversion.
  - Export.

  Anyone with Pencil can then run them, not just the session that wrote them.
- **Free exploration stays allowed** on a Prototype page. The kit lint reports raw shapes and colors there, but only screens on the Screens page must pass.
- **The review page stays the shared prototype.** It gains a Built column fed by the Kotlin goldens, with an onion-skin toggle, so design and code sit side by side.

### 4. The export bridge

Pencil files can't be read in CI, so the design enters git through one deliberate step: `design/pencil/scripts/export-kit`, run through Pencil's tools.

| Output in `design/kit/` | Contents |
|---|---|
| `tokens.json` | Every variable with its values per theme, in a format the generators read (W3C design-token style). |
| `components.json` | Each component's variants, metadata, slots and layer tree (names, sizes, token bindings). |
| `goldens/components/<Name>/<variant>.png` | One PNG per variant at 1×, with fixture covers. |
| `goldens/screens/<row>/<device>.png` | One PNG per inventory cell, with fixture covers. |
| `…/*.layout.json` | Bounding boxes of every named layer, measured from the HTML export with layer IDs in a headless browser. |
| `manifest.json` | The `.pen` file's hash, kit version (semver), export script version, date, and the list of exported IDs. |

- **Reviewed like code:** an export is a normal commit, and its diff shows exactly which tokens, variants and goldens changed.
- **Freshness:** CI checks that every token and component reference in Kotlin exists in `components.json`, and that the manifest's kit version matches `ui/kit`'s declared version.

### 5. The Kotlin kit

| Module | Responsibility |
|---|---|
| `ui/tokens` (KMP) | Generated from `tokens.json`: `WpColors`, `WpType`, `WpShape`, `WpSpace`, `WpMotion`, per `mode` and `device`. Also generates Swift tokens (tvOS and system surfaces) and CSS variables plus an Astryx theme extension (web). Never edited by hand. |
| `ui/kit` (Compose Multiplatform) | One composable per kit component with the same name, props and states. `WpTheme(mode, device)` provides the tokens through composition locals. The fonts (Inter, Newsreader, Literata, Atkinson Hyperlegible) are bundled at pinned versions with their licenses. |
| `ui/screens` | Stateless screens that take a `UiState` and emit intents. One per inventory row, adapted by device class and window size. They hold no network or storage code. |
| `ui/fixtures` | Screen states built from `design/fixtures/sample.json`, used by previews, goldens and the catalog app. |
| `ui/catalog` (desktop JVM) | A browsable catalog of every component variant and screen on Linux, macOS or Windows. Designers use it to compare against Pencil, and it is the main golden renderer. |
| Feature view models (KMP) | Turn the contracts in `contracts/` into `UiState`. They share the `shared/core` reader logic. |

**Device adaptation:** a `DeviceClass` (tv, web, tablet, phone) comes from the host, plus window size classes for split view and narrow windows.
- TV screens use the focus engine: one focused element, initial focus on the primary action, focus restored on Back.
- Touch devices use the 44-point minimum target.

**Text:** every string comes from a resource catalog with placeholders and plural rules. Right-to-left uses Compose's layout direction, and the mirror or keep rules come from component metadata.

### 6. Verification: four levels

| Level | What is compared | Tolerance | Runs on |
|---|---|---|---|
| **Tokens** | Generated code vs `tokens.json`. A Compose probe also renders each color and type token and reads it back. | Exact. | Every PR (JVM). |
| **Geometry** | The bounds of each named layer in the Compose rendering (`testTag` = Pencil layer name) vs `layout.json`. Missing or extra named layers fail. | Position and size within ±1 dp. Text boxes ±2 dp in height for font metrics. | Every PR (desktop JVM, plus Android JVM through Robolectric). |
| **Pixels** | A screenshot of each component variant and screen at the golden size vs its Pencil PNG, using a perceptual difference (SSIM) with a diff image saved. | Components ≥ 0.99, screens ≥ 0.97. Any change needs a reviewed golden update. | Every PR (Roborazzi on desktop and Android). iOS and TV on the device workers. |
| **Behavior** | Focus order (from component metadata and per-screen order), D-pad paths, accessibility semantics (roles, labels from the label template), 200% text scale, a right-to-left pseudo-locale (mirrored geometry: x′ = W − x − w for mirrored layers), reduce motion. | As specified. | Every PR for the JVM checks. Device runs per the C-series gates. |

- **Web:** Playwright renders the same components and screens at the same sizes and runs the geometry and pixel checks against the same `design/kit` goldens. The web is the second renderer of one kit, not a separate design.
- **tvOS and system surfaces:** they use token tests and screen goldens rendered by XCTest snapshot tests on the macOS worker, compared with the same pixel tolerance.
- **Parity report:** CI publishes, per screen and device:
  - design PNG, built PNG and diff
  - the geometry failures
  - the behavior results

  The review page reads the report, so the Built column shows pass or fail per cell.

**Why geometry first:** text rasterization differs slightly between Pencil and each platform, so a pixel check alone gives noisy failures. Comparing named layer boxes is exact and explains what moved. The pixel check then catches color, effects and anything unnamed.

### 7. How a design change reaches production

| Change | Path | Who |
|---|---|---|
| **Token** (a color, a size) | Edit the variable → export → the generated tokens change → goldens show the effect → approve the golden updates in the same PR. | Designer, then reviewer. No hand code. |
| **Component change** (a new state, a padding) | Edit the Kit component → export → geometry and pixel checks fail → update the composable → checks pass. | Designer, then engineer, in one PR. |
| **New component** | Add it to the Kit page with full metadata → export → generate a stub composable and failing goldens → implement. | Designer, then engineer. |
| **Screen** | Compose the screen from instances on the Screens page → export → add a `UiState` fixture → build the screen from kit composables only. | Designer, then engineer. A screen may not add styling outside the kit. |
| **Exploration** | Prototype page only. Promote to Screens when approved. | Designer. |

The kit has a semantic version. A token-only change is a patch, a new component or state is a minor version, and a renamed or removed prop is a major version.

## Phases

These phases run inside WP-12 in [product features](08-product-features.md), and WP-13 builds screens on top.

| Phase | Work | Exit |
|---|---|---|
| **K0 • Decide and probe** | Record D-0. Run four probes:<ul><li>A Compose TV screen with D-pad focus on a real Android TV.</li><li>Newsreader and Inter rendered by Compose on iOS and Android, compared to Pencil.</li><li>A tvOS SwiftUI screen using generated tokens.</li><li>One Button carried end to end: Pencil variant → export → token generation → `WpButton` → all four checks.</li></ul> | The Button passes token, geometry, pixel and focus checks on desktop and Android. Each probe has a decision record with its numbers. |
| **K1 • Tokens** | Define the variables with `mode` and `device` axes. Bind the existing 10 components and the TV kit to them. Write the generators for Kotlin, Swift and CSS/Astryx. | `tokens.json` round-trips. A changed variable produces a one-line diff in each generated file. **Design half done December 9, 2026** (see K1 results below). The generators wait for development. |
| **K2 • Kit components** | Build the Kit page (about 30 components with variants and metadata) and their composables. Move the scripts into `design/pencil/scripts/`. Ship the catalog app. | Every variant passes all four checks. The kit lint passes on the Kit page. **Design half done December 9, 2026:** 19 components and 106 variants, goldens and `components.json` (see K2 results). Sidebar, Orb, Ask parts and TV Tile remain. |
| **K3 • Screens in Pencil** | Rebuild the 38 inventory rows × 4 devices from instances on a Screens page, with fixture data. Archive the script-drawn boards on their own page; don't delete them. | Every inventory cell exports with `layout.json`. The review page shows the rebuilt boards unchanged in look. |
| **K4 • Screens in Compose** | Build the 2.0 core screens from kit composables on Android, Android TV and iPhone. | Every 2.0 core cell passes its screen golden and behavior checks. The Built column is green for those cells. |
| **K5 • Platform hosts** | Production hosts: Android TV (replacing the WebView), iPhone and iPad, Android phone. Then tvOS in SwiftUI and the system surfaces. | Physical C-series evidence per platform, as chapter 04 requires. |
| **K6 • Keep it honest** | Run the parity report on every PR, re-export on every design change, review drift weekly. | No unresolved drift older than one release. |

## K1 results

The design half of K1 was done on December 9, 2026. It is recorded in [design/kit](../../design/kit/README.md).

- **Tokens:** 55 tokens are in Pencil:
  - 22 colors across the `dark`, `paper` and `contrast` modes
  - 26 sizes across the `tv`, `web`, `tablet` and `phone` devices
  - 2 fonts, a focus scale and 4 motion durations

  The Paper values come from the colors the Paper boards already use. The high-contrast mode is new, so its values are proposed and need review.
- **Kit page:** a new **WordPerch Kit** page holds two specimen boards built only from tokens:
  - *Color by mode:* the TV pill and a progress bar shown in each mode.
  - *Size by device:* the type scale and controls on each device.
- **Binding:** 29 values in the TV components (Pill, Top Nav, Poster, Tile) are bound to tokens. The TV boards look unchanged. The focused pill's label moved from `#0B0B0C` to the token `#0A0A0B`, one step of difference.
- **Contrast:** `tokens.py --check` passes 24 text and background pairs in every mode. The tightest are:
  - Paper grey on raised panels: 4.59:1
  - Paper gold on canvas: 3.76:1
- **Drift the binding found, now fixed.** These TV values differed from the design system. On December 9, 2026 the product owner chose to match the system. Every TV board now uses the system values, through tokens where Pencil allows it:

  | Part | Was on TV | Now |
  |---|---|---|
  | Pill height and label | 72 high (instances 60), 28 or 26 label, 28 icon | 64 high, `type.label.size` (24), 24 icon, `control.radius`. This covers the Pill component, 4 instances and 25 hand-drawn TV buttons. |
  | Nav tabs and Ask bar background | `#1C1C1ECC` | `color.glass.nav` (`#1C1C1EB3`) |
  | Progress track on art | `#FFFFFF33` | `color.control` (`#FFFFFF1F`), in the Tile component and 6 hand-drawn tracks |
  | Tile art radius | 14 | `radius.card` (22) |
  | Cover radius | 12 | `radius.cover.small` (10), in the Poster component and 41 hand-drawn covers |

  The 92 TV boards on the review page were exported again.

- **Tool limits found:**
  - Pencil ignores variables on width and height (see Tokens in Pencil above).
  - Pencil's in-document layout check reports wrong offsets for frames inside an auto-layout parent, even plain ones with no theme.

  Geometry checks must therefore measure the HTML export, as section 4 already specifies, never Pencil's own bounds.

## K2 results

The design half of K2 was done on December 9, 2026. Pencil's **WordPerch Kit** page now has four kit boards and a composition check:
- Kit · Controls
- Kit · Rows
- Kit · Surfaces
- Kit · Book and navigation
- Kit · Composition check

| Component | Compose | Variant axes |
|---|---|---|
| Button | `WpButton` | device × kind (primary, secondary, dimmed) × state (idle, focused). TV focus is white with a lift. Web focus is a ring. |
| Chip | `WpChip` | device × selected |
| Switch | `WpSwitch` | device × on. TV shows On or Off as a value. |
| Segmented | `WpSegmented` | device |
| List row | `WpListRow` | device × selected |
| Settings row | `WpSettingsRow` | device × trailing (chevron, value, switch, button). It nests the kit's own Switch and Button. |
| Search field | `WpSearchField` | device |
| Card | `WpCard` | device |
| Banner | `WpBanner` | device |
| State block | `WpStateBlock` | device. It nests Button for Try again. |
| Popover | `WpPopover` | TV, web, tablet. It has an items slot. |
| Sheet | `WpSheet` | TV (right panel), tablet, phone. It has a content slot. |
| Cover | `WpCover` | device × size (small, hero). It uses a fixture cover. |
| Progress | `WpProgress` | device |
| Avatar | `WpAvatar` | device |
| Skeleton | `WpSkeleton` | device |
| Nav pill | `WpNavPill` | TV, web, tablet |
| Tab bar | `WpTabBar` | phone |
| Large title | `WpLargeTitle` | phone |

- **Composition check:** two screens built only from kit instances:
  - a Library screen on phone in Paper mode,
  - a Home hero on TV in dark mode.

  Both render correctly. The components take their mode from the screen and their sizes from their device variant.
- **The contract:** every component carries the metadata the Kotlin code follows: props and the layer each drives, the accessibility role and label template, focus, right-to-left behavior, and slots. It is exported with every variant's layer tree to `design/kit/components.json`.
- **Goldens:** each of the 106 variants has a golden image in `design/kit/goldens/components/`, and `manifest.json` records their hashes.
- **Lint:** the kit lint (`design/pencil/scripts/kit-lint.js`) reports 0 errors and 0 warnings. To get there, four tokens were added: the popover edge, the focus ring, the tab label size and the back label size.
- **TV Top Nav:** the Top Nav now matches the 64 nav height, as part of the decision to match the system. The 92 TV boards on the review page were exported again.
- **Tool limits found:** Pencil ignores changes to a node's metadata after the node is created. Metadata must be complete when a component is built, so lint exceptions live in the lint script.
- **Not yet in the kit:**
  - Sidebar (settings),
  - Orb,
  - the Ask catalog parts (family tree, slider, table, chart, map, glossary, quiz, plan form),
  - the TV Tile (Continue reading wide card).

  The original TV components (Pill, Top Nav, Poster, Tile) stay for the existing TV boards. K3 replaces their uses with kit instances: Pill becomes `WpButton`, Top Nav becomes `WpNavPill`, and Poster becomes `WpCover`.

## Prototype parity

Each built screen is compared with its prototype board, so "close to the prototype" is a number instead of an opinion. `tools/design/parity.py` does the comparison. Its header lists the details.

- **Measure.** The prototype's HTML exports are read once, locally. Every board's text is written to `design/parity/boards/`, with its position, size, weight, family and colour. These files contain no images, so they are committed.
- **Render.** `:ui:catalog:render` draws every screen on the phone (402×874), tablet (1194×834) and TV (1920×1080) against the fixture server. It writes a PNG and the screen's text with bounds. `WP_PARITY_ONLY` limits the run to some screens. A shot can tap a point or type a query, so open states can be compared: the reader's controls, and search with a query.
- **Score.** Out of 100:
  - **Coverage (30%):** the share of the board's text the screen shows.
  - **Position (20%):** how close the matching text sits to where the board puts it.
  - **Type (20%):** size, weight, family and colour of the matching text.
  - **Pixels (30%):** SSIM of the whole screen.

  A screen meets the bar at 85 with 90% coverage. `build/parity/report.html` shows the prototype, the build and their difference side by side, and lists every missing or mistyped text. It shows private covers, so it stays on the machine.
- **Guard.** `design/kit/parity.json` is the baseline. CI renders the catalog and runs `parity.py compare --check` without the prototype. That check covers text, position and type, and fails any screen that drops more than 2 points. Pixels are checked locally with `nix-shell tools/design/parity.nix --run "python3 tools/design/parity.py compare --check"`.

Scores on December 9, 2026, after rebuilding each screen from its board:

| Screen | Phone | Tablet | TV | What keeps it below the bar |
|---|---|---|---|---|
| Home | 96.5 | 94.3 | 95.4 | Meets the score bar. |
| Book | 91.5 | 89.9 | 92.1 | Series byline and "last on your phone" are not stored. |
| Library | 92.6 | 80.6 | 61.2 | The Not started and Finished filters and sorting are not built. The TV board shows a focused tile and a different order. |
| Sign in | 70.8 | 89.3 | 93.6 | The phone board advertises Wi-Fi discovery and approval from another device. Neither exists, so the phone offers an API key instead. |
| Search | 68.4 | 67.2 | 85.0 | People (X-Ray) and recommendations are not built. Voice search works on Android only. |
| Notebook | 61.1 | 64.9 | 61.8 | Notes carry no answer status ("Answered in Chapter 2"), and there are no Themes, People, Words or Pinned views. Kinds are read from the text. |
| Settings | 64.2 | 66.4 | 57.1 | Only real settings are listed: reading, devices, server, account and about. The board's reading-speed, voice, notification and privacy settings don't exist. |
| Reader | 71.3 | 54.0 | 30.9 | The TV board is a read-aloud mode that isn't built. The tablet board is a two-page spread. |
| Reader controls | 56.9 | 46.6 | 33.9 | As for the reader, plus Listen and Focus modes. |
| Loading | 64.1 | 58.5 | 62.0 | The skeleton follows the board. The remaining gap is shimmer and exact bone widths. |
| Errors | 61.1 | 37.7 | 37.8 | The tablet and TV boards are sheets of several states (no notes yet, X-Ray preparing, Ask resting), not the unreachable-server screen. |

A gap caused by a missing feature is left as a gap. The screen doesn't get placeholder text or controls that do nothing to raise its score.

## Risks

| Risk | Mitigation |
|---|---|
| Compose for web stays Beta, and canvas rendering hurts reading accessibility. | The web stays on the DOM and is checked against the same goldens. Revisit at Stable. |
| tvOS isn't supported by Compose. | SwiftUI for Apple TV with generated tokens and shared logic. The goldens keep it honest. |
| Font metrics differ between Pencil and each platform. | Pin the font files. Tolerate ±2 dp on text box heights in the geometry check. Keep the pixel thresholds per class. |
| The export depends on Pencil's tools, and `.pen` is encrypted. | Commit everything the build needs to `design/kit/`. CI never needs Pencil. Keep the export script in git and record its version in the manifest. |
| Rebuilding about 150 inventory boards from instances is real work. | Do it in K3 after the kit is stable. Script it with the moved helpers. Keep the old boards as reference. |
| Private covers leak into git. | Exports for git always use the `fixture` cover source. A CI check rejects images in `design/kit/` whose hashes match files in `local-library`. |
| Cross-file component imports in Pencil are limited. | Keep the Kit page in the same `.pen` file. Evaluate the schema's `imports` before splitting the kit into its own file. |

## Not doing

- No pixel-pushing in code to match a mockup by eye. If code and design disagree, change the design or the kit, then re-export.
- No styling inside screens. Screens compose kit parts only.
- No generated UI code from Pencil screens. Tokens and stubs are generated. Components are written and verified by hand, because their behavior (focus, accessibility, state) isn't in the drawing.
