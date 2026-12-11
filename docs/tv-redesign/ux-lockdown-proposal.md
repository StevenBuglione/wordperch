# WordPerch: the Apple TV of reading — what I'd change

Drafted 2026-12-11 from the design review captures; revised the same day after your notes. Numbers (A1, R2…) are for talking it through.

**Status:** all five calls below were approved on 2026-12-11. R1, R4, R5 and the glass kit (A) are built on branch `ux-lockdown`; what's done, what's left and how to test live are in the [UI lockdown handoff](ux-lockdown-handoff.md).

**The idea in one line:** reading is playback. You press Play on a book the way you press Play on a show. The single word, the voice or the page is the show, and everything else stays out of the way until you ask for it. When it does appear, it floats over the page in glass, moves like it has weight, and offers three or four things, not twelve.

---

## R. The reader, in your order

**R0. Three modes, one reader:**

| Order | Mode | What it is |
|---|---|---|
| 1 | **Focus** | One word at a time |
| 2 | **Listen** | The voice reads while the words follow along |
| 3 | **Page** | A regular e-reader with all the usual features |

- **Read** on a book opens Focus. Your last mode per book is remembered.
- A small glass switch at the top (**Focus · Listen · Page**) changes mode without losing your place: the same word stays current in all three.
- On TV, up/down on that switch changes mode.

### R1. Focus (one word at a time), the main mode

**What's wrong today:**
- The word, its two tick marks and the sentence under it (1–4 lines) are centred as one block, so whenever the sentence changes length the word jumps up or down.
- In landscape, the play buttons sit on top of that sentence.

**R1a. Only the word.**
- No sentence underneath.
- The word's anchor letter (in reading-position gold) sits on a fixed point: centre of the screen, slightly above the middle in portrait. Nothing else on screen can move it.
- Two faint tick marks above and below stay fixed too.

**R1b. Long words** shrink to fit around the same anchor. They never wrap, clip or shift.

**R1c. While playing, nothing else shows:** no controls, no title, just a gold hairline at the very bottom for chapter progress.

**R1d. Gestures:**

| Action | Phone and tablet | TV remote |
|---|---|---|
| Pause or play | Tap anywhere | Select |
| Back or ahead a sentence | Swipe left or right | Left or right |
| Slower or faster | Drag up or down on the right edge | Up or down |

**R1e. Paused** brings in the glass control layer (R4). Seeing where you are is one tap further: a **Context** button opens the paragraph in a sheet. It never shows on its own under the word.

**R1f. Voice in Focus (optional):** turn on the voice and the word changes in time with it.

### R2. Listen (audio follow-along), second

**What's wrong today:**
- On a phone the text gets about 5 lines above a tall control block.
- In landscape it gets 2 lines.

**R2a. Styled like Apple's time-synced lyrics** (the tvOS picture is in the review):
- 3–5 large lines.
- The line being read is bright and the rest are dimmed.
- The current word is lit in gold.
- The text scrolls smoothly so the line being read always sits at the same height.

**R2b. Controls** match Focus (R4), so the two feel like one player. Sleep timer and voice live in the settings menu (R5), not in the bar.

### R3. Page (the regular e-reader), third

Everything you'd expect:
- pages or scroll
- Aa settings
- contents and bookmarks
- highlights and notes
- find
- word lookup, X-Ray and Ask
- position kept in sync across devices

It uses the same control layer (R4). The four buttons in the middle become Contents · Aa · Ask · •••, with Find, Bookmark, X-Ray and Notes inside •••.

### R4. One condensed control layer, the same in every mode

Built like Apple's player:

| Position | What's there |
|---|---|
| Top left | Back, book and chapter |
| Top centre | The **Focus · Listen · Page** switch |
| Bottom | A scrubber for this chapter (ticks for the other chapters) with time left |
| Bottom centre | Back a sentence · **Play/Pause** · Ahead a sentence |
| Bottom right | Two small glass icons: a **speed chip** ("350" or "1.2×"; tap and slide to change) and a **settings** icon |

That's all. Today the phone shows 12 controls and the TV 7 pills; this is 6, and every control has one job.

### R5. Reader settings, condensed

The settings icon opens a **compact glass menu**, like tvOS's audio and subtitle menus:
- It grows out of the icon, about five rows tall.
- Each row shows its current value.
- Choosing a row slides to its choices in the same small menu, with a back arrow. It's never a full-screen sheet and never covers the word.
- The rows change with the mode, but shared rows stay in the same place:

| Focus | Listen | Page |
|---|---|---|
| Speed ›350 | Voice ›Device | Theme ›Night |
| Words at once ›1 | Speed ›1.0× | Text size ›100% |
| Pause at punctuation ›On | Sleep timer ›Off | Typeface ›Newsreader |
| Text size ›Large | Follow words ›On | Layout › (spacing, margins, alignment) |
| Theme ›Night | Theme ›Night | Pages or scroll ›Scroll |

- On TV it's the same menu, opened from the settings icon, and focus moves row by row.
- Anything rarer (defaults for every book, accessibility) stays in the app's Settings, with a "More settings" row at the bottom.

### R6. Phone landscape: player mode

Turning the phone sideways makes it a player, like a video app:
- The app goes full screen, with the status and navigation bars hidden.
- **Focus:** the word sits dead centre, larger. Controls (R4) are a thin glass strip along the bottom that hides itself while playing.
- **Listen:** 2–3 large lines across the screen, with the same strip.
- **Page:** one wide column with generous margins, or two pages side by side, whichever you prefer.
- The portrait lock setting stays for people who read lying down.

### R7. Chapter ends (the "Next Episode" moment)

**What's wrong today:**
- Chapters run straight on.
- A banner shows only if the chapter had notes or first meetings.
- "Look back" is AI-free.
- "Quiz me" covers the whole book.

**R7a. Focus and Listen** get Apple's Next Episode:
- The finished chapter shrinks to a corner.
- The next chapter's number and title fill the screen with a countdown ring.
- It continues by itself after 10 seconds; tap or Select to stay.
- The "End of chapter" sleep timer stops here.

**R7b. Before it continues** (or in Page mode, at the last line), a glass card rises with:
- **Next chapter**
- **Recap**
- **Quiz** (3 questions)
- your notes from the chapter, quietly

**R7c. AI chapter recap (new).**
- 3–5 lines on what happened in that chapter only, written by your server's model from the chapters you've read. It's never ahead of your place and cached per chapter.
- It's labelled "Written by AI from what you've read".
- The AI-free moments stay underneath.

**R7d. Chapter quiz (new).**
- 3 multiple-choice questions on that chapter, one per screen, which works with the D-pad.
- Each answer links to its passage.
- The score is private and quiet.

**R7e. A setting to control it:** "At a chapter's end: Show the card / Just keep reading", and "Quiz me at chapter ends: On / Off".

## A. Design kit: Liquid Glass

**A1. The library.** Kyant's backdrop library (`io.github.kyant0:backdrop:2.0.2`, Apache-2.0) is Compose Multiplatform with our exact targets and versions (Kotlin 2.4.21, Compose 1.13.0, AGP 9.5.3). We'd build our own parts in `ui/kit` from its examples:
- `WpGlassBar`
- `WpGlassButton`
- `WpGlassMenu` (R5)
- `WpGlassSlider` (scrubber and speed)
- `WpGlassSwitch` (mode switch)
- `WpGlassCard`

**A2. Glass only on what floats:** controls, the menu, the tab bar, the chapter-end card and TV panels. The words themselves always sit on solid colour.

**A3. What each device gets:**

| Where | What it gets |
|---|---|
| Android 13+ | Full glass, with lens and refraction |
| Android 12 | Frosted blur |
| Older Android | Tinted solid |
| iPhone/iPad and web | Supported; web needs a speed check |
| Your BRAVIA | Full glass if your update takes it to Android 13 or later. I'll read its version once it's updated (looking only, nothing installed). |

**A4. Rules that stay:** one white focus on TV, gold only for reading position, Newsreader for the book and Inter for controls. One open question: Focus currently shows the word in **Inter**. Should Focus use Newsreader like the rest of the book, or keep a sans for speed?

## N. Mobile navigation

**N1. A glass tab bar** that shrinks while you scroll. Its tabs are Home, Library and Notebook, with **Search** as a round glass button on the right.

**N2. A "Now reading" mini bar** above the tabs, like Apple Music's mini player: cover, title, progress, a Play button that resumes in your last mode, and the Ask mic.

**N3. Tabs stay** on book, series and author pages, and hide only in the reader.

**N4. Settings and Inbox** go behind the avatar on Home.

**N5. Tablet and web** get a floating glass top bar that can open into a sidebar.

## M. Motion

**M1. Motion tokens:** snappy, smooth and soft springs. Everything respects Reduce Motion.

**M2. Continuity:** the cover flies from Home into the book page, and Play zooms it into the reader. Back reverses it.

**M3. Screen pushes** slide with a spring, and Android's predictive back follows your finger.

**M4. Glass grows from the button you pressed:** the settings menu, the mode switch and sheets.

**M5. Inside the reader:**
- Words in Focus swap with no motion at all, so the eye stays still.
- Listen's lines glide.
- The chapter-end ring counts down.
- Paged turns follow your finger.

**M6. On TV:** focus lifts with a spring to 1.08, and covers tilt with parallax.

## F. Smaller cleanups

**F1. Phone Home:** the hero plus one row, with the rest below.

**F2. Book page:** **Play** (in your last mode) plus **•••**.

## G. How we lock it down live

**G1. A Playground window:** the desktop catalog becomes a live window. You pick a screen and a device frame (TV, tablet, phone, phone landscape, web), and it updates about a second after each edit, using Compose Hot Reload. It's real code, so what we agree is what ships.

**G2. Screenshots:** I'll screenshot and send each change, so you can follow on your phone.

**G3. Real-device checks:** I'll check glass and motion on the emulators, and on the BRAVIA once you say so. The stable reader on it stays untouched.

**G4. A branch:** the work goes on a branch, `ux-lockdown`, and merges only after your sign-off.

**Downloads this needs (your OK):**
- Compose Hot Reload 1.3.0 (small)
- JetBrains Runtime 25, about 104 MB
- backdrop 2.0.2 (small)

All come from Maven Central and JetBrains.

## Your calls (all approved 2026-12-11)

Decisions: go on the downloads and Playground; yes to the labelled AI recap; yes to 10-second auto-continue; Focus keeps Inter by default with the typeface offered as a setting; start with Focus, the control layer and the settings menu.


1. Downloads and the Playground: go? (G)
2. AI chapter recap, labelled? (R7c)
3. Auto-continue to the next chapter after 10 seconds in Focus and Listen? (R7a)
4. Focus typeface: Newsreader or sans? (A4)
5. First thing to build in the Playground: I'd start with **Focus + the control layer + the settings menu** (R1, R4, R5), since that's your main mode.
