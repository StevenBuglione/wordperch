import {choiceIndex} from '../../src/headset-selection'
import {directReaderCommands} from '../../src/reader-voice-controls'
import {books,chapterNames,findBooks,initial, lookup, tokens, type BookId, type View} from './scenes'

type Anchor={book:BookId;chapter:string;index:number}
type Location={id:string;focus:number;anchor:Anchor}
const transfers=['check','request','transfer','received','prepare','save','opening']
const sequence:Record<string,[string,number]>={resuming:['reader',800],searching:['matches',900],mic:['record',650],working:['review',900],'quiz-wait':['question',850]}
for(const [i,id] of transfers.entries())sequence[id]=[transfers[i+1]||'reader',i===2?200:550]

export class Walkthrough {
  reader=initial()
  id='reader'
  focus=0
  frozen=false
  private trail:Location[]=[]
  private requestedSpeed?:number
  feedback=''
  private selectEdition(book:BookId){
    const r=this.reader
    const chapter=r.pendingChapter, speed=this.requestedSpeed
    const chapters=chapterNames(book)
    if(chapter && !chapters[chapter-1]){
      this.feedback='This edition has '+chapters.length+' chapters. Which chapter would you like?'
      r.agentReply=this.feedback;this.go('agent-result');return
    }
    r.book=book;r.chapter=chapter?chapters[chapter-1]:books[book].chapter;r.index=0
    if(speed)r.wpm=speed
    this.requestedSpeed=undefined;r.pendingChapter=undefined
    if(r.cached.has(book)){this.commit();this.go('reader')}else this.go('check')
    this.feedback='Opening '+books[book].title+' · '+r.chapter
  }
  say(input:string){
    const r=this.reader, v=this.view(), line=input.trim().replace(/^hey[, ]+jeff[, ]*/i,'')
    if(!line)return
    this.feedback=''
    if(/^(never mind|cancel)$/i.test(line)){
      this.requestedSpeed=undefined;r.pendingChapter=undefined;this.go('reader');return
    }
    if(this.id==='clarify'||(this.id==='matches' && r.pendingChapter)){
      const choices=findBooks(r.spoken)
      const ix=choiceIndex(choices.map(b=>books[b].title+' by '+books[b].author),line.replace(/^(choose|select|pick) /i,''))
      if(ix!==undefined){this.selectEdition(choices[ix]);return}
    }
    if(/compare.*(note|passage)/i.test(line)){this.go('compare');return}
    if(/(show|open).*history/i.test(line)){this.go('history');return}
    if(/(review|recap|summarize).*chapter/i.test(line)){this.go('working');return}
    if(/^(quiz me|start a quiz)/i.test(line)){this.go('quiz');return}
    const note=line.match(/^(?:take (?:a )?note|note to self|write (?:a )?note)[:, ]+(.+)/i)
    if(note){
      r.note=r.originalNote=note[1].trim();r.noteBook=r.book;r.noteChapter=r.chapter
      const excerpt=tokens(r),at=r.index%excerpt.length
      let start=at,end=at
      while(start>0 && !/[.!?]$/.test(excerpt[start-1]))start--
      while(end+1<excerpt.length && !/[.!?]$/.test(excerpt[end]))end++
      r.noteQuote=excerpt.slice(start,end+1).join(' ')
      r.synced=false;this.go('note');return
    }
    const actions=directReaderCommands(line)
    const book=actions.find(a=>a.action==='open-book'||a.action==='search-books')
    if(book || this.id==='listen'){
      const query=book?.value||line
      const choices=findBooks(query);r.spoken=query
      r.pendingChapter=Number(actions.find(a=>a.action==='go-to-chapter')?.value)||undefined
      this.requestedSpeed=Number(actions.find(a=>a.action==='speed')?.value)||undefined
      if(!choices.length){this.go('no-results');return}
      if(book?.action==='open-book' && choices.length===1 && books[choices[0]].title.toLowerCase()===query.toLowerCase()){
        this.selectEdition(choices[0]);return
      }
      this.go(book?.action==='open-book'?'clarify':'matches');return
    }
    for(const action of actions){
      switch(action.action){
        case 'speed': {
          const value=Number(action.value)
          r.wpm=Math.max(100,Math.min(1200,/^[+-]/.test(action.value)?r.wpm+value:value))
          this.feedback=r.wpm+' WPM';this.display();break
        }
        case 'go-to-chapter':r.pendingChapter=Number(action.value);this.selectEdition(r.book);break
        case 'headset-scroll':this.scroll(Number(action.value));break
        case 'headset-where':this.feedback=[v.title||v.word,v.options?.[this.focus]?.label].filter(Boolean).join(' · ');this.display();break
        case 'headset-back':this.back();break
        case 'headset-select':{
          const index=choiceIndex(v.options?.map(o=>o.label)||[],action.value,this.focus)
          if(index!==undefined){this.focus=index;this.tap()}else{this.feedback='Which visible item?';this.display()}break
        }
        case 'library':this.go('library');break
        case 'library-view':this.go(({author:'authors',title:'titles',genre:'genres',downloaded:'downloads',recent:'recent'} as Record<string,string>)[action.value]||'browse');break
        case 'notebook':this.go('notes');break
        case 'write-note':this.go('mic');break
        case 'contents':this.go('contents');break
        case 'browse-words':this.go('passage');break
        case 'play':this.go('play');break
        case 'pause':this.go('reader');break
        default:this.feedback='This request needs the live gateway.';this.display()
      }
    }
    if(!actions.length){
      const index=choiceIndex(v.options?.map(o=>o.label)||[],line,this.focus)
      if(index!==undefined){this.focus=index;this.tap()}
      else{this.feedback='This request needs the live gateway.';this.display()}
    }
  }
  private timeout:ReturnType<typeof setTimeout>|undefined
  private anchor:Anchor=this.position()
  constructor(private readonly changed:()=>void){}
  position():Anchor{const {book,chapter,index}=this.reader;return {book,chapter,index}}
  view():View{return lookup.get(this.id)!.view(this.reader)}
  private display(){
    clearTimeout(this.timeout)
    this.changed()
    if(this.frozen)return
    if(this.view().kind==='playing'){
      this.timeout=setTimeout(()=>{
        this.reader.index++
        if(this.reader.index>=tokens(this.reader).length){
          this.reader.index=0
          if(this.reader.endStop){this.go('boundary');return}
          this.reader.chapter='The Crossing'
        }
        this.anchor=this.position()
        this.display()
      },60000/this.reader.wpm)
    }else if(this.id==='transfer' && this.reader.receivedKiB<305){
      this.timeout=setTimeout(()=>{
        this.reader.receivedKiB=Math.min(305,this.reader.receivedKiB+41)
        this.display()
      },140)
    }else if(sequence[this.id]){
      const [next,delay]=sequence[this.id]
      this.timeout=setTimeout(()=>{if(this.id==='opening'){this.reader.cached.add(this.reader.book);this.commit()}this.go(next,false)},delay)
    }
  }
  private commit(){this.anchor=this.position()}
  go(id:string,push=true){
    if(!lookup.has(id))throw Error('Unknown screen '+id)
    if(push)this.trail.push({id:this.id,focus:this.focus,anchor:this.position()})
    if(id==='check'||id==='request')this.reader.receivedKiB=0
    if(id==='reader')Object.assign(this.reader,this.anchor)
    this.id=id;this.focus=this.view().selection||0;this.display()
  }
  reset(id:string,frozen=false){
    clearTimeout(this.timeout)
    this.reader=initial();this.requestedSpeed=undefined;this.feedback='';this.frozen=frozen;this.trail=[]
    lookup.get(id)?.seed?.(this.reader);this.commit();this.go(id,false)
  }
  back(){
    if(transfers.includes(this.id)||this.view().kind==='playing'){this.go('reader',false);return}
    const last=this.trail.pop()
    if(last){Object.assign(this.reader,last.anchor);this.id=last.id;this.focus=last.focus;this.display()}
    else this.go('reader',false)
  }
  scroll(delta:number){
    const r=this.reader,v=this.view()
    if(this.id==='speed'||this.id==='threshold')r.wpm=Math.max(100,Math.min(1200,r.wpm-delta*10))
    else if(this.id==='size'){const sizes=[30,40,48,56];r.size=sizes[Math.max(0,Math.min(3,sizes.indexOf(r.size)-delta))]}
    else if(this.id==='passage'){r.index=Math.max(0,Math.min(tokens(r).length-1,r.index+delta))}
    else if(v.options?.length)this.focus=Math.max(0,Math.min(v.options.length-1,this.focus+delta))
    else return
    this.display()
  }
  tap(){
    const r=this.reader,v=this.view()
    if(v.kind==='playing'){this.commit();this.go('reader',false);return}
    if(v.kind==='reader'){this.commit();this.go('play');return}
    if(v.kind==='passage'){this.commit();this.go('play');return}
    if(v.kind==='setting'){this.go('reader',false);return}
    if(transfers.includes(this.id)){this.go('reader',false);return}
    if(this.id==='widget-card'){this.go('widget-expanded');return}
    if(v.kind==='widget')return
    const choice=v.options?.[this.focus]
    if(!choice?.to)return
    if(this.id==='clarify'||(this.id==='matches' && r.pendingChapter)){
      const book=findBooks(r.spoken)[this.focus]
      if(book)this.selectEdition(book)
      return
    }
    if(choice.to==='@back'){this.back();return}
    const location={id:this.id,focus:this.focus,anchor:this.position()}
    choice.apply?.(r)
    if(choice.to==='local')r.synced=false
    if(choice.to==='reader' && (v.kind==='edition'||this.id==='contents'||this.id==='boundary'||this.id==='recent'))this.commit()
    this.trail.push(location);this.go(choice.to,false)
  }
  menu(){this.go(transfers.includes(this.id)?'transfer-menu':this.id==='browse'?'browse-menu':'menu')}
}
