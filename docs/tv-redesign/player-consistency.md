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
| Bottom | Chapter and book, the chapter's timeline | The same |
| Bottom centre | Back a sentence · **Play/Pause** · Ahead a sentence (Focus and Listen) | The same |
| Bottom right | Pace (Focus and Listen), then **Display** | Pace, More, then **Display** |

Display holds how the text looks, and More holds how the mode reads. Each mode fills them as follows.

| Mode | Display | More |
| --- | --- | --- |
| Page | The Display sheet: theme, size, typeface, layout | Search, bookmark, X-Ray, Notebook, About the book, notes to reattach |
| Focus | Typeface, words at once, theme | Speed, read aloud, pause at punctuation |
| Listen | Theme | Voice, speed, sleep timer |

Before this change, Focus and Listen ended their top row in **Settings**. That one menu mixed both kinds of option, and Page offered Display and More instead. Settings is gone from the player. The render check fails if it comes back.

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
- **`tests/integration/player_flow.py`** counts the steps above in the production web build, in Chromium on a desktop and WebKit on a phone.
- **`tests/integration/study_home.py`** keeps the study shortcuts and the reading position they return to working.

Hands-on checks under #4, #5 and #6, and the production-build sequence capture, need the owner's devices.
