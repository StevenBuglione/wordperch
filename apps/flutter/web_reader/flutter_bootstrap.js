// Flutter's loader asks a small canvas what the browser can draw, then drops it. When the browser cleared that canvas
// away, often in the middle of the opening, the graphics process stood still for 100 to 200 ms on a busy computer with an
// NVIDIA card (#386). Held here, it is never cleared away.
const askCanvas = HTMLCanvasElement.prototype.getContext;
HTMLCanvasElement.prototype.getContext = function (...kind) {
  return window.wordperchAsked = askCanvas.apply(this, kind);
};
{{flutter_js}}
HTMLCanvasElement.prototype.getContext = askCanvas;
{{flutter_build_config}}
// Flutter puts a range label on its semantics wrapper. Native range
// inputs need an explicit association for VoiceOver and keyboard users.
// Keep Flutter responsible for values, events and the accessible name.
const rangeSelector = 'flt-semantics[aria-label][id] > input[role="slider"]';
function linkSlider(input) {
  if (!input.hasAttribute('aria-label') && !input.hasAttribute('aria-labelledby')) {
    input.setAttribute('aria-labelledby', input.parentElement.id);
  }
}
new MutationObserver(changes => {
  for (const change of changes) {
    if (change.type === 'attributes') {
      if (change.target.matches(rangeSelector)) linkSlider(change.target);
      if (change.target.localName === 'flt-semantics') {
        change.target.querySelectorAll(':scope > input[role="slider"]').forEach(linkSlider);
      }
      continue;
    }
    for (const node of change.addedNodes) {
      if (node.nodeType !== Node.ELEMENT_NODE) continue;
      if (node.matches(rangeSelector)) linkSlider(node);
      if (node.childElementCount) node.querySelectorAll(rangeSelector).forEach(linkSlider);
    }
  }
}).observe(document.body, {subtree: true, childList: true, attributeFilter: ['aria-label', 'role']});

// The loader probes WasmGC and WebGL. Older WebKit builds can
// expose GC without supporting the exception instructions Dart needs.
// A standalone Home Screen app may omit the Safari version altogether.
const webKit = navigator.vendor === 'Apple Computer, Inc.' ||
  (/AppleWebKit/.test(navigator.userAgent) && !/(Chrome|Chromium|Edg)\//.test(navigator.userAgent));
function webKitWasm() {
  const version = /Version\/(\d+)\.(\d+)/.exec(navigator.userAgent);
  if (version && (+version[1] < 26 || (+version[1] === 26 && +version[2] < 2))) return false;
  // A void function containing an empty try_table.
  return WebAssembly.validate(new Uint8Array([
    0,97,115,109,1,0,0,0, 1,4,1,96,0,0, 3,2,1,0, 10,8,1,6,0,31,64,0,11,11
  ]));
}
// Flutter hides what a screen reader reads behind a filter over the whole window. Without a graphics card WebKit works
// that filter out again for every change: 2.4 s at 2560 by 1600 pixels, and 0.07 s for the same page made transparent.
// Flutter needs the filter for sliders in Safari on iOS, so only WebKit under Linux does without it.
if (webKit && /^Linux/.test(navigator.platform)) {
  const plain = document.createElement('style');
  plain.textContent = 'flt-semantics-host > flt-semantics { filter: none !important; opacity: 0; }';
  document.head.append(plain);
}
// Firefox shares a canvas that isn't antialiased with its compositor. On NVIDIA under Linux, copying the page out of
// one to blur it behind glass took 650 ms, and 0.5 ms from an antialiased canvas, which stays in graphics memory (#362).
// Intel graphics copy quickly either way, and draw an antialiased canvas slower, so they keep the one Flutter asks for.
// Firefox starts the card's name with NVIDIA under Linux and with ANGLE on Windows. On iPhone it names itself FxiOS.
// Without WebGL the processor draws every page. The app then shows the sign-in page's still picture and holds the
// Notebook's moving light still (#367). Only Firefox is asked: both move well in WebKit and Chromium.
function firefoxCard() {
  if (!/ Firefox\//.test(navigator.userAgent)) return undefined;
  const gl = document.createElement('canvas').getContext('webgl2');
  if (!gl) return null;
  const card = gl.getParameter(gl.RENDERER) ?? '';
  gl.getExtension('WEBGL_lose_context')?.loseContext();
  return card;
}
const card = firefoxCard();
globalThis.wordperchWithoutWebGL = card === null;
if (/^NVIDIA/.test(card ?? '')) {
  const open = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (kind, options) {
    return open.call(this, kind, kind === 'webgl2' ? {...options, antialias: true} : options);
  };
}
let compatible = false;
try { compatible = sessionStorage.getItem('wordperch.compatible') === '1'; } catch (_) {}
const config = {
  canvasKitBaseUrl: 'canvaskit/',
  // Letters of other scripts come from this server, one small file at a time, when a page first needs them.
  fontFallbackBaseUrl: 'letters/@LETTERS@/',
  canvasKitForceCpuOnly: webKit,
  forceSingleThreadedSkwasm: webKit,
  wasmAllowList: { webkit: webKit && webKitWasm() },
};
if (compatible) config.renderer = 'canvaskit';
_flutter.loader.load({config});
