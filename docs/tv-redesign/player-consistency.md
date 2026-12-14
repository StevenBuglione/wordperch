# One player for Page, Focus and Listen

Status: adopted December 14, 2026 for [#73](https://github.com/StevenBuglione/wordperch/issues/73).

[Reader behavior and motion](premium-reader.md) describes each mode, and the [motion standard](motion-standard.md) sets how the reader comes and goes. This record covers what the three modes share: one bar, one way out, one remote. It builds on #181, so progress still covers only the current chapter, and finishing a chapter still asks before it records anything.

## The bar

Page, Focus and Listen draw the same bar, `ReaderControlLayer` on touch and `RemotePlayer` on a TV, with the same controls in the same places.

| Place | Touch (phone, tablet, web) | TV |
| --- | --- | --- |
| Top left | **Back** | Remote Back |
| Top centre | **Page · Focus · Listen** | The mode row under the timeline |
| Top right | **More** | **More** |
| Bottom | Chapter and book, then the chapter's progress line, with no figures beside it | The same |
| Bottom centre | Back a sentence · **Play/Pause** · Ahead a sentence (Focus and Listen) | The same |
| Bottom right | Pace (Focus and Listen), then **Display** | Pace, More, then **Display** |

Display holds how the text looks, and More holds how the mode reads. Each mode fills them as follows.

| Mode | Display | More |
| --- | --- | --- |
| Page | The Display sheet: theme, size, typeface, layout | Search, bookmark, X-Ray, Notebook, About the book, notes to reattach |
| Focus | Typeface, words at once, theme | Speed, read aloud, pause at punctuation |
| Listen | Theme | Voice, speed, sleep timer |

Before this change, Focus and Listen ended their top row in **Settings**. That one menu mixed both kinds of option, and Page offered Display and More instead. Settings is gone from the player. The render check fails if it comes back.

## Progress

On a phone, the bar's two progress labels, the chapter's and the book's, didn't fit, and the owner asked for them to go (December 14, 2026). The bar now shows the chapter's line alone at every size, and the figures moved:

- **A tap on the line**, or Down to it with a remote, shows a small popover for 3 seconds: "Chapter 42%" over "6 min left", and "Book 31%" over "4 h 10 m left". It goes sooner on a tap. A drag along the line still seeks; a tap no longer jumps.
- **Contents** opens with the same two lines, "Chapter 42% · 6 min left" and "Book 31% · 4 h 10 m", on touch and TV.
- **Settings → Reading → Show progress in the player**, off by default, adds one short label at the line's end: "42% · 6 min", the chapter only. The book's figures never go on the bar. Page's footer while reading follows the same setting.
- **Listen's sleep timer** keeps its label at the line's end while it runs, as a state rather than progress.
- **Large text:** where the title would break or be cut beside the bar's tools, the tools take the row below it. Page's Contents and Ask share a row only while both labels fit whole. On a phone on its side, the popover sets the chapter and the book side by side.

Times follow the reader's own words a minute, as #181 set. Progress still covers only the current chapter, and finishing a chapter still asks before it records anything.

## Leaving

One step leaves the reader from any mode, back to the book page or shelf it was opened from:

- the leading **Back**;
- the edge swipe (#102);
- **Escape**;
- **Back** on a remote.

The bar is not a menu, so it doesn't take a Back first. An open Display or More menu, sheet or panel does, and the next Back leaves. Before this change, the TV's Page needed two presses when its bar was showing, and Focus and Listen needed one.

## The remote

| Key | Page | Focus | Listen |
| --- | --- | --- | --- |
| Back | Leave | Leave | Leave |
| Down | Show the bar | Pause, which shows the bar | Show the bar |
| Select | Show the bar | Play or pause | Play or pause |
| Left, Right | Previous or next page | A word back or ahead | A sentence back or ahead |
| Play/Pause | — | Play or pause | Play or pause |

Before this change, Down turned the page in Page, slowed the pace in Focus, and showed the bar in Listen. In Listen, Left and Right also only showed the bar. Page still turns with Page Up and Page Down, and with fast-forward and rewind. Focus's pace is on the bar.

## Playback and place

- **Playback.** Entering Focus or Listen never starts playback, and neither does opening the book, resuming it, returning from setup or closing a sheet. One Play does. The render scenes `focus-paused` and `listen` check that each opens paused.
- **Place.** Switching mode keeps the exact word, and switching back to Page returns to the same page.

## Interaction count

[Steps between modes](premium-reader.md#steps-between-modes) has the counts `tests/integration/player_flow.py` measures in the production web build. These are unchanged: opening the book in its chosen mode takes 1 action, changing mode 1 or 2, Play 1, and leaving 1. Opening and closing Display over a paused player takes 1 each, as Settings did. This pass changes these counts:

| Task | Before | After |
| --- | --- | --- |
| Leave the TV's Page with its bar showing | 2 | **1** |
| Bring the bar on the TV in Page or Focus | Select: 1 | Select or Down: 1 |
| Step a sentence in the TV's Listen with the bar hidden | Left brings the bar, then Back a sentence: 3 | **Left: 1** |
| Reach a playback option, such as Focus's speed, on a TV | Settings, then the row | More, then the row |

## Checks

- **Render scenes** at phone, tablet, TV and web (`:ui:catalog:renderParallel`): `reader-controls`, `focus-paused`, `focus-menu`, `listen`, `focus-large` and `listen-large`. Each one checks that:
  - every bar control is inside the safe area;
  - every touch control is at least 44 × 44 dp;
  - no two hit areas overlap;
  - Settings is gone.
- **Leaving:** `reader`, `reader-controls`, `focus`, `focus-paused` and `listen` check that one Back leaves. On a TV, `reader` and `focus` also check that Down brings the bar.
- **Motion record** (`:ui:catalog:renderMotion`), at each size, with and without Reduce Motion:
  - switching into Focus and Listen and back to Page, which returns to the same page;
  - leaving from Focus and from Listen, where one Back lands on the book page.
- **Fit** (`renderParallel`, scenes `phone-narrow-*` and `phone-narrow-landscape-*`): Page, Focus, Listen and the progress popover at 320 × 693 and 693 × 320, at 1.3× and 2× text, with Show progress in the player off and on. Every text on the bar and in the popover keeps to one whole line on screen. Off, the bar shows no figures; on, the chapter's once, never the book's.
- **Popover:** `reader-progress` taps the line and expects the chapter and the book. On a TV, `reader` and `focus` move to the line and expect the popover.
- **`tests/integration/player_flow.py`** counts the steps above in the production web build, in Chromium on a desktop and WebKit on a phone.
- **`tests/integration/study_home.py`** keeps the study shortcuts and the reading position they return to working.

Hands-on checks under #4, #5 and #6, and the production-build sequence capture, need the owner's devices.
