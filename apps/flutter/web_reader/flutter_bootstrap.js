{{flutter_js}}
{{flutter_build_config}}
const webKit = /AppleWebKit/.test(navigator.userAgent) && !/(Chrome|Chromium|Edg)\//.test(navigator.userAgent);
_flutter.loader.load({config: {canvasKitBaseUrl: "canvaskit/", canvasKitForceCpuOnly: webKit}});
