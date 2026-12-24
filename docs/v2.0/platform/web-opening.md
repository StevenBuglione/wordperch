# The opening of the web reader

The web reader opens with the WordPerch bird and its golden book while the app loads. The opening belongs to the page, not to the app: it starts before any app code has arrived, and it keeps moving while the app starts.

## Two layers

- **The page's own picture.** [index.html](../../../apps/flutter/web_reader/index.html) holds the book and the bird as SVG, and a short script that moves them with the browser's own animations of `transform` and `opacity`. It needs nothing else, so it is on screen first.
- **The scene.** A worker draws one scene with WebGL 2 on the same page's canvas. It first draws the scene once out of sight. When the graphics chip has finished that, it takes over from the page's picture at the same pose. The page's own bird waits one second for it, then flies in by itself.

The page's picture stays when the browser can't draw WebGL in a worker or when the scene's script fails. With reduced motion, from the system or from WordPerch's settings, one still picture is shown.

The security policy is unchanged. Everything comes from the reader's own server, and nothing is evaluated from text.

## The scenes

One engine draws them all ([opening/engine.js](../../../apps/flutter/web_reader/opening/engine.js)), and each scene is a small description in [opening/scenes](../../../apps/flutter/web_reader/opening/scenes). [tool/openings.py](../../../apps/flutter/tool/openings.py) joins the engine and one scene into a single file, so a page loads only the scene it plays.

Every scene lasts 1.5 seconds and ends in the pose, light and place of the sign-in page. The order follows the rule of the sign-in page ([opening_order.dart](../../../apps/flutter/lib/domain/opening_order.dart)): never the same scene twice in a row, and all of them before one returns. The browser keeps the order under `wordperch.openings`. Without storage the choice is random.

To add a scene, write its file, add its name to `SCENES` in `tool/openings.py` and compare its last frame with the sign-in page.

## Handing over to the app

The app says at its start that it will end the opening ([web_opening.dart](../../../apps/flutter/lib/data/web_opening.dart)). [OpeningCurtain](../../../apps/flutter/lib/reader/opening_curtain.dart) then gets things ready, waits until the first page has its content, and ends the opening. A scene that is still playing hurries to its end while the opening fades. The page can be used from the first moment of the fade.

The app never waits more than two seconds after its first frame. If it says nothing, the page ends the opening itself three seconds after that frame. `wordperchOpening.done` is a promise that settles when the opening is gone.

On the sign-in page the bird stays where it is. The scene that just played counts as that page's opening, and only the name and the form come in.

## Getting things ready

[warm_up.dart](../../../apps/flutter/lib/reader/warm_up.dart) lists what is drawn once under the opening, one small step each. A step that fails or takes longer than 250 ms is skipped. No step starts later than 100 ms after the first page has arrived.
