// The fixtures exercise the proposed glasses interface without a gateway or microphone.
import {STYLED_WPM_LIMIT} from '../../src/word-image'
import {matchSpokenBooks,type ShelfItem} from '../../src/shelf'
import widgetExample from '../../public/widget/fixture.json'
import coastCover from './quiet-coast.png?url'

export const books = {
  coast: {title:'The Quiet Coast', author:'Robin Foster', chapter:'The Harbour', cover:coastCover, genre:'Fiction'},
  alice: {title:'Alice’s Adventures in Wonderland', author:'Lewis Carroll', chapter:'A Mad Tea-Party', cover:'data:image/png;base64,' + widgetExample.response.cover, genre:'Fiction'},
  atlas: {title:'An Atlas of Tides', author:'Morgan Hale', chapter:'The Crossing', cover:'', genre:'Travel'},
}
export type BookId = keyof typeof books
const catalog:ShelfItem[]=Object.entries(books).map(([id,b])=>({entry:{id,title:b.title,author:b.author,genres:[b.genre],cover:Boolean(b.cover)}}))
export function findBooks(query:string):BookId[]{
  const matches=matchSpokenBooks(catalog,query)
  const genres=catalog.filter(item=>item.entry.genres?.some(genre=>genre.toLowerCase()===query.trim().toLowerCase()))
  return [...new Set([...matches,...genres].map(item=>item.entry.id as BookId))]
}
export const words = 'Seven boats crossed at dusk. The keeper lit the lamp and waited for each one to return.'.split(' ')
export const aliceWords = 'There was a table set out under a tree in front of the house.'.split(' ')
export type Reader = {book:BookId; index:number; wpm:number; size:number; chapter:string; difficulty:string; model:string; note:string; synced:boolean; cached:Set<BookId>; spoken:string; jeff:boolean; endStop:boolean; quizIndex:number; noteBook:BookId; noteChapter:string; noteQuote:string; originalNote:string; agentReply:string; pendingChapter?:number; notePage:number; receivedKiB:number}
export const initial = ():Reader => ({book:'coast',index:1,wpm:350,size:56,chapter:'The Harbour',difficulty:'Standard',model:'Server default',note:'Waiting feels like a kind of care.',synced:true,cached:new Set(['coast','alice']),spoken:'Fiction',jeff:false,endStop:true,quizIndex:0,noteBook:'coast',noteChapter:'The Harbour',noteQuote:'Seven boats crossed at dusk.',originalNote:'Waiting feels like a kind of care.',agentReply:'',notePage:0,receivedKiB:0})
export type Option = {label:string; to?:string; apply?:(r:Reader)=>void}
export type View = {
  kind?:'reader'|'playing'|'passage'|'edition'|'transfer'|'setting'|'widget'|'menu'
  scope?:string; title?:string; body?:string; source?:string; foot?:string; options?:Option[]; selection?:number; word?:string
  size?:number; jacket?:string; recent?:string; progress?:number; phase?:string; detail?:string; compact?:boolean; agent?:string; sourceWord?:number; meter?:string; bookMeter?:string
}
export type Scene = {id:string; family:string; label:string; before:number[]; view:(r:Reader)=>View; seed?:(r:Reader)=>void}
export const scenes:Scene[]=[]
const add=(family:string,id:string,label:string,before:number[],view:Scene['view'],seed?:Scene['seed'])=>scenes.push({id,family,label,before,view,seed})
const opt=(label:string,to:string,apply?:Option['apply']):Option=>({label,to,apply})
const back=opt('Return to reading','reader'), library=opt('Browse library','library')
const chooseBook=(id:BookId):Option=>opt(books[id].title,'edition',r=>{r.book=id;r.chapter=books[id].chapter})
const setBook=(id:BookId)=>(r:Reader)=>{r.book=id;r.chapter=books[id].chapter}
const text=(scope:string,title:string,body:string,options:Option[]=[],foot=''):View=>({scope,title,body,options,foot})
const list=(scope:string,title:string,options:Option[],selection=0):View=>({scope,title,options,selection})
const atlasWords='The ebb revealed a narrow path across the sand. The cartographer marked it before the water returned.'.split(' ')
export const tokens=(r:Reader)=>r.book==='alice'?aliceWords:r.book==='atlas'?atlasWords:words
export const readingData={
  coast:{chapterWords:2180,bookWords:21800,chapterStart:1832,excerptStart:778,question:'Why did he wait?',right:'To see every boat return',wrong:'To watch the tide turn',quote:'The keeper lit the lamp and waited for each one to return.'},
  alice:{chapterWords:2610,bookWords:26738,chapterStart:13880,excerptStart:1101,question:'Where was the table?',right:'Under a tree',wrong:'Inside the house',quote:'There was a table set out under a tree in front of the house.'},
  atlas:{chapterWords:1210,bookWords:13104,chapterStart:2000,excerptStart:300,question:'What revealed the path?',right:'The ebb',wrong:'A lantern',quote:'The ebb revealed a narrow path across the sand.'},
}
function meter(done:number,total:number,wpm:number){
  const mins=(total-done)/wpm
  return Math.min(100,Math.round(100*done/total))+'%  ·  '+(mins<1?'<1':Math.ceil(mins))+' min'
}
const token=(r:Reader)=>tokens(r)[r.index%tokens(r).length]
const current=(r:Reader)=>books[r.book]
export const chapterNames=(id:BookId)=>({
  coast:['The Harbour','The Crossing','Return to Shore'],atlas:['The Crossing','Spring Tides','Soundings'],
  alice:['Down the Rabbit-Hole','The Pool of Tears','A Caucus-Race and a Long Tale','The Rabbit Sends in a Little Bill','Advice from a Caterpillar','Pig and Pepper','A Mad Tea-Party'],
}[id])
const chapterChoices=(r:Reader)=>chapterNames(r.book).map(ch=>opt(ch,'reader',state=>{state.chapter=ch;state.index=0}))
const read=(r:Reader,playing=false):View=>{
  const size=r.wpm>STYLED_WPM_LIMIT?undefined:r.size
  if(playing)return {kind:'playing',word:token(r),size}
  const metrics=readingData[r.book], offset=metrics.excerptStart+r.index
  return {
  kind:'reader',scope:current(r).title,title:r.chapter,word:token(r),size,
  meter:'Chapter '+meter(offset,metrics.chapterWords,r.wpm),bookMeter:'Book '+meter(metrics.chapterStart+offset,metrics.bookWords,r.wpm),agent:r.jeff?'Jeff · Listening':'',foot:r.wpm+' WPM',
  }
}
const R='Reader',L='Library',S='Search & opening',N='Notebook',Q='Chapters & quizzes',J='Assistant',W='Dashboard',H='Resume & recovery'
add(R,'reader','Paused reader',[2,26],r=>read(r))
add(R,'play','Styled playback',[7,73],r=>read(r,true))
add(R,'fast-play','Firmware playback',[55],r=>read(r,true),r=>{r.wpm=505})
add(R,'play-listening','Playback with an active assistant',[],r=>read(r,true),r=>{r.jeff=true})
add(R,'passage','Browse words',[3],r=>({kind:'passage',scope:r.chapter,title:'Read in context',body:tokens(r).join(' '),sourceWord:r.index%tokens(r).length,foot:'Scroll by word   ·   Tap to read here'}))
add(R,'contents','Contents',[4],r=>list(current(r).title,'Contents',chapterChoices(r)))
add(R,'speed','Speed adjustment',[5],r=>({kind:'setting',scope:'Reading settings',title:'Reading speed',word:r.wpm+' WPM',detail:r.wpm>400?'Fast mode · built-in font':'Styled words up to 400 WPM',foot:'Scroll to adjust   ·   Tap to finish'}))
add(R,'threshold','Entering fast mode',[54],r=>({kind:'setting',scope:'Reading settings',title:'Reading speed',word:r.wpm+' WPM',detail:r.wpm>400?'Fast mode · built-in font':'Styled words up to 400 WPM',foot:'Scroll to adjust   ·   Tap to finish'}),r=>{r.wpm=410})
add(R,'size','Live text size',[6,72],r=>({kind:'setting',scope:'Reading settings',title:'Text size',word:'harbour',size:r.size,detail:r.size+' px   ·   Styled mode',foot:'Scroll to resize   ·   Tap to finish'}))
add(R,'define','Word meaning',[],r=>text(r.chapter,'harbour','A sheltered place where boats can stay.',[opt('Return to word','passage')]))
add(L,'library','Library',[8,19],()=>list('Library','Your shelves',[opt('Continue reading','recent'),opt('Browse books','browse'),opt('Downloads','downloads')]))
add(L,'library-focus','Library selection',[9],()=>list('Library','Your shelves',[opt('Continue reading','recent'),opt('Browse books','browse'),opt('Downloads','downloads')],1))
add(L,'browse','Browse by',[],()=>list('Library','Browse books',[opt('By title','titles'),opt('By author','authors'),opt('By genre','genres'),opt('Voice search','listen')]))
add(L,'titles','Title index',[13],()=>list('Library / Browse','By title',[opt('A','letter-a'),opt('T','letter-t')]))
add(L,'letter-a','Titles under A',[14],()=>list('Titles / A','Two editions',[chooseBook('alice'),chooseBook('atlas')]))
add(L,'letter-t','Titles under T',[],()=>list('Titles / T','One edition',[chooseBook('coast')]))
add(L,'authors','Author index',[10,12],()=>list('Library / Browse','By author',[opt('Lewis Carroll','lewis'),opt('Morgan Hale','morgan'),opt('Robin Foster','robin')]))
for(const [id,author,b] of [['lewis','Lewis Carroll','alice'],['morgan','Morgan Hale','atlas'],['robin','Robin Foster','coast']] as const)
 add(L,id,'Books by '+author,id==='morgan'?[11]:[],()=>list('Library / Authors',author,[chooseBook(b)]))
add(L,'genres','Genre index',[15],()=>list('Library / Browse','By genre',[opt('Fiction','fiction'),opt('Travel','travel')]))
add(L,'fiction','Fiction shelf',[16],()=>list('Library / Genres','Fiction',[chooseBook('alice'),chooseBook('coast')]))
add(L,'travel','Travel shelf',[],()=>list('Library / Genres','Travel',[chooseBook('atlas')]))
add(L,'recent','Continue reading',[17],r=>list('Library','Recently read',[opt(current(r).title,'reader'),...(['coast','alice','atlas'] as BookId[]).filter(b=>b!==r.book).slice(0,1).map(chooseBook)]))
add(L,'downloads','Downloaded shelf',[18],r=>list('Library / On iPhone','Downloads',Array.from(r.cached,chooseBook)))
add(L,'cached','Offline catalog',[64],r=>list('Library / Offline','Available here',Array.from(r.cached,chooseBook)))
add(L,'no-downloads','Empty downloads',[68],()=>text('Library / On iPhone','No downloads yet','Open a library book while connected to keep a copy here.',[library]))
add(L,'no-history','Empty history',[69],()=>text('Library','Your first book','Choose a book to start your reading history.',[library]))
add(L,'edition','Book and edition',[],r=>({kind:'edition',scope:'Library / Book',title:current(r).title,jacket:current(r).cover,body:current(r).author,detail:r.chapter,phase:r.cached.has(r.book)?'Saved on iPhone':'Available to download',options:[opt(r.cached.has(r.book)?'Continue reading':'Download and open',r.cached.has(r.book)?'reader':'check')]}))
add(L,'edition-alice','A different edition’s jacket',[],r=>scenes.find(s=>s.id==='edition')!.view(r),setBook('alice'))
add(L,'edition-missing','Edition without artwork',[],r=>scenes.find(s=>s.id==='edition')!.view(r),setBook('atlas'))
add(S,'listen','Listening for a title',[20],()=>text('Library / Search','Listening','Say a title, series or author.',[opt('Finish search','searching')]))
add(S,'searching','Searching the shelf',[23],r=>text('Library / Search','Searching',r.spoken,[opt('Cancel','browse')]))
add(S,'matches','Search results',[22],r=>list('Library / Search',r.pendingChapter?'Which book for chapter '+r.pendingChapter+'?':'Choose a book',findBooks(r.spoken).map(chooseBook)))
add(S,'no-results','No matches',[21],r=>text('Library / Search','No matches','Heard “'+r.spoken+'”.',[opt('Try again','listen'),opt('Browse downloads','downloads')]),r=>{r.spoken='Quiet Ghost'})
add(S,'search-error','Voice search failure',[24],()=>text('Library / Search','Mic unavailable','Use R1 to browse or try speaking again.',[opt('Try again','listen'),library]))
const stages:[string,string,number[],string,number?][]=[
 ['check','Checking offline copy',[27],'Looking on iPhone'],['request','Requesting book',[28],'Contacting library'],
 ['transfer','Downloading',[47],'256 of 305 KiB',83],['received','Bytes received',[29],'305 of 305 KiB',100],
 ['prepare','Preparing chapters',[30],'Indexing the contents'],['save','Saving offline copy',[31],'Keeping it on iPhone'],['opening','Opening reader',[32],'Restoring position']]
for(const [id,label,ids,detail,progress] of stages)
 add(S,id,label,ids,r=>({kind:'transfer',scope:'Opening / '+r.chapter,title:current(r).title,jacket:current(r).cover,phase:label,detail:id==='transfer'?r.receivedKiB+' of 305 KiB':detail,progress:id==='transfer'?Math.floor(100*r.receivedKiB/305):progress,foot:'Tap to cancel'}),id==='transfer'?r=>{r.receivedKiB=256}:undefined)
add(S,'interrupted','Interrupted transfer',[25],r=>({kind:'edition',scope:'Opening / '+r.chapter,title:current(r).title,jacket:current(r).cover,body:'Connection lost',detail:'Your place is saved.',options:[opt('Retry','request'),back]}))
add(N,'mic','Opening microphone',[57],r=>text(r.chapter,'Opening microphone','Your note will stay attached to this passage.',[opt('Cancel','reader')]))
add(N,'record','Dictate a note',[51],r=>text(r.chapter,'Recording note','“'+tokens(r).slice(0,5).join(' ')+'”',[opt('Finish recording','local')],'Saved at this passage'))
add(N,'handsfree','Hands-free note',[85],r=>text(r.chapter,'Recording note','“'+tokens(r).slice(0,5).join(' ')+'”',[opt('Finish recording','local')],'Pause speaking to finish'))
add(N,'local','Note saved offline',[52],()=>text('Notebook / On iPhone','Note saved','Your recording will sync when the gateway is reachable.',[back,opt('View notebook','notes')]))
add(N,'no-audio','Empty recording',[53],()=>text('Notebook','No audio received','Your reading position is saved.',[opt('Record again','mic'),back]))
add(N,'no-notes','Empty notebook',[34],()=>text('Notebook','Your first thought','Dictate a thought and keep the passage beside it.',[opt('Dictate note','mic'),back]))
add(N,'book-notes-empty','Empty book notebook',[87],r=>text(current(r).title,'No notes in this book','Capture a thought here or open your other notes.',[opt('Dictate here','mic'),opt('All notes','notes')]))
add(N,'notes','Notebook index',[35],()=>list('Notebook / All books','Your notes',[opt('Waiting as care','note'),opt('The keeper and light','note-light')]))
add(N,'note','Vault note',[36],r=>text('Notebook / '+r.noteChapter,r.originalNote==='Waiting feels like a kind of care.'?'Waiting as care':'Passage note',r.note,[opt('Open passage','note-source'),opt('Talk it through','note-review'),opt('Original dictation','original-note'),opt('Read full note','full-note',s=>{s.notePage=0})],r.synced?'Updated in Obsidian':'Saved on iPhone'))
add(N,'note-light','Second notebook entry',[],r=>text('Notebook / '+r.chapter,'The keeper and light','The light is how the keeper counts the returning boats.',[opt('Open passage','note-source')]))
add(N,'note-source','Note source',[],r=>text(r.noteChapter,'Attached passage','“'+r.noteQuote+'”',[opt('Back to note','note')]))
add(N,'note-review','Review a factual correction',[],r=>{
  if(!/\bsix\b/i.test(r.originalNote)||!/\bseven\b/i.test(r.noteQuote))
    return text('Notebook / '+r.noteChapter,'Review your note',r.note,[opt('Keep my wording','note'),opt('Read source','note-source')])
  return text('Notebook / Check a detail','Six or seven?','You said six. The passage says “'+r.noteQuote+'”',[
    opt('Use seven','note',s=>{s.note=s.originalNote.replace(/\bsix\b/ig,'seven');s.synced=false}),opt('Keep my words','note')])
},r=>{r.note=r.originalNote='I counted six boats. Waiting feels like a kind of care.'})
add(N,'original-note','Original dictation',[],r=>text('Notebook / '+r.noteChapter,'Your original words',r.originalNote,[opt('Return to note','note')]))
add(N,'full-note','Read a complete long note',[],r=>{
  // Short pages leave room for the selection and a clear return path.
  const pages:string[]=[]
  let line=''
  for(const word of r.note.split(/\s+/u)){
    if(line && (line+' '+word).length>34){pages.push(line);line=word}
    else line=line?line+' '+word:word
  }
  if(line)pages.push(line)
  const n=Math.max(1,pages.length),i=Math.min(r.notePage,n-1)
  return text('Notebook / '+r.noteChapter,'Passage note',pages[i]||'',[
    ...(i<n-1?[opt('Next part','full-note',s=>{s.notePage++})]:[]),
    ...(i>0?[opt('Previous part','full-note',s=>{s.notePage--})]:[]),opt('Back to note','note')],(i+1)+' of '+n)
},r=>{r.note='Waiting feels like a kind of care. I want to remember how the keeper watches the last boat into the harbour.'})
add(N,'versions','Concurrent note edit',[],()=>text('Notebook / Obsidian','Two revisions','Your draft and the vault changed independently.',[opt('Read vault version','note'),opt('Review my draft','note-review')]))
add(Q,'boundary','Chapter complete',[37],r=>text('Chapter complete',r.chapter,'',[opt('Start next chapter','reader',s=>{s.chapter='The Crossing';s.index=0}),opt('Review chapter','review'),opt('Quiz me','quiz')]))
add(Q,'finish','Final chapter',[38],r=>text('Book complete',current(r).title,'',[opt('Return to library','library'),opt('Review chapter','review'),opt('Quiz me','quiz')]))
add(Q,'quiz','Quiz setup',[39],r=>list(r.chapter,'Chapter quiz',[opt('Start question','quiz-wait'),opt('Difficulty · '+r.difficulty,'difficulty'),opt('Model · '+r.model,'models')]))
add(Q,'difficulty','Quiz difficulty',[40],r=>list('Quiz / Settings','Difficulty',['Easy','Standard','Hard'].map(v=>opt(v,'quiz',s=>{s.difficulty=v})),['Easy','Standard','Hard'].indexOf(r.difficulty)))
const models=['Server default','Codex · reader','Claude · reader','Copilot · reader','Antigravity · reader']
for(const id of ['models','more-models'])add(Q,id,id==='models'?'Model selection':'Last configured model',id==='models'?[41]:[83],r=>list('Quiz / Settings','AI model',models.map(v=>opt(v,'quiz',s=>{s.model=v})),id==='more-models'?4:Math.max(0,models.indexOf(r.model))))
add(Q,'quiz-wait','Preparing a question',[42],r=>text(r.chapter,'Preparing question',r.difficulty+' difficulty  ·  '+r.model,[opt('Cancel','quiz')]))
add(Q,'question','Quiz question',[43],r=>text('Chapter quiz / '+r.difficulty,r.quizIndex?'Which detail is in the passage?':readingData[r.book].question,'',[opt(r.quizIndex?({coast:'A lamp',alice:'A table',atlas:'A narrow path'}[r.book]):readingData[r.book].right,'correct'),opt(r.quizIndex?'A painted door':readingData[r.book].wrong,'incorrect')]))
for(const [id,title,n] of [['correct','Correct',84],['incorrect','Check the passage',44],['next-action','Check the passage',45]] as const)
 add(Q,id,title,[n],r=>({...text('Chapter quiz / Answer',title,'“'+readingData[r.book].quote+'”',[opt('Open passage','quiz-source'),opt('Next question','question',s=>{s.quizIndex++}),back]),selection:id==='next-action'?1:0}))
add(Q,'quiz-source','Evidence and return',[],r=>text(r.chapter,'Supporting passage',readingData[r.book].quote,[opt('Back to answer','@back')]))
add(Q,'quiz-error','Provider failure',[46],()=>text('Chapter quiz','Question unavailable','The provider could not ground an answer in this passage.',[opt('Retry','quiz-wait'),opt('Quiz settings','quiz')]))
add(Q,'needs-book','Quiz needs a book',[70],()=>text('Chapter quiz','Choose a book','Open a passage to start a chapter quiz.',[library]))
add(Q,'chapter-stop','Chapter stop preference',[],r=>list('Reading settings','At chapter end',[opt('Pause for review','reader',s=>{s.endStop=true}),opt('Keep reading','reader',s=>{s.endStop=false})],r.endStop?0:1))
add(J,'inline','Listening while paused',[61],r=>({...read(r),agent:'Jeff · Listening'}))
add(J,'ack','Speed confirmation',[56],r=>({...read(r),agent:'Jeff · Speed set'}))
add(J,'mic-error','Microphone unavailable',[48],r=>({...read(r),agent:'Mic unavailable'}))
add(J,'talk','Dedicated conversation',[89],()=>text('Jeff / Conversation','Listening','Ask about your reading or choose an action.',[opt('Review this chapter','working'),opt('Find a book','listen'),opt('History','history')]))
add(J,'working','Chapter review in progress',[88],r=>text('Jeff / '+r.chapter,'Reviewing chapter','Looking at the passage you have read.',[opt('Cancel','reader')]))
add(J,'review','Dedicated chapter review',[50],r=>text('Jeff / '+r.chapter,'Chapter review',({coast:'The keeper waits until every boat is safely back.',alice:'Alice finds a table laid outdoors, under a tree.',atlas:'The ebb briefly exposes a path for the cartographer.'})[r.book],[opt('Ask a follow-up','talk'),opt('Open passage','review-source')]))
add(J,'review-source','Review source',[],r=>text(r.chapter,'Supporting passage','“'+readingData[r.book].quote+'”',[opt('Back to review','review')]))
add(J,'too-early','Insufficient passage',[86],()=>text('Jeff / Review','Read a little further','There is too little text at this position for a grounded review.',[back,opt('Find a note','notes')]))
add(J,'history','Conversation history',[62],()=>list('Jeff / History','Conversations',[opt('Why light the lamp?','exchange'),opt('Waiting at the harbour','compare')]))
add(J,'history-mic','History with mic unavailable',[49],()=>({...list('Jeff / History','Conversations',[opt('Why light the lamp?','exchange'),opt('Waiting at the harbour','compare')]),foot:'Mic unavailable · R1 still works'}))
add(J,'exchange','Saved conversation',[],()=>text('Jeff / History','Why light the lamp?','It guides the boats back to the harbour.',[opt('Open source','review-source'),opt('Return to history','history')]))
add(J,'compare','Agent-composed comparison',[],r=>text('Jeff / '+r.noteChapter,'Passage and note','“'+r.noteQuote+'”',[opt('My note · '+r.note,'note'),opt('Read source','note-source')]))
add(J,'clarify','Clarify a book and keep the destination',[],r=>lookup.get('matches')!.view(r),r=>{r.spoken='Fiction';r.pendingChapter=2})
add(J,'agent-result','Agent result or clarification',[],r=>text('Jeff', 'Reading request',r.agentReply,[opt('Back','@back')]),r=>{r.agentReply='Which chapter? This edition ends at chapter three.'})
for(const id of ['widget-card','widget-expanded','widget-other','widget-empty'])add(W,id,{'widget-card':'Compact widget','widget-expanded':'Expanded widget','widget-other':'Different current book','widget-empty':'Book without a cover'}[id]!,id==='widget-card'?[65]:id==='widget-expanded'?[66]:[],r=>({kind:'widget',compact:id!=='widget-expanded',title:current(r).title,scope:r.chapter,jacket:current(r).cover,recent:r.book==='alice'?'Recently read\nThe Quiet Coast\nAn Atlas of Tides':'Recently read\nAlice’s Adventures in Wonderland',detail:'56% read'}),setBook(id==='widget-other'?'coast':id==='widget-empty'?'atlas':'alice'))
add(H,'resuming','Restoring the last book',[0],r=>text('Continue reading',current(r).title,'Finding the saved word in '+r.chapter+'.',[opt('Open library','library')]))
add(H,'first-use','First use',[1],()=>text('Wordperch','Your first book','Browse your library or find a title by voice.',[library,opt('Search by voice','listen')]))
add(H,'unavailable','Gateway unavailable',[67],()=>text('Continue reading','Library unavailable','Your downloaded books are ready on iPhone.',[opt('Open downloads','downloads'),opt('Retry','resuming')]))
add(H,'contents-empty','Contents without a book',[71],()=>text('Contents','Choose a book','Open a book to see its chapter list.',[library]))
add(H,'retry-word','Display interrupted',[63],r=>text('Reader / Display paused','Retry this word','Reading stopped at “'+token(r)+'”.',[opt('Retry word','reader'),opt('Open library','library')]))
export const shortcuts=[opt('Reading controls','read-menu'),opt('Book and chapters','book-menu'),opt('Notebook','notes'),opt('Talk to Jeff','talk'),opt('Library','library')]
for(const id of ['menu','menu-more','browse-menu','transfer-menu'])
 add(H,id,id==='menu'?'Reader shortcuts':id==='menu-more'?'More shortcuts':id==='browse-menu'?'Library shortcuts':'Transfer shortcuts',id==='menu'?[58]:id==='menu-more'?[59]:id==='browse-menu'?[60]:[33],r=>list(current(r).title,'Quick actions',id==='transfer-menu'?[opt('Return to transfer','@back'),opt('Cancel transfer','reader')]:id==='browse-menu'?[back,opt('Voice search','listen'),opt('Notebook','notes')]:shortcuts,id==='menu-more'?3:0))
add(H,'read-menu','Reading controls',[],()=>list('Quick actions','Reading controls',[opt('Reading speed','speed'),opt('Text size','size'),opt('Browse words','passage'),opt('Chapter stop','chapter-stop')]))
add(H,'book-menu','Book and chapters',[],()=>list('Quick actions','Book and chapters',[opt('Contents','contents'),opt('Dictate note','mic'),opt('Chapter quiz','quiz'),opt('Define word','define')]))
export const lookup=new Map(scenes.map(s=>[s.id,s]))
