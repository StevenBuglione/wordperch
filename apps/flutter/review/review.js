const $ = selector => document.querySelector(selector);
let frame = $('iframe');
const params = new URLSearchParams(location.hash.slice(1));
const phone = matchMedia('(max-width: 800px)').matches;
const views = ['compare', 'kotlin', 'flutter'];
let view = views.includes(params.get('view')) ? params.get('view') : phone ? 'flutter' : 'compare';
let ready = false, running = false, timer, timeout, model;

function fit() {
  const { displays, frames } = model;
  const id = frames[$('#device').value][$('#scene').value];
  const [, w, h] = displays[id];
  const slot = $(view === 'kotlin' ? '#kotlin .slot' : '#flutter .slot');
  const body = document.body;
  const main = $('main');
  const spacing = $(view === 'kotlin' ? '#kotlin h2' : '#flutter h2').offsetHeight;
  const space = main.clientHeight - parseFloat(getComputedStyle(main).paddingBottom) - spacing;
  const limit = space * w / h;
  body.style.setProperty('--bound', Math.min(limit + (w < 600 ? 56 : 32), w + 56) + 'px');
  const ratio = Math.min(slot.clientWidth / w, space / h, 1);
  body.style.setProperty('--height', Math.ceil(h * ratio) + 'px');
  body.style.setProperty('--radius', (w < 600 ? 30 : id === 'tv' ? 5 : 13) * ratio + 'px');
  for (const box of [$('#screen'), $('#reference')]) {
    box.style.width = w * ratio + 'px';
    box.style.height = h * ratio + 'px';
  }
  frame.width = w;
  frame.height = h;
  frame.style.transform = 'scale(' + ratio + ')';
  $('#dimensions').textContent = w + ' × ' + h;
}
function queue() {
  clearTimeout(timer);
  if (running && ready) timer = setTimeout(() => {
    if ($('#scene').selectedIndex === $('#scene').length - 1) return play(false);
    step(1);
  }, 5100);
}
function play(on) {
  running = on;
  $('#play').dataset.active = on;
  $('#play span').textContent = on ? 'Pause' : 'Play';
  queue();
}
function step(n) {
  const s = $('#scene');
  s.selectedIndex = (s.selectedIndex + s.length + n) % s.length;
  show(true);
}
function show(navigate = false, restart = false) {
  const display = $('#device').value;
  const scene = $('#scene').value;
  const still = $('#still').checked;
  const [label, file, hint] = model.scenes[scene];
  $('#reference').alt = 'Kotlin · ' + model.displays[display][0] + ' · ' + label;
  const preview = model.frames[display][scene];
  const handoff = preview !== display && preview === 'phone';
  history.replaceState(null, '', '#' + new URLSearchParams({display, scene, view, still: +still}));
  document.body.dataset.view = view;
  for (const button of document.querySelectorAll('[data-view]')) {
    if (button.tagName === 'BUTTON') button.setAttribute('aria-pressed', view === button.dataset.view);
  }
  $('#kotlin').hidden = view === 'flutter';
  $('#flutter').hidden = view === 'kotlin';
  $('#kind').textContent = handoff ? 'Private phone preview' : preview !== display ? model.displays[preview][0] + ' preview' : 'Interactive';
  $('#hint').textContent = view === 'kotlin' ? 'Frozen reference. Choose Flutter to interact.' :
    handoff ? 'This step continues privately on the phone. The handoff is simulated.' :
    scene === 'answer' && display === 'tv' ? 'Inspect the passage or follow up by voice.' :
    scene === 'notes' && display === 'tv' ? 'Select Open privately for the phone editor.' : hint;
  $('#count').textContent = ($('#scene').selectedIndex + 1) + ' / ' + $('#scene').length;
  const src = 'reference/' + display + '-' + file + '.png';
  if ($('#reference').getAttribute('src') !== src) $('#reference').src = src;
  fit();
  if (restart || (navigate && !ready)) {
    ready = false;
    $('#status').hidden = false;
    $('#status').textContent = 'Opening Flutter…';
    // Navigating the same iframe keeps its WindowProxy. A queued report
    // from the previous display could then mark the new app ready and
    // redirect its scene before Flutter even loads. Retire that window.
    const next = frame.cloneNode(false);
    next.src = 'flutter/index.html?' + new URLSearchParams({display, scene, still: +still});
    frame.replaceWith(next);
    frame = next;
    clearTimeout(timeout);
    timeout = setTimeout(() => {
      if (!ready) { $('#status').textContent = 'Load paused. Retry by choosing the display again.'; play(false); }
    }, 18000);
  } else if (navigate) {
    frame.contentWindow.postMessage({scene, still}, location.origin);
  }
  queue();
}
async function start() {
  model = await (await fetch('manifest.json')).json();
  for (const [id, list, key, initial] of [['device',model.displays,'display',phone?'phone':'web'],['scene',model.scenes,'scene','home']]) {
    const select = $('#' + id);
    // Keep the original eight stops first. Group the expanded catalogue by task.
    const groups = new Map();
    for (const [name, [label]] of Object.entries(list)) {
      if (id === 'device') {
        select.add(new Option(label, name));
        continue;
      }
      const section = model.groups[name] || 'Overview';
      if (!groups.has(section)) {
        const group = document.createElement('optgroup');
        group.label = section;
        groups.set(section, group);
        select.append(group);
      }
      groups.get(section).append(new Option(label, name));
    }
    select.value = Object.hasOwn(list,params.get(key)) ? params.get(key) : initial;
    select.onchange = () => { play(false); show(true,id === 'device'); };
  }
  for (const b of document.querySelectorAll('#views button')) b.onclick = () => { view = b.dataset.view; show(); };
  $('#play').onclick = () => {
    if (!running && $('#scene').selectedIndex === $('#scene').length - 1) step(1);
    play(!running);
  };
  $('#next').onclick = () => { play(false); step(1); };
  $('#previous').onclick = () => { play(false); step(-1); };
  $('#reset').onclick = () => { play(false); show(true,true); };
  $('#still').checked = params.has('still') ? params.get('still') === '1' : matchMedia('(prefers-reduced-motion: reduce)').matches;
  $('#still').onchange = () => { play(false); show(true); };
  window.addEventListener('message', event => {
    if (event.origin !== location.origin || event.source !== frame.contentWindow) return;
    if (event.data?.interacting) return play(false);
    if (!Object.hasOwn(model.scenes, event.data?.scene)) return;
    if (!ready) {
      ready = true;
      $('#status').hidden = true;
      clearTimeout(timeout);
      queue();
    }
    if ($('#scene').value !== event.data.scene) {
      play(false);
      $('#scene').value = event.data.scene;
      show();
    }
  });
  new ResizeObserver(fit).observe($('main'));
  document.addEventListener('visibilitychange', () => { if(document.hidden) play(false); });
  play(false);
  show(true,true);
}
start().catch(() => { $('#status').textContent = 'Could not load this build. Reload to try again.'; });
