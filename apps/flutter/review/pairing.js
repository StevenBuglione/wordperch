'use strict';
const pairing = (() => {
  const phases = [25,50,75];
  const paths = {
    'Navigate without losing your place':['sidebar','home','sidebar','search','home','details','sidebar','details','library'],
    'Explore the account menu':['quick','profile','settings','accessibility','settings','home'],
    'Review display preferences':['accessibility','personalize','settings'],
    'Explore while listening':['guideMenu','listenXray','listenPerson','listenXray','listen','listenMore','listenXray'],
    'Explore settings':['settings','settings','settings','settings','readingPrefs','sizeChoices','readingPrefs','settings',
      'settings','settings','home','profile'],
    'Read from Home':['details','bookInformation','bookNotes','details','reader','controls','mode','listen','playing','dockedBook','mini','compactBar','playing','playing','listen','shelfReturn'],
    'Follow a connection':['person','person','person','reader'],
    'Talk about the crossing':['talk','talk','talk','talk','talk','talk','reader'],
    'Edit and revisit a note':['editor','editor','editor','note','versions','versions','versions','note','reader','note'],
    'Recap and test yourself':['recapStory','source','recapStory','quiz','quizReview'],
    'Keep a question open':['source','selection','selection','conversation','selection','reader','selection','source','passageDraft','passageDraft','selection','reader'],
    'Read with X-Ray':['pageMore','controls','xray','xray','person','xray','reader','controls','mode','focusIdle','focusIdle','focusIdle','xray','focusIdle','focus','focusIdle','mode','reader'],
    'Explore a large catalogue':['author','series','details','series','series','details','bookInformation','details','details','series','author','author'],
    'Find a book by author':['results','results','results','results','author','series','details','series','details','series','author','results','results'],
    'Explore the book':['bookInformation','author','bookInformation','series','bookInformation','bookNotes','reader','bookNotes','details','listen','dockedBook'],
    'Read and listen':['home','library','search','results','details','reader','controls','mode','listen','playing','mini','mini','compactBar','playing','playing','listen','home','results'],
    'Read a chapter':['home','details','reader','details','home'],
    'Browse the library':['home','library','details','library'],
    'Focus reading':['reader','controls','mode','focusIdle','focusIdle','focus','focusIdle'],
    'Ask about a book':['ask','chats','conversation','chats'],
    'From passage to note':['reader','selection','source','passageDraft','passageDraft','selection','reader'],
    'Revisit a note':['notes','note','library']
  };
  const names = {
    settings:'Quick settings in kit', reader:'Page in kit', mini:'Mini player',
    playing:'Playing', sidebar:'Sidebar', compactBar:'Collapsed tabs', focus:'Focus playing', expand100:'Expanded',
    ...Object.fromEntries(phases.flatMap(n=>[
      ['pull'+n,'Pull '+n+'%'],['expand'+n,'Expand '+n+'%'],['collapse'+n,'Minimize '+n+'%']
    ]))
  };
  const missing = new Set(['settings','focus','reader','xray']);
  const privateScenes = ['versions','draft','editor','talk','devices','selection','source','passageDraft'];
  function roleGuard(display,scene) {
    return display==='tv' && (scene.startsWith('admin') || privateScenes.includes(scene));
  }
  function kitFrame(key,display) {
    return key==='compactBar' && display!=='small' && display!=='phone' ? 'mini' : key;
  }
  function match(scene,display,flow,index,pull,layout) {
    if (phases.includes(Number(pull))) return 'pull'+pull;
    if(layout==='landscape' && flow==='Navigate without losing your place'){
      if(index===1)return 'sidebar';
      if(index===2)return 'home';
    }
    if(display==='phone' && flow==='Explore the book'){
      if(index===0)return null;
      if(index===1)return 'details';
      index-=2;
    }
    const step=paths[flow]?.[index];
    if(roleGuard(display,scene))return null;
    if(display==='tv' && step==='note')return null;
    if(flow==='Read and listen' && step==='mini' && index===10 && ['phone','small'].includes(display))return null;
    if(step==='focus')return 'focus';
    const key=step||scene;
    if(key==='listenXray')return 'xray';
    if(key==='quick')return 'settings';
    if(key==='controls')return 'reader';
    return missing.has(key)?null:kitFrame(key,display);
  }
  function phase(flow,index,n) {
    if(flow!=='Read and listen')return null;
    if(index===13)return playerStep('expand',n);
    if(index===10)return playerStep('shrink',n);
    return null;
  }
  function playerStep(step,index) {
    if(step==='expand'||step==='lift')return 'expand'+(index+1)*25;
    if(step==='shrink' && index<3)return 'collapse'+(index+1)*25;
    if(step==='release')return index===0?'pull25':'collapse'+index*25;
    if(step==='cancel' && index===0)return 'pull25';
    return null;
  }
  function stepTitle(display,title) {
    if(['phone','small','landscape'].includes(display)){
      if(title==='Check the original words')return 'Return to the same line';
      if(title==='Save and revisit the answer')return 'Save the note';
    }
    if(display!=='tv')return title;
    if(title==='Cancel a short pull')return 'Focus Minimize with the remote';
    if(title==='Review a saved note')return 'Open the passage from a saved note';
    return title;
  }
  return {match, kitFrame, names, roleGuard, phase, playerStep, stepTitle};
})();
