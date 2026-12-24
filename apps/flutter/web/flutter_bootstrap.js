{{flutter_js}}
{{flutter_build_config}}
window.wpReport = scene => {
  if (parent !== window) parent.postMessage({scene}, location.origin);
};
window.addEventListener("message", e => {
  if (e.source === parent && e.origin === location.origin && window.wpSelect && typeof e.data?.scene === 'string') {
    window.wpSelect(e.data.scene, Boolean(e.data.still));
  }
});
// In the embedded WebKit review the accelerated path produced black JPEG textures.
// Isolate the fallback here until the real-device graphics qualification.
const webKit = /AppleWebKit/.test(navigator.userAgent) && !/(Chrome|Chromium|Edg)\//.test(navigator.userAgent);
window.wordperchWebKit = webKit;
window.addEventListener("flutter-first-frame", () => document.getElementById("launch")?.remove(), {once: true});
_flutter.loader.load({config: {canvasKitBaseUrl: "canvaskit/", canvasKitForceCpuOnly: webKit}});
for (const event of ["pointerdown", "keydown"]) {
  window.addEventListener(event, e => {
    if (parent !== window) parent.postMessage({interacting: true, escape: e.key === "Escape"}, location.origin);
  }, {capture: true});
}
