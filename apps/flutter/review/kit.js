'use strict';
const kit = (() => {
  const files = new Map();
  let attached = false, active = null;
  const extras = ['profile','xray','mini','playing','expand25','expand50','expand75','expand100'];
  const path = {
    'Read and listen':['home','library','search','search','details','reader','reader','reader','listen','playing','mini','mini','mini','playing','playing','listen','home','search'],
    'Read a chapter':['home','details','reader','details','home'],
    'Browse the library':['home','library','details','library'],
    'Focus reading':['reader','reader','reader','focus','focus','focus','focus'],
    'Ask about a book':['ask','chats','conversation','chats'],
    'Revisit a note':['notes','draft','library']
  };
  function selected() {
    if ($('kitState').value) return $('kitState').value;
    return (cursor && path[$('flow').value]?.[cursor - 1]) || $('scene').value;
  }
  function has() {
    return attached || refs.has(display);
  }
  function detach() {
    if (active) URL.revokeObjectURL(active);
    active = null;
  }
  function show() {
    const image = $('reference').firstElementChild;
    const caption = $('comparison').querySelector('span');
    detach();
    if (!attached) {
      image.src = refs.get(display);
      caption.textContent = 'Local capture';
      return;
    }
    const state = selected();
    const file = files.get(display+'-'+state);
    const title = model.scenes[state]?.[1] || state;
    if (!file) {
      caption.textContent = 'Missing · '+title;
      image.removeAttribute('src');
      image.alt = 'No kit reference for this display and state';
      return;
    }
    active = URL.createObjectURL(file);
    image.src = active;
    image.alt = 'Kit · '+title;
    caption.textContent = 'Kit · '+title;
  }
  function clear() {
    detach();
    attached = false;
    files.clear();
    $('kitState').hidden = true;
    $('kitState').value = '';
    $('kitFiles').value = '';
    $('kitLabel').textContent = 'Load kit';
  }
  function init() {
    const states = [...Object.keys(model.scenes),...extras];
    for (const id of states) $('kitState').add(new Option(model.scenes[id]?.[1] || id,id));
    const keys = new Set(Object.keys(model.displays).flatMap(id=>states.map(s=>id+'-'+s)));
    $('kitState').onchange=()=>workspace('compare');
    $('kitFiles').onchange=()=>{
      const chosen=Array.from($('kitFiles').files);
      clear();
      for (const file of chosen) {
        if (file.type!=='image/png'||file.size>12*1024*1024||!file.name.endsWith('.png')) continue;
        const key=file.name.slice(0,-4);
        if (keys.has(key)) files.set(key,file);
      }
      if (!files.size) return notice('Choose reference PNGs named like phone-home.png.');
      attached=true;
      $('kitState').hidden=false;
      $('kitLabel').textContent=files.size+' local';
      closeMenu();
      workspace('compare');
      notice('References stay in this tab. Discard clears the imported set.');
    };
  }
  return {init, has, clear, show, attached:()=>attached};
})();
