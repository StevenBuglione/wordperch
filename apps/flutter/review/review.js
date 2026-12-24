'use strict';
const $ = id => document.getElementById(id);
const wait = ms => new Promise(resolve => setTimeout(resolve, ms));
const fields = ['scene', 'device', 'state', 'theme', 'material', 'scale', 'flow'];
const refs = new Map();
const tabletTours = {};
const readerTours = {
  listenXray: {name:'Explore while listening', command:'listenGuide', actions:[
    ['scope','Change the scope'],['book','Look across the book so far'],
    ['person','Meet Mara'],['back','Return to X-Ray'],['dismiss','Return to the player'],
    ['tools','Open player controls'],['return','Reopen X-Ray']
  ]},
  profile: {name:'Explore settings', command:'accountMenu', actions:[
    ['inbox','Open Inbox'],['inboxBack','Return to Settings'],
    ['activity','Look at Reading activity'],['activityBack','Return to Settings'],
    ['reading','Check theme and text'],
    ['textSize','Review text sizes'],['sizeBack','Keep your text size'],['back','Back to Settings'],
    ['news','Open Notifications'],['newsBack','Return to Settings'],
    ['close','Close Settings'],['reopen','Open Settings again']
  ]},
  ask: {name:'Prepare a question', command:'askDraft', actions:[
    ['books','Choose a book'],['prompt','Draft a question'],['models','Review models'],
    ['resume','Return to your draft'],['history','Open chat history'],['return','Resume the draft']
  ]},
  note: {name:'Review and trace a note', command:'reviewNote', actions:[
    ['practice','Practice from memory'],['reveal','Reveal the answer'],['again','Try again'],
    ['note','Return to the note'],['source','Read the linked passage'],['back','Resume the note'],
    ['filter','Follow the maps tag'],['clear','Clear the filter'],['reopen','Reopen the note']
  ]},
  notes: {name:'Organize notes', command:'notebook', actions:[
    ['tools','Open Notebook tools'],['select','Select notes'],['mark','Choose a note'],
    ['stop','Finish selecting'],['highlights','Review highlights'],['return','Back to notes'],
    ['search','Search the notebook'],['cancel','Return to recent notes']
  ]},
  chapters: {name:'Find a chapter', command:'contents', actions:[
    ['marks','Check bookmarks'],['list','Return to chapters'],['dismiss','Return to the page'],
    ['reveal','Reveal reading controls'],['open','Reopen contents']
  ]},
  display: {name:'Adjust the page', command:'appearance', actions:[
    ['sepia','Switch to Sepia'],['layout','Preview page layout'],['back','Return to display'],
    ['night','Switch to Night'],['dismiss','Return to the page'],['open','Reopen display']
  ]}
};
function supportsTours(id){return model.touchTours.includes(id) || !!model.reviewLayouts[id];}
const phoneBook={name:'Explore the book',command:'bookReview'};
const phoneServer={name:'Review Your server',command:'ownerReview'};
const phoneAppearance={name:'Adjust the page',command:'appearance'};
function tourForDevice(id) {
  if(id==='phone' && $('scene').value==='details' && $('state').value==='standard')return phoneBook;
  if(id==='phone' && $('scene').value==='display' && $('state').value==='standard')return phoneAppearance;
  if($('scene').value==='admin' && supportsTours(id) && !model.reviewLayouts[id])return $('state').value==='owner' ? phoneServer : null;
  const tour=readerTours[$('scene').value];
  if(tour?.display && id!==tour.display)return null;
  if(tour?.larger && ['phone','small','landscape'].includes(id))return null;
  if(model.reviewLayouts[id] && tabletTours[$('scene').value]){
    if($('state').value!=='standard')return null;
    return model.reviewLayouts[id]==='landscape' && $('scene').value==='library' ? tabletTours.landscapeNavigation : tabletTours[$('scene').value];
  }
  return supportsTours(id) && tour && $('state').value===(tour.state||'standard') ? tour : null;
}
const chapterTrip = {name:'Study one chapter', command:'chapterJourney'};
const phoneTrip = {name:'Read from Home', command:'phoneJourney'};
const focusPace = {name:'Long words and speed',command:'focusPace'};
const focusStyle = {name:'Customize Focus',command:'focusStyle'};
function offersFocusStyle(id) {
  return ['phone','small','landscape'].includes(id) && $('scene').value==='focus' && $('state').value==='standard';
}
const forms = {name:'Review forms', command:'settingsReview'};
function chooseReaderTour(id) {
  const trip=$('phoneTrip');
  trip.hidden=trip.disabled=!(supportsTours(id) && $('scene').value==='home' && $('state').value==='standard');
  const chapter=$('chapterTrip');
  chapter.hidden=chapter.disabled=trip.disabled || id!=='phone';
  if((trip.disabled && trip.selected)||(chapter.disabled && chapter.selected))$('flow').selectedIndex=0;
  const style=$('focusStyle'), pace=$('focusPace');
  style.hidden=style.disabled=!offersFocusStyle(id);
  pace.hidden=pace.disabled=style.disabled;
  if(style.disabled && (style.selected||pace.selected))$('flow').selectedIndex=0;
  const tour=tourForDevice(id);
  if(!style.disabled && !tour && !pace.selected)style.selected=true;
  const option=$('readerTour');
  const alternate=$('formTour');
  const available=tour?.command==='settingsReview';
  alternate.hidden=alternate.disabled=!available;
  if(tour){
    option.value=option.textContent=tour.name;
    option.hidden=option.disabled=false;
    if(!style.selected && !pace.selected && (!available || !alternate.selected))option.selected=true;
  }else{
    if(option.selected||alternate.selected)$('flow').selectedIndex=0;
    option.hidden=option.disabled=true;
  }
}
function activeTour(){
  if($('chapterTrip').selected && !$('chapterTrip').disabled)return chapterTrip;
  if($('phoneTrip').selected && !$('phoneTrip').disabled)return phoneTrip;
  if($('focusPace').selected && !$('focusPace').disabled)return focusPace;
  if($('focusStyle').selected && !$('focusStyle').disabled)return focusStyle;
  if($('formTour').selected && !$('formTour').disabled)return forms;
  return $('readerTour').selected ? tourForDevice($('device').value) : null;
}
function stepsForFlow(){
  return activeTour()?.actions.map(step=>step[1]) || model.journeys[$('flow').value];
}
function stepCommand(index){
  const tour=activeTour();
  return tour ? tour.command+'/'+tour.actions[index][0] : 'step/'+$('flow').value+'/'+index;
}
let freshSheet=false;
let model, player, running = false, busy = false, cursor = 0;
let generation = 0, view = 'live', messageTimer, display, ready = false;
const paths = {
  home:'M3 11 12 3l9 8v10h-6v-7H9v7H3Z',
  library:'M4 4v16M9 4v16m5-15 5 15',
  search:'M17 17l5 5M18 10a8 8 0 1 1-16 0 8 8 0 0 1 16 0',
  details:'M5 20V5a2 2 0 0 1 2-2h12v18H7a2 2 0 0 1 0-4h12',
  author:'M3 21a9 8 0 0 1 18 0M16 7a4 4 0 1 1-8 0 4 4 0 0 1 8 0',
  series:'m2 8 10-5 10 5-10 5Zm0 5 10 5 10-5M2 17l10 5 10-5',
  reader:'M2 4q5-2 10 2 5-4 10-2v15q-5-2-10 2-5-4-10-2Zm10 2v15',
  focus:'M3 9V3h6m6 0h6v6m0 6v6h-6m-6 0H3v-6m5-3h8',
  listen:'M3 9v6m5-9v12m5-15v18m5-14v10m4-7v4',
  ask:'M21 11a9 8 0 0 1-12 8l-6 2 1-7a9 8 0 1 1 17-3',
  chats:'M3 6h18M3 12h14M3 18h9',
  notes:'M4 4h12v17H4ZM8 4v17m13-16v11l-1 3',
  highlights:'m4 15 9-10 5 5-9 10-5-5ZM3 21h15',
  settings:'M3 6h18M3 12h18M3 18h18M8 4v4m8 2v4m-6 2v4',
  components:'M3 3h7v7H3ZM14 3h7v7h-7ZM3 14h7v7H3Zm11 0h7v7h-7Z'
};
function notice(text) {
  $('message').textContent = text;
  $('message').hidden = false;
  clearTimeout(messageTimer);
  messageTimer = setTimeout(() => $('message').hidden = true, 4200);
}
function configuration() {
  const q = new URLSearchParams();
  for (const id of fields) q.set(id === 'device' ? 'display' : id, $(id).value);
  if ($('motion').checked) q.set('motion','reduced');
  return q;
}
function setValues() {
  const values = new URLSearchParams(location.hash.slice(1));
  for (const id of fields) {
    const key = values.get(id === 'device' ? 'display' : id);
    $(id).value = key || '';
    if ($(id).selectedIndex < 0) $(id).selectedIndex = 0;
  }
  $('motion').checked = values.get('motion') === 'reduced';
}
function updateLink() {
  const link=configuration();
  if(cursor)link.set('step',cursor);
  history.replaceState(null,'','#' + link);
  for (const btn of $('scenes').children) {
    if (btn.type) btn.setAttribute('aria-current', String(btn.value === $('scene').value));
  }
  $('size').textContent = model.displays[$('device').value].slice(1).join(' × ');
}
function layout() {
  if (!model) return;
  const [,w,h] = model.displays[$('device').value];
  const rect = $('stage').getBoundingClientRect();
  const gap = document.body.classList.contains('present') ? 0 : rect.width < 760 ? 14 : 46;
  const split = view === 'compare' && $('mode').value === 'split';
  const zoom = Math.max(.01,Math.min((rect.width - gap - (split ? 18 : 0))/(w*(split ? 2 : 1)),(rect.height-gap)/h,1.4));
  for (const id of ['reference','frame']) {
    $(id).style.width = w*zoom+'px';
    $(id).style.height = h*zoom+'px';
    $(id).classList.toggle('phone',w<500);
    $(id).style.setProperty('--zoom',zoom);
  }
  if (player) {
    player.width = w;
    player.height = h;
    player.style.transform = 'scale('+zoom+')';
  }
  $('board').classList.toggle('overlay',view === 'compare' && !split);
  $('board').classList.toggle('diff',$('mode').value === 'diff');
  $('wipe').hidden = $('mode').value !== 'wipe';
}
function workspace(next) {
  if (next === 'compare' && !kit.has()) {
    notice('Capture this display first, then change a screen or appearance.');
    return;
  }
  view=next;
  $('message').hidden=true;
  for (const name of ['live','grid','compare']) $(name).setAttribute('aria-pressed',String(view===name));
  $('reference').hidden = $('mode').hidden = $('comparison').hidden = view!=='compare';
  if (view==='compare') kit.show();else kit.pauseFilm();
  $('board').hidden = view==='grid';
  $('gallery').hidden = view!=='grid';
  $('pin').disabled = !ready || view==='grid';
  $('full').disabled = view==='grid';
  layout();
}
function enable(on) {
  ready=on;
  $('play').disabled = $('next').disabled = !on;
  $('pin').disabled = !on || view==='grid';
}
function progress(label) {
  const steps=stepsForFlow();
  $('track').replaceChildren(...steps.map((_,i)=>{
    const line=document.createElement('i');
    line.classList.toggle('seen',i<cursor);
    return line;
  }));
  const step=label ?? (cursor===0?'Press play or explore freely':cursor===steps.length?'Complete · explore or replay':steps[cursor-1]);
  $('step').textContent=pairing.stepTitle(display,step);
  if (view==='compare' && kit.attached()) kit.show();
  $('play').setAttribute('aria-label',running?'Pause journey':'Play journey');
  $('play').firstElementChild.firstElementChild.setAttribute('d',running?'M6 4h4v16H6Zm8 0h4v16h-4Z':'M6 4 20 12 6 20Z');
}
function pause(manual=false) {
  if (running || manual) {
    running=false;
    if (manual) {cursor=0;updateLink();}
    progress(manual?'Exploring freely · play to restart':undefined);
  }
}
function iframe(device,scene,holder) {
  const f=document.createElement('iframe');
  f.title='WordPerch reader · '+model.displays[device][0];
  f.allow='microphone \'none\'; camera \'none\'';
  const q=configuration();
  q.set('display',device); q.set('scene',scene);
  f.src='flutter/index.html?'+q;
  f.width=model.displays[device][1];
  f.height=model.displays[device][2];
  holder.replaceChildren(f);
  return f;
}
async function waitFor(f,ticket) {
  for(let i=0; i<350 && ticket===generation;i++){
    if(f.contentWindow?.wpStudio) return true;
    await wait(100);
  }
  if(ticket===generation) throw Error('Reader unavailable. Reset to try again.');
  return false;
}
async function drive(f,command) {
  const result=await f.contentWindow.wpStudio(command);
  if (result.startsWith('Failed:')) throw Error(result);
  return result;
}
function openLink(){
  const values = new URLSearchParams(location.hash.slice(1));
  setValues();
  chooseReaderTour($('device').value);
  const step=Number(values.get('step'));
  const valid=(activeTour() || ($('scene').value==='home' && $('state').value==='standard'))
    && Number.isInteger(step) && step>0 && step<=stepsForFlow().length;
  return load(false,valid?step:0);
}
async function replay(frame,ticket,count){
  for(let i=0;i<count && ticket===generation;i++){
    await drive(frame,stepCommand(i));
  }
}
async function load(resize=false,restore=0) {
  const ticket=++generation;
  running=false;
  busy=false;
  const target=$('device').value;
  const sameRole=(target==='tv')===(display==='tv');
  const switchingTrip=($('phoneTrip').selected && !supportsTours(target)) || ($('chapterTrip').selected && target!=='phone');
  const switchingSheet=switchingTrip || resize && tourForDevice(display)!==tourForDevice(target);
  const keep=resize && sameRole && !switchingSheet && ready && player;
  display=target;
  $('pull').closest('label').hidden=display==='tv';
  chooseReaderTour(display);
  for(const choice of $('flow').options){
    if(choice.id==='chapterTrip'||choice.id==='phoneTrip'||choice.id==='readerTour'||choice.id==='formTour'||choice.id==='focusStyle'||choice.id==='focusPace')continue;
    choice.hidden=choice.disabled=display==='tv'&&model.privateJourneys.includes(choice.value);
  }
  const privateFlow=$('flow').selectedOptions[0].disabled;
  if(privateFlow)$('flow').selectedIndex=0;
  $('pull').value='0';
  enable(false);
  $('gallery').replaceChildren();
  if(view==='grid'||!kit.has())workspace('live');
  if(resize&&!keep)restore=cursor;
  if(privateFlow || switchingSheet || ($('scene').value!=='home' && !activeTour()))restore=0;
  if(!keep) cursor=0;
  progress();
  updateLink();
  const admin=$('scene').value.startsWith('admin');
  if($('scene').value==='signin'){
    notice(display==='tv'?'Sample TV pairing only. The code cannot link a device.':'Sample sign-in only. Do not enter real account information.');
  }else if(pairing.roleGuard(display,$('scene').value)){
    notice('This action is private. The display stays in the reader.');
  }else if(admin && $('state').value!=='owner'){
    notice('Reader access only. Choose Sample owner in Environment to review administration.');
  }
  $('status').hidden=!!keep;
  $('status').textContent='Opening the reader…';
  if (!keep) {
    freshSheet=!!activeTour() && !restore;
    player=iframe(display,$('scene').value,$('frame'));
  }
  layout();
  try{
    if(!await waitFor(player,ticket)||ticket!==generation)return;
    if(keep) await drive(player,'resize/'+display);
    else if(restore){
      $('status').textContent='Replaying the selected step…';
      await replay(player,ticket,restore);
      if(ticket!==generation)return;
      cursor=restore;
      progress();
      updateLink();
    }
    if(ticket!==generation)return;
    $('status').hidden=true;
    enable(true);
  }catch(error){if(ticket===generation)$('status').textContent=error.message;}
}
async function gallery(){
  if(view==='grid')return;
  pause();
  const ticket=++generation;
  busy=false;
  workspace('grid');
  $('pull').value='0';
  enable(false);
  $('status').hidden=true;
  $('frame').replaceChildren();
  player=null;
  const trip=activeTour();
  const canReplay=id=>{
    if(!trip)return true;
    if(trip===chapterTrip)return id==='phone';
    if(trip===phoneTrip)return supportsTours(id);
    if(trip===focusStyle||trip===focusPace)return offersFocusStyle(id);
    const tour=tourForDevice(id);
    return trip===forms ? tour?.command==='settingsReview' : trip===tour;
  };
  const cards=[];
  for(const [id,[label,w,h]] of Object.entries(model.displays)){
    const card=document.createElement('button');
    const caption=document.createElement('div');
    const measure=document.createElement('span');
    measure.textContent=w+' × '+h;
    caption.append(label,measure);
    const image=new Image();
    image.alt='';
    card.append(image,caption);
    card.dataset.ready='false';
    card.onclick=()=>{$('device').value=id; load(false,canReplay(id)?cursor:0);};
    $('gallery').append(card);
    cards.push({id,w,h,card,image});
  }
  const host=document.createElement('div');
  host.inert=true;
  host.setAttribute('aria-hidden','true');
  host.style.cssText='position:fixed;inset:0;overflow:hidden;pointer-events:none;opacity:.001;z-index:8';
  document.body.append(host);
  try{
    let f,previousReplay;
    const sheet=tabletTours[$('scene').value] || readerTours[$('scene').value];
    for(const {id,w,h,card,image} of cards){
      if(ticket!==generation)return;
      const replayHere=canReplay(id);
      if(!f || id==='tv' || sheet || previousReplay!==replayHere){
        f=iframe(id,$('scene').value,host);
        if(!await waitFor(f,ticket))return;
        await wait($('state').value==='loading'?400:1900);
        if(['standard','catalogue'].includes($('state').value)&&['home','details','author','series','library','search'].includes($('scene').value))await drive(f,'settle');
        if(replayHere)await replay(f,ticket,cursor);
        previousReplay=replayHere;
      }else{
        f.width=w; f.height=h;
        await drive(f,'resize/'+id);
        await wait(550);
      }
      if(ticket!==generation)return;
      image.src=await drive(f,'snapshot/small');
      card.dataset.ready='true';
    }
  }catch(e){if(ticket===generation)notice(e.message);}
  finally{host.remove();}
}
async function advance(automatic) {
  if(busy||!ready)return;
  const name=$('flow').value,steps=stepsForFlow();
  if(cursor===steps.length)cursor=0;
  if(cursor===0 && !(freshSheet && activeTour())){
    if(!activeTour()){
      $('scene').value='home';
      $('state').value='standard';
    }
    await load();
    if(!ready||name!==$('flow').value)return;
  }
  $('pull').value='0';
  freshSheet=false;
  const ticket=generation;
  busy=true;
  running=automatic;
  $('next').disabled=true;
  try{
    do{
      progress(steps[cursor]);
      if(!automatic && view==='compare')kit.replay();
      await drive(player,stepCommand(cursor));
      if(ticket!==generation)return;
      cursor++;
      updateLink();
      progress();
      if(automatic&&cursor<steps.length)await wait(1400);
    }while(running&&cursor<steps.length&&ticket===generation);
  }catch(e){
    if(ticket===generation){
      notice('Stopped at “'+steps[cursor]+'”. '+e.message);
      cursor=0;
      updateLink();
    }
  }finally{
    if(ticket===generation){
      busy=false;running=false;$('next').disabled=false;progress();
    }
  }
}
function closeMenu(){
  document.querySelector('aside').classList.remove('open');
  $('environment').setAttribute('aria-expanded','false');
}
function present(on) {
  document.body.classList.toggle('present',on);
  $('leave').hidden=!on;
  if(on)player?.focus();
}
async function init(){
  model=await (await fetch('manifest.json')).json();
  focusStyle.actions=model.focusStyle;
  focusPace.actions=model.focusPace;
  phoneBook.actions=model.phoneBookReview;
  phoneAppearance.actions=model.appearanceReview;
  chapterTrip.actions=model.chapterJourney;
  phoneTrip.actions=model.phoneJourney;
  for(const [scene,actions] of Object.entries(model.tabletReview||{})){
    const name={library:'Navigate without losing your place',listenChapters:'Choose a chapter while listening',profile:'Explore the account menu',settings:'Review display preferences'}[scene];
    tabletTours[scene]={name,command:'tabletReview/'+scene,actions};
  }
  tabletTours.landscapeNavigation={...tabletTours.library,actions:model.landscapeNavigation};
  forms.actions=model.formReview;
  phoneServer.actions=model.serverReview;
  for(const scene of ['pdf','scan','comic']) {
    readerTours[scene]={name:'Inspect original pages',command:'printReview',actions:model.printReview};
  }
  readerTours.focus={name:'Resume across reading modes',display:'phone',command:'focusReview',actions:model.focusReview};
  readerTours.person={name:'Follow a connection',command:'connectionReview',actions:model.connectionReview};
  readerTours.signin={name:'Recover sign-in',display:'phone',command:'accessReview',actions:model.accessReview};
  readerTours.talk={name:'Talk about the crossing',larger:true,command:'voiceReview',actions:model.voiceReview};
  readerTours.editor={name:'Edit and revisit a note',command:'writingReview',actions:model.writingReview};
  readerTours.bookAsk={name:'Recap and test yourself',command:'studyReview',actions:model.studyReview};
  readerTours.selection={name:'Keep a question open',larger:true,command:'questionReview',actions:model.questionReview};
  readerTours.controls={name:'Read with X-Ray',command:'passageReview',actions:model.passageReview};
  readerTours.author={name:'Explore a large catalogue',display:'phone',state:'catalogue',command:'catalogueReview',actions:model.catalogueReview};
  readerTours.search={name:'Find a book by author',display:'phone',command:'discoveryReview',actions:model.discoveryReview};
  readerTours.details={name:'Explore the book',command:'bookReview',actions:model.bookReview};
  readerTours.settings={name:'Review preferences',command:'settingsReview',actions:model.settingsReview};
  readerTours.admin={name:'Review administration',state:'owner',command:'ownerReview',actions:model.ownerReview};
  for (const [id,[group,label]] of Object.entries(model.scenes)){
    const last=$('scene').lastElementChild;
    let parent=last;
    if(!last || last.label!==group){
      parent=document.createElement('optgroup');
      parent.label=group;
      $('scene').append(parent);
      const title=document.createElement('h2');
      title.textContent=group;
      $('scenes').append(title);
    }
    parent.append(new Option(label,id));
    const btn=document.createElement('button');
    btn.value=id;
    btn.innerHTML='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="'+(paths[id]||paths.details)+'"/></svg>';
    btn.append(label);
    btn.onclick=()=>{$('scene').value=id;load();};
    $('scenes').append(btn);
  }
  for(const [id,[label]] of Object.entries(model.displays))$('device').add(new Option(label,id));
  for(const [id,label] of Object.entries(model.states))$('state').add(new Option(label,id));
  for(const label of Object.keys(model.journeys))$('flow').add(new Option(label,label));
  const trip=new Option(phoneTrip.name,phoneTrip.name);
  trip.id='phoneTrip';
  $('flow').add(trip);
  const chapter=new Option(chapterTrip.name,chapterTrip.name);
  chapter.id='chapterTrip';
  $('flow').add(chapter);
  const extra=new Option();
  extra.id='readerTour';
  extra.hidden=extra.disabled=true;
  $('flow').add(extra);
  const second=new Option(forms.name,forms.name);
  second.id='formTour';
  second.hidden=second.disabled=true;
  $('flow').add(second);
  const style=new Option(focusStyle.name,focusStyle.name);
  style.id='focusStyle';
  style.hidden=style.disabled=true;
  $('flow').add(style);
  const pace=new Option(focusPace.name,focusPace.name);
  pace.id='focusPace';
  pace.hidden=pace.disabled=true;
  $('flow').add(pace);
  $('device').onchange=()=>load(true);
  for(const id of ['state','scene','theme','material','motion','scale']) $(id).onchange=()=>load();
  $('flow').onchange=()=>{
    pause();cursor=0;updateLink();progress();
    if(busy || activeTour())load();
  };
  $('pull').onchange=async()=>{
    if(busy || !ready || view==='grid'){
      $('pull').value='0';
      notice('Pause the walkthrough on the player to inspect its movement.');
      return;
    }
    const phase=$('pull').value;
    $('pull').disabled=true;
    try{
      const state=JSON.parse(await drive(player,'pull/'+phase));
      $('pull').dataset.lift=state.lift ? phase : '';
      if(phase==='slow')$('pull').value='0';
      if(view==='compare' && kit.attached())kit.show();
    }catch(e){
      $('pull').value='0';
      notice(e.message);
    }finally{
      $('pull').disabled=false;
    }
  };
  $('reset').onclick=()=>load();
  $('defaults').onclick=()=>{
    for(const id of ['state','theme','material','scale'])$(id).selectedIndex=0;
    $('motion').checked=false;
    load();
  };
  $('environment').onclick=()=>$('environment').setAttribute('aria-expanded',document.querySelector('aside').classList.toggle('open'));
  document.addEventListener('pointerdown',e=>{if(!e.target.closest('aside,#environment'))closeMenu();});
  $('play').onclick=()=>running?pause():advance(true);
  $('next').onclick=()=>advance(false);
  $('mode').onchange=layout;
  $('wipe').oninput=()=>$('board').style.setProperty('--cut',(100-$('wipe').value)+'%');
  $('full').onclick=()=>present(true);
  $('leave').onclick=()=>present(false);
  $('compare').onclick=()=>{if(view==='grid')load(false,cursor);workspace('compare');};
  $('live').onclick=()=>view==='grid'?load(false,cursor):workspace('live');
  $('grid').onclick=gallery;
  $('pin').onclick=async()=>{
    const target=display;
    try{
      const snapshot=await drive(player,'snapshot');
      kit.clear();
      refs.set(target,snapshot);
      notice('Captured '+model.displays[target][0]+' in this tab. Change a setting, then compare.');
      if(view==='compare')workspace('compare');
    }catch(e){notice(e.message);}
  };
  $('forget').onclick=()=>{kit.clear();refs.delete(display);$('reference').firstElementChild.removeAttribute('src');workspace('live');};
  $('copy').onclick=async()=>{
    try{await navigator.clipboard.writeText(location.href);notice('Copied the sample setup. Drafts and captures stay here.');}
    catch{window.prompt('Copy the sample setup link',location.href);}
  };
  window.addEventListener('message',e=>{
    if(e.origin!==location.origin||e.source!==player?.contentWindow||!e.data?.interacting)return;
    closeMenu();
    freshSheet=false;
    if(e.data.escape)present(false);
    if($('pull').value!=='0'){
      $('pull').value='0';
      drive(player,'release').catch(e=>notice(e.message));
    }
    if(ready&&(cursor||running||busy)){generation++;busy=false;$('next').disabled=false;pause(true);}
  });
  window.addEventListener('keydown',e=>{if(e.key==='Escape'){present(false);closeMenu();}});
  window.addEventListener('hashchange',openLink);
  new ResizeObserver(layout).observe($('stage'));
  $('kitLabel').onclick=()=>$('kitFiles').click();
  kit.init();
  await openLink();
}
init().catch(e=>{$('status').textContent='Studio could not open. '+e.message;});
