{{flutter_js}}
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

const webKit = /AppleWebKit/.test(navigator.userAgent) && !/(Chrome|Chromium|Edg)\//.test(navigator.userAgent);
_flutter.loader.load({config: {canvasKitBaseUrl: "canvaskit/", canvasKitForceCpuOnly: webKit}});
