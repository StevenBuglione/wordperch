'use strict';
(async () => {
  const $ = id=>document.getElementById(id);
  const bundle = window.localEvidence;
  const model = bundle?.model || await (await fetch('manifest.json')).json();
  const records = [], urls = [];
  let images = bundle?.images || {}, timer = null, frames = [], reference;
  const device = $('device'), item = $('item'), time = $('time'), compare = $('compare');
  for(const [id,[name]] of Object.entries(model.displays))device.add(new Option(name,id));
  function add(group,title,scene,flow,index) {
    records.push({title,scene,flow,index});
    let list = [...item.children].find(g=>g.label===group);
    if(!list){list=document.createElement('optgroup');list.label=group;item.append(list);}
    list.append(new Option(title,scene));
  }
  function options(scene){
    const tv=device.value==='tv';
    item.replaceChildren();
    records.length=0;
    for(const [id,[group,title]] of Object.entries(model.scenes))add(group,title,id);
    for(const [flow,steps] of Object.entries(model.journeys)){
      if(tv && model.privateJourneys.includes(flow))continue;
      steps.forEach((title,i)=>{
        const label=pairing.stepTitle(device.value,title);
        add(flow,(i+1)+' · '+label,flow.replaceAll(' ','-')+'-'+i,flow,i);
      });
    }
    if(device.value==='phone')add('Browse','Slide between tabs','home-tabs');
    if(device.value==='phone' && model.catalogueReview)add('Browse','Explore a large catalogue','catalogueTrip');
    if(device.value==='phone' && model.chapterJourney)add('Reading','Study one chapter','chapterTrip');
    if(!tv){
      for(const phase of [25,50,75])add('Listening','Pull '+phase+'%','pull'+phase);
      add('Listening','Release and return','cancel');
      if(device.value==='phone'){
        add('Listening','Tap to expand','listen-expand');
        for(const phase of [25,50,75])add('Listening','Lift '+phase+'%','expand'+phase);
      }
    }
    for(const key of ['loading','empty','unshared','offline','error','retry','missing','long','restricted','contrast','solid','largeType','reduced']){
      add('Environment',model.states[key]||({retry:'After retry',contrast:'High contrast',solid:'Solid controls',largeType:'200% type',reduced:'Reduced motion'})[key],'case-'+key);
    }
    if(records.some(r=>r.scene===scene))item.value=scene;
  }
  function stop(){
    clearInterval(timer);timer=null;
    $('play').textContent='Replay samples';
  }
  function show(id,source){
    const el=$(id);
    if(source){el.src=source;el.alt=$(id==='original'?'left':'right').textContent;}
    else{el.removeAttribute('src');el.alt='No matching frame';}
  }
  function paint(){
    const [src,label,paired]=frames[Number(time.value)];
    compare.hidden=frames[time.value]!==frames.at(-1) || !!paired || compare.length<2;
    const [left,caption]=paired || reference[compare.hidden?0:compare.selectedIndex];
    $('left').textContent=caption;
    show('original',left);
    $('right').textContent='Studio · '+label;
    show('current',src);
  }
  function refresh(){
    stop();
    const {scene,title,flow,index} = records.find(record=>record.scene===item.value);
    const id=device.value, key=id+'-'+scene;
    const buildFor=frame=>bundle?.revisions?.[frame]??bundle?.builds?.[id];
    if(bundle)$('build').textContent=buildFor(key)||bundle.build;
    const lookup=(group,name)=>images[group+'/'+id+'-'+name+'.png'];
    const tablet=model.reviewLayouts?.[id];
    const opening=id==='phone' && scene==='listen-expand';
    const sliding=id==='phone' && scene==='home-tabs';
    const match=opening?'expand100':scene==='catalogueTrip'?'author':scene==='chapterTrip'?'home':pairing.match(scene,id,flow,index,null,tablet);
    const exact=match && lookup('Kit',match);
    const before=lookup('Before',scene);
    const prior=flow && index ? lookup('Review',flow.replaceAll(' ','-')+'-'+(index-1)) :
      scene==='cancel'?lookup('Review','pull75'):null;
    const guarded=pairing.roleGuard(id,scene);
    const area=model.scenes[scene]?.[0];
    const related=({'Understand':'ask','Write':'notes','Read':'reader','Manage':'profile',
      'Browse':'library','Administration':'settings'})[area];
    const ref=guarded?null:
      exact || before || prior || lookup('Kit',related) || lookup('Review','home');
    const caption=guarded?'Private action · unavailable on TV':exact?'Kit · '+(pairing.names[match]||match):
      before?'Earlier Studio · no kit frame':prior?'Previous step · no kit frame':
      lookup('Kit',related)?'Related kit layout · '+related:'Home for context · no kit frame';
    const source=['phone','small','landscape'].includes(id)?'iPhone':'iPad';
    const guide=bundle?.guides?.[source+'-'+(scene==='catalogueTrip'?'author':scene)];
    const adapted=guide&&!exact&&!guarded;
    const interaction=guide && [guide[0],guide[1]+' · interaction reference'];
    reference=[adapted?interaction:[ref,caption]];
    if(!guarded && !sliding){
      if(exact && interaction)reference.push(interaction);
      if(before && (exact || adapted))reference.push([before,'Earlier Studio · same screen']);
    }
    compare.replaceChildren(...reference.map(([,label],i)=>new Option(label.split(' · ')[0],i)));
    frames=[];
    if(prior)frames.push([prior,'Before action',[prior,'Studio · before action']]);
    const sameBuild=name=>buildFor(key)===buildFor(id+'-'+name);
    const sequence=(tablet==='landscape' && scene==='library' && model.landscapeNavigation) || (tablet && model.tabletReview?.[scene]) || {
      home:model.phoneJourney,
      catalogueTrip:model.catalogueReview,
      chapterTrip:model.chapterJourney,
      search:model.discoveryReview,
      details:id==='phone' && model.phoneBookReview ? model.phoneBookReview : model.bookReview,
      controls:model.passageReview,
      focus:id==='phone' && model.focusReview,
      person:model.connectionReview,
      signin:model.accessReview,
      talk:model.voiceReview,
      editor:model.writingReview,
      bookAsk:model.studyReview,
      selection:model.questionReview,
      ...Object.fromEntries(['pdf','scan','comic'].map(format=>[format,model.printReview])),
      accessibility:[['boldOn','Drag Bold text on','before:accessibility'],['boldOff','Drag Bold text off','before:accessibility']],
      settings:[...(model.settingsReview||[]),...(model.formReview||[])].map(([id,label])=>[id,label,'before:settings-'+id]),
      admin:model.ownerReview?.map(([id,label,scene])=>[id,label,'before:'+scene]),
      listen:[['reverse','Reverse a pull'],['cancel','Cancel during a pull'],
        ['release','Release from a partial pull','kit:mini'],['expand','Tap to expand','kit:listen'],
        ['shrink','Tap to minimize','kit:mini'],['lift','Swipe up from the mini player','kit:listen'],
        ['rate','Playback speed','listenSpeed'],['rateClose','Dismiss speed','kit:listen'],
        ['tools','More actions','listenMore'],['timer','Sleep timer','listenSleep'],
        ['timerClose','Dismiss timer','kit:listen']],
      listenXray:[['scope','Scope menu','before:listenXray'],['book','Book so far','kit:xray'],
        ['person','Mara','before:person'],['back','Return to X-Ray','kit:xray'],
        ['dismiss','Return to player','kit:listen'],['tools','Player controls','before:listenMore'],
        ['return','Reopen X-Ray','kit:xray'],['scopeOpen','Touch replay · show scope','before:listenXray'],
        ['scopeClose','Touch replay · dismiss scope','kit:xray'],['pullCancel','Keep X-Ray open','kit:xray'],
        ['pullClose','Pull back to player','kit:listen']],
      profile:[['shortcuts','Quick settings','kit:settings'],['return','Back to Account'],
        ['settings','Open Settings','before:settings'],['reading','Reading preferences','before:readingPrefs'],
        ['speed','Reading speeds','before:readingPrefs'],['speedBack','Keep your speed','before:readingPrefs'],
        ['back','Return to Settings','before:settings'],['access','Accessibility','before:accessibility'],
        ['textSize','Text size choices','before:accessibility'],['sizeBack','Keep your text size','before:accessibility'],
        ['accessBack','Return to Settings','before:settings'],['personal','Personalize','before:settings'],
        ['personalBack','Return to Settings','before:settings'],
        ['close','Close Settings','kit:home'],['reopen','Return to Account'],
        ['unfold','Touch replay · account'],['openQuick','Touch replay · shortcuts','kit:settings'],
        ['closeQuick','Touch replay · return'],['dismiss','Touch replay · close','kit:home'],
        ['swipeCancel','Release a short swipe','kit:settings'],['swipeBack','Swipe back to Account'],
        ['edgeCancel','Release a short edge swipe','before:readingPrefs'],['edgeBack','Back to Settings','before:settings'],
        ['pullCancel','Keep Settings open','before:settings'],['pullClose','Pull down to dismiss','kit:home']],
      ask:[['books','Choose a book','picker'],['prompt','Stage a recap'],['models','Review models','models'],
        ['resume','Resume the draft'],['history','Open chat history','chats'],['return','Dismiss history'],
        ['unfold','Touch replay · open books','picker'],['dismiss','Touch replay · close books']],
      note:[['practice','Practice'],['reveal','Reveal answer'],['again','Try again'],['note','Return to note'],
          ['source','Read passage','reader'],['back','Resume the note'],['filter','Follow a tag'],
          ['clear','Clear the filter'],['reopen','Reopen the note']],
      notes:[['tools','Notebook tools','noteTools'],['select','Select notes'],['mark','Choose a note'],
          ['stop','Finish selecting'],['highlights','Review highlights','highlights'],['return','Back to notes'],
          ['search','Search notes'],['cancel','Return to recent notes'],
          ['unfold','Touch replay · open menu','noteTools'],['dismiss','Touch replay · close menu','noteTools']],
      display:id==='phone' && model.appearanceReview && lookup('Review','display-faces') ? model.appearanceReview : [['sepia','Sepia'],['layout','Page layout','displayLayout'],['back','Back to display'],
          ['night','Night'],['dismiss','Dismiss']],
      chapters:[['marks','Bookmarks','indexMarks'],['list','Chapters'],['dismiss','Dismiss'],['reveal','Show reading controls']]
    }[scene];
    if(sequence?.length && lookup('Review',scene+'-'+sequence[0][0]) && sameBuild(scene+'-'+sequence[0][0])){
      const page=lookup('Review',scene);
      if(page)frames.push([page,title]);
      for(const [step,label,guideKey] of sequence){
        const name=scene+'-'+step;
        const still=lookup('Review',name);
        if(!still || !sameBuild(name))continue;
        const example=guideKey && bundle?.guides?.[source+'-'+guideKey];
        let pair=example?[example[0],example[1]+' · interaction reference']:null;
        if(scene==='ask' && !pair){
          const priorDraft=lookup('Before',name);
          pair=priorDraft?[priorDraft,'Earlier Studio · '+label]:[null,'No direct reference for '+label];
        }
        if(['details','home','controls','search','chapterTrip','catalogueTrip'].includes(scene) && !pair && guideKey && !guideKey.includes(':'))pair=[null,'No direct reference for '+label];
        if(guideKey?.includes(':')){
          const [group,requested]=guideKey.split(':');
          const kit=group==='kit';
          const state=kit?pairing.kitFrame(requested,id):requested;
          const sameStep=!kit && lookup('Before',name);
          const file=sameStep || lookup(kit?'Kit':'Before',state);
          const description=kit?'Kit · '+(pairing.names[state]||state):
            sameStep?'Earlier Studio · '+label:'Earlier Studio · '+(model.scenes[state]?.[1]||label)+' · no kit frame';
          pair=file?[file,description]:[null,'No reference for '+state];
        }
        for(let i=0;i<4;i++){
          const src=lookup('Review',name+'-frame'+i);
          const stamp=bundle?.times?.[id+'-'+name]?.[i];
          const phase=stamp?.virtualMs!=null ? stamp.virtualMs+' ms on test clock'
            : stamp?.elapsedMs!=null ? stamp.elapsedMs+' ms after input' : 'Sample '+(i+1);
          const earlier=['settings','ask','selection'].includes(scene) && lookup('Before',name+'-frame'+i);
          const playerAction=scene==='listen'?step:scene==='chapterTrip'?{dock:'shrink',reopen:'expand'}[step]:null;
          const pose=playerAction && pairing.playerStep(playerAction,i);
          const guide=pose && lookup('Kit',pose);
          const match=guide?[guide,'Kit guide · '+pairing.names[pose]+' · independent timing']:pair;
          if(src)frames.push([src,label+' · '+phase,earlier?[earlier,'Earlier Studio · independent timing']:match]);
        }
        frames.push([still,label,pair]);
      }
    }
    for(let i=0;i<4;i++){
      const src=lookup('Review',scene+'-frame'+i);
      const stamp=bundle?.times?.[key]?.[i];
      const ms=stamp?.elapsedMs;
      const phase=opening?pairing.playerStep('expand',i):pairing.phase(flow,index,i);
      const photo=phase&&lookup('Kit',phase);
      const label=stamp?.virtualMs!=null ? stamp.virtualMs+' ms on test clock'
        : ms===undefined?'Sample '+(i+1):ms+' ms after input';
      if(src)frames.push([src,label,
        photo?[photo,'Kit guide · '+pairing.names[phase]+' · independent timing']:null]);
    }
    if(sliding){
      const poses={Rest:'At rest',Hold:'Hold Home',Across:'Cross to Library',Library:'Library',
        Ask:'Ask',Notebook:'Notebook',Search:'Search',Reverse:'Reverse',Home:'Return to Home',Restored:'Release or cancel'};
      for(const [pose,label] of Object.entries(poses)){
        const name=scene+'-frame'+pose;
        const sample=lookup('Review',name);
        if(!sample||!sameBuild(name))continue;
        const apple=bundle?.guides?.['iPhone-tabs'+pose];
        const earlier=lookup('Before',name);
        const pair=apple?[apple[0],apple[1]+' · same gesture position']:
          earlier?[earlier,'Earlier Studio · '+label]:[null,'No reference for '+label];
        frames.push([sample,label,pair]);
      }
    }
    if(!sliding||!frames.length)frames.push([lookup('Review',scene),guarded?'Restricted path':title]);
    time.max=frames.length-1;
    time.value=time.max;
    time.hidden=$('play').hidden=frames.length<2;
    const ready=frames.at(-1)[0];
    $('status').textContent=!ready?'Capture unavailable · '+key:guarded?'Check that no private editor or administration is visible.':
      sliding?'Compare the moving edge of the selection. The references have independent timing.':
      opening?'Tap samples use elapsed time. The kit has its own timing.':
      id==='phone' && /^expand(25|50|75)$/.test(scene)?'Lift measures finger travel. Choose Tap to expand to compare timed frames.':
      frames.length>1?'Sampled frames only. Replay speed is illustrative.':
      exact?'Check layout, type and control placement.':
      adapted?'Compare the interaction and hierarchy. This guide has no matching kit frame.':'No equivalent in the original kit. Review the adaptation.'
    paint();
    history.replaceState(null,'','#'+new URLSearchParams({display:id,scene}));
  }
  function change(delta) {
    item.selectedIndex=(item.selectedIndex+delta+records.length)%records.length;
    refresh();
  }
  function reset(){
    stop();
    for(const url of urls)URL.revokeObjectURL(url);
    urls.length=0;images={};$('files').value='';$('clear').hidden=true;
    for(const id of ['original','current'])show(id,null);
    compare.hidden=time.hidden=$('play').hidden=true;
    $('status').textContent='Select the local review directory containing Kit, Review and optionally Before.';
  }
  $('choose').onclick=()=>$('files').click();
  $('clear').onclick=reset;
  $('files').onchange=()=>{
    const files=[...$('files').files];
    reset();
    for(const file of files) {
      if(file.type!=='image/png'||file.size>12*1024*1024)continue;
      const path=file.webkitRelativePath.split('/').slice(-2).join('/');
      if(!/^(Kit|Review|Before)\/[a-zA-Z0-9-]+\.png$/.test(path))continue;
      const url=URL.createObjectURL(file);
      images[path]=url;urls.push(url);
    }
    $('build').textContent=urls.length+' local images';
    $('clear').hidden=false;
    refresh();
  };
  $('prev').onclick=()=>change(-1);
  $('next').onclick=()=>change(1);
  item.onchange=refresh;
  compare.onchange=()=>{stop();paint();};
  device.onchange=()=>{options(item.value);refresh();};
  time.oninput=()=>{stop();paint();};
  $('play').onclick=()=>{
    if(timer){stop();return;}
    time.value=0;paint();$('play').textContent='Pause';
    timer=setInterval(()=>{
      time.stepUp();paint();
      if(time.value===time.max)stop();
    },480);
  };
  document.addEventListener('keydown',e=>{
    if(['SELECT','INPUT'].includes(e.target.tagName)||e.metaKey||e.ctrlKey||e.altKey)return;
    if(e.key==='ArrowLeft'||e.key==='ArrowRight'){e.preventDefault();change(e.key==='ArrowLeft'?-1:1);}
  });
  const q=new URLSearchParams(location.hash.slice(1));
  if(Object.hasOwn(model.displays,q.get('display')))device.value=q.get('display');
  options(q.get('scene'));
  if(bundle){
    $('choose').hidden=true;
    $('build').textContent=bundle.build;
    refresh();
  }
})();
