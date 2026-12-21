'use strict';
const kit = (() => {
  const files = new Map();
  let attached = false, active = null;
  let clip=null, start=0, end=0, callback=null;
  function pauseFilm(){
    const film=$('film');
    film.pause();
    if(callback!==null)film.cancelVideoFrameCallback(callback);
    callback=null;
  }
  function replay(){
    const film=$('film');
    if(!clip || !end)return;
    pauseFilm();
    film.currentTime=start;
    film.playbackRate=Number($('rate').value);
    film.play().catch(()=>notice('Use the local video controls to play this clip.'));
  }
  function monitor(){
    const film=$('film');
    if(!clip||!end||film.paused)return;
    if(film.currentTime>=end) film.currentTime=start;
    if(film.requestVideoFrameCallback && callback===null) {
      callback=film.requestVideoFrameCallback(()=>{callback=null;monitor();});
    }
  }
  function showRange(){
    $('comparison').querySelector('span').textContent='Local clip · '+start.toFixed(2)+'–'+end.toFixed(2)+' s';
  }
  function selected() {
    const pull=$('pull');
    if(!$('kitState').value && pull.dataset.lift===pull.value && pull.value!=='0'){
      return 'expand'+pull.value;
    }
    if(!$('kitState').value && activeTour()===chapterTrip && cursor){
      const target=chapterTrip.actions[cursor-1]?.[2];
      return target?.startsWith('kit:') ? target.slice(4) : null;
    }
    return $('kitState').value || pairing.match(
      $('scene').value, display, $('flow').value, cursor - 1, $('pull').value, model.reviewLayouts?.[display]
    );
  }
  function has() {
    return !!clip || attached || refs.has(display);
  }
  function detach() {
    if (active) URL.revokeObjectURL(active);
    active = null;
  }
  function show() {
    const image = $('reference').firstElementChild;
    const caption = $('comparison').querySelector('span');
    const lift = $('pull').dataset.lift;
    $('comparison').querySelector('span:last-child').textContent =
      lift && $('pull').value===lift ? 'Finger travel · '+lift+'%' : 'Live reader';
    detach();
    image.hidden=!!clip;
    $('film').hidden=$('loop').hidden=!clip;
    if(clip){showRange();return;}
    if (!attached) {
      image.src = refs.get(display);
      caption.textContent = 'Local capture';
      return;
    }
    const state = selected();
    const file = files.get(display+'-'+state);
    const step = activeTour()===chapterTrip && cursor ? chapterTrip.actions[cursor-1]?.[1] : null;
    const title = pairing.names[state] || model.scenes[state]?.[1] || state || step || model.scenes[$('scene').value]?.[1];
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
    if(clip){
      pauseFilm();
      $('film').removeAttribute('src');
      $('film').load();
      URL.revokeObjectURL(clip);
      clip=null;start=0;end=0;
      $('filmFile').value='';
      $('film').hidden=$('loop').hidden=true;
      $('reference').firstElementChild.hidden=false;
    }
    attached = false;
    files.clear();
    $('kitState').hidden = true;
    $('kitState').value = '';
    $('kitFiles').value = '';
    $('kitLabel').textContent = 'Load kit';
  }
  function init() {
    const film=$('film');
    $('filmLabel').onclick=()=>$('filmFile').click();
    $('filmFile').onchange=()=>{
      const file=$('filmFile').files[0];
      if(!file||!file.type.startsWith('video/'))return;
      clear();
      clip=URL.createObjectURL(file);
      film.muted=true;film.loop=true;
      film.src=clip;
      $('mode').value='split';
      closeMenu();workspace('compare');
    };
    film.onloadedmetadata=()=>{
      if(!clip||!Number.isFinite(film.duration))return;
      end=film.duration;showRange();
    };
    film.onerror=()=>{if(clip){clear();workspace('live');notice('This browser cannot play the selected clip.');}};
    film.onplay=monitor;
    film.ontimeupdate=monitor;
    $('inPoint').onclick=()=>{
      if(film.currentTime>=end)return notice('Choose a frame before the end of the range.');
      start=film.currentTime;showRange();
    };
    $('outPoint').onclick=()=>{
      if(film.currentTime<=start)return notice('Choose a frame after the start of the range.');
      end=film.currentTime;showRange();
    };
    $('rate').onchange=()=>film.playbackRate=Number($('rate').value);
    $('restart').onclick=replay;
    const states = [...new Set([...Object.keys(model.scenes),...Object.keys(pairing.names)])];
    for (const id of states) $('kitState').add(new Option(pairing.names[id] || model.scenes[id]?.[1] || id,id));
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
  return {init, has, clear, show, pauseFilm, replay, attached:()=>attached};
})();
