# The opening of the web reader

The web reader opens with the WordPerch bird and its golden book while the app loads. The opening belongs to the page, not to the app: it starts before any app code has arrived, and it keeps moving while the app starts.

## Two pictures

- **The page's own picture.** [index.html](../../../apps/flutter/web_reader/index.html) holds the book and the bird as SVG, with the light, rays and letters of the sign-in page. A short script moves them with the browser's own animations of `transform` and `opacity`. It needs nothing else, so it is on screen first. The book stays hidden until the script has given it its place, because a browser may paint the page before that.
- **The scene.** A worker draws one scene with WebGL 2 on the same page's canvas. It first draws the scene once out of sight. When the graphics chip has finished that, it takes over from the page's picture at the same pose. The page's own bird waits one second for it, then flies in by itself.

The app and the scene share one graphics chip. The scene never has more than two unfinished frames waiting there, and its clock stops while it waits, so it goes on from where it was.

A wait remains at the start. When the app first uses its own drawing surface, the browser's graphics process can wait in the driver, and nothing on the page moves until it is back. On a busy computer with an NVIDIA card that took up to about 200 ms. On a quiet laptop with an Intel card the longest standstill was 17 ms in 24 return visits. Flutter's loader caused a second wait by dropping its test canvas; [flutter_bootstrap.js](../../../apps/flutter/web_reader/flutter_bootstrap.js) keeps that canvas.

Another wait comes only when the browser's graphics cache is empty, for example after an update of the browser or the driver. The app then prepares the glass of the bottom bar about 120 ms after the opening starts to leave, and the half-faded picture stands still for 116 to 144 ms. It happened in all of 6 such visits on the Intel laptop, whichever scene played, and never in 12 visits after a plain restart of the browser (33 ms at most). Hiding it would mean waiting for the glass before every fade, because the page can't tell whether the cache is empty. That would cost each return visit about 130 ms.

The page's own picture is used alone:

- when the browser can't draw WebGL in a worker or the scene's script fails
- when the graphics chip is too slow for the scene. The worker draws four of its pictures out of sight. If that takes longer than 40 ms it does so once more, because the first time may have waited for the shaders or for the app. If the second time is too long as well, the page's own bird lands, and the scene gets another try after eight visits
- when the scene stood still for more than 100 ms on the last visit. Only the time until the opening starts to leave counts, because the waits after that come from the app. The scene gets another try after eight visits
- in a version of about half a second, when the app was ready within one second on the last visit

The page remembers this in the browser under `wordperch.opening`, apart for a first visit and for later ones. With reduced motion, from the system or from WordPerch's settings, one still picture is shown.

The app's start comes before the scene. Measured on 27 December 2026 with build 290's app in Chromium 156 at phone size and a load of 3 to 13. The times are medians until the app's first page had its content, with the number of visits:

| | Page without an opening | Scene always played | Scene with the limit |
|---|---|---|---|
| NVIDIA GeForce RTX 3070, first visit with an empty graphics cache | 1.23 s (18) | 1.26 s (18) | 1.34 s (32) |
| the same, return visit | 0.76 s (18) | 0.69 s (18) | 0.72 s (32) |
| SwiftShader, which draws where there is no graphics chip, first visit | 1.16 s (12) | 1.75 s (6) | 1.25 s (6) |
| the same, return visit | 1.11 s (12) | 1.72 s (6) | 1.14 s (6) |

On the NVIDIA card the scene was never turned away: the four pictures took 8 to 30 ms, and in one visit 207 ms and then 5 ms. SwiftShader took 51 ms or more, also the second time.

A test has to say what draws. A sandbox that hides `/dev/nvidia*` leaves a browser with software, although its settings ask for the card.

The page starts in the colour of the app's own page: dark, paper, or black in high contrast. As a Home Screen app the dark colour is a little lighter than in a tab, because the browser fills what the page can't reach with it.

A screen reader hears "WordPerch is opening" once: just after the app has taken the focus, or two seconds after the page has loaded if the app isn't there yet. After a failed start it hears the recovery page instead. Orca 50 with Chromium 156 showed why. Words that are on the page before it has loaded are never spoken. Words added shortly before the app takes the focus are dropped, up to 0.4 seconds before on a busy computer. Orca also takes `role="status"` for the browser's own status bar and says nothing, so the words have `aria-live` alone. They stay for a second after the opening, so they are heard on a short visit too.

After a graphics error, "Try again" lets the app draw without the graphics chip. Every moving picture then takes time from the reader, so the opening and the bird on the sign-in page keep still, and nothing is warmed up.

The security policy is unchanged. Everything comes from the reader's own server, and nothing is evaluated from text. [opening_page.py](../../../tests/integration/opening_page.py) checks this, the words, the place of the book, the still picture and the colours in both engines.

## The scenes

One engine draws them all ([opening/engine.js](../../../apps/flutter/web_reader/opening/engine.js)), and each scene is a small description in [opening/scenes](../../../apps/flutter/web_reader/opening/scenes). [tool/openings.py](../../../apps/flutter/tool/openings.py) joins the engine and one scene into a single file, so a page loads only the scene it plays.

Every scene lasts 1.5 seconds and ends in the pose, light and place of the sign-in page. The order follows the rule of the sign-in page ([opening_order.dart](../../../apps/flutter/lib/domain/opening_order.dart)): never the same scene twice in a row, and all of them before one returns. The browser keeps the order under `wordperch.openings`. Without storage the choice is random.

There are nine, one for each opening of the sign-in page. Coming home, Words take flight and Constellation came first, then Murmuration, One line, Bird of paper, Pop-up book, Peekaboo and First light.

A scene can bring three things of its own:

- `inks` adds shading that only this scene needs, so the others don't compile it
- `art` draws a sheet of cut-outs once, when the scene is made
- `stage.hidden` draws behind the book: nothing shows below the pages

To add a scene, write its file and compare its last frame with the sign-in page. Add its name to `SCENES` in `tool/openings.py` once it meets the limits: at most 60 KB compressed and never standing still for more than 100 ms, on a first and a return visit.

## Handing over to the app

The app says at its start that it will end the opening ([web_opening.dart](../../../apps/flutter/lib/data/web_opening.dart)). [OpeningCurtain](../../../apps/flutter/lib/reader/opening_curtain.dart) ends it as soon as the first page has its content. The opening then fades for 120 ms, wherever the scene is, and the page can be used from the first moment of the fade.

The opening is never kept on the screen to reach a length. On the sign-in page alone the scene may take up to 0.3 seconds more to come to its end. A page that is still waiting for its content keeps the opening instead of an empty page, but never for more than two seconds after the app's first frame. If it says nothing, the page ends the opening itself three seconds after that frame. `wordperchOpening.done` is a promise that settles when the opening is gone.

On the sign-in page the scene first hurries to its end, because the bird stays where it is. The scene that just played counts as that page's opening, and only the name and the form come in.

## Getting things ready

Nothing is warmed up under the opening. [QuietWarmUp](../../../apps/flutter/lib/reader/quiet_warm_up.dart) starts once Home, or the page a link leads to, is there and nothing has moved for 800 ms. It takes the steps of [warm_up.dart](../../../apps/flutter/lib/reader/warm_up.dart) one at a time. A step does a small piece of its work each time, until nothing is left of it. A touch, a key or a scroll stops it at once, and it goes on after three quiet seconds. A step that fails or takes longer than 250 ms is skipped.

The steps run in WebKit too. Playwright's WebKit 27.2 on Linux shows a blank page after them, because it hands over [the frame before](../../contributing/flutter-client.md#pictures-from-webkit-on-linux-are-one-frame-old). In Safari on the iOS 27.2 simulator the page stayed drawn.

A step stays in the list only if the first real use is faster with it, measured with and without it on the same quiet computer. Measured on 24 December 2026 with six first uses each, in Chromium 156 on an Intel UHD card at a load below 2, as the longest gap between two frames:

| Step | First use without | First use with | |
|---|---|---|---|
| The glass menu's shaders | 64 ms | 17 ms | kept |
| A sample of the Settings page | 163 ms | 152 ms | left out |
| A sample of a book page | 60 ms | 64 ms | left out |

Opening Settings and a book is slow because their pages are built then, and no sample can do that beforehand.
