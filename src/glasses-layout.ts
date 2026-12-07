import {CreateStartUpPageContainer, RebuildPageContainer, ImageRawDataUpdate, TextContainerUpgrade, TextContainerProperty, ImageContainerProperty, type MenuContainerProperty, type EvenAppBridge} from '@evenrealities/even_hub_sdk'
import '@astryxdesign/theme-neutral/fonts.css'
import {getTextWidth,pxTruncate} from '@evenrealities/pretext'
import {centerGlassesText} from './display'
import {wordImageBounds, wordImageRenderer, type WordSize} from './word-image'
import widgetLayout from '../public/widget/layout.json'
export type GlassesView = {
  kind?: 'reader'|'playing'|'passage'|'text-page'|'edition'|'transfer'|'setting'|'widget'|'menu'
  scope?:string; title?:string; body?:string; foot?:string; options?:{label:string}[]
  selection?:number; word?:string; size?:number; jacket?:string; progress?:number
  phase?:string; detail?:string; compact?:boolean; agent?:string; sourceWord?:number; context?:{before:string;word:string;after:string}
  ink?:number; nativeSample?:boolean; meter?:string; bookMeter?:string; recent?:string
  nextWord?:string|null
  keepReaderSlots?:boolean
}
type View = GlassesView

type Zone={name:string;x:number;y:number;w:number;h:number;text?:string;level?:number;image?:Uint8Array;key?:string;left?:number;word?:string}
export type Layout={width:number;parts:Zone[]}
const text=(name:string,x:number,y:number,w:number,h:number,content:string,level=4):Zone=>({name,x,y,w,h,text:content,level})
const bitmap=(name:string,x:number,y:number,w:number,h:number,image:Uint8Array,key:string):Zone=>({name,x,y,w,h,image,key})
const art=new Map<string,Promise<Uint8Array>>()
const wordRender=new Map<string,ReturnType<typeof wordImageRenderer>>()
function wordBytes(size:WordSize,word:string,ink:number){
  const key=size+'/'+ink
  let render=wordRender.get(key)
  if(!render){render=wordImageRenderer(size,ink);wordRender.set(key,render)}
  return render(word)
}
async function bytes(canvas:HTMLCanvasElement){
  const encoded=canvas.toDataURL('image/png').split(',')[1]
  canvas.width=canvas.height=0
  return Uint8Array.from(atob(encoded),ch=>ch.charCodeAt(0))
}
function getImage(src:string){
  let result=art.get(src)
  if(!result){result=fetch(src).then(async r=>{if(!r.ok)throw Error('Cover unavailable');return new Uint8Array(await r.arrayBuffer())});if(art.size>=32)art.delete(art.keys().next().value!);art.set(src,result);result.catch(()=>art.delete(src))}
  return result
}
function surface(width:number,height:number){
  const canvas=document.createElement('canvas');canvas.width=width;canvas.height=height
  const ctx=canvas.getContext('2d')!;ctx.fillStyle='black';ctx.fillRect(0,0,width,height);ctx.fillStyle='white'
  return {canvas,ctx}
}
// Static display type may span two SDK image containers. Playback never uses this path.
async function tiles(name:string,canvas:HTMLCanvasElement,x:number,y:number,key:string,tileWidth=288):Promise<Zone[]>{
  const result:Zone[]=[]
  for(let left=0;left<canvas.width;left+=tileWidth){
    const w=Math.min(tileWidth,canvas.width-left),slice=surface(w,canvas.height)
    slice.ctx.drawImage(canvas,-left,0)
    result.push(bitmap(name+result.length,x+left,y,w,canvas.height,await bytes(slice.canvas),key+':'+left))
  }
  canvas.width=canvas.height=0
  return result
}
const headings=new Map<string,Promise<Zone[]>>()
function headline(s:string,x=24,y=53,w=528,tileWidth=288){
  const key=JSON.stringify([s,x,y,w,tileWidth])
  const cached=headings.get(key)
  if(cached)return cached
  if(headings.size>=24)headings.delete(headings.keys().next().value!)
  const pending=drawHeadline(s,x,y,w,tileWidth)
  headings.set(key,pending);pending.catch(()=>headings.delete(key))
  return pending
}
async function drawHeadline(s:string,x:number,y:number,w:number,tileWidth:number){
  await document.fonts.load('600 32px Figtree',s)
  const {canvas,ctx}=surface(w,46)
  let size=32
  for(;size>21;size--){ctx.font='600 '+size+'px Figtree, sans-serif';if(ctx.measureText(s).width<=w-3)break}
  ctx.font='600 '+size+'px Figtree, sans-serif';ctx.textBaseline='middle'
  const characters=Array.from(s)
  while(characters.length && ctx.measureText(characters.join('')+(characters.length===Array.from(s).length?'':'…')).width>w-3)characters.pop()
  const visible=characters.join('');ctx.fillText(visible+(visible===s?'':'…'),0,23)
  return tiles('heading',canvas,x,y,s,tileWidth)
}
// Keep coordinates fixed while scrolling. G2 updates native text in place, without image acknowledgments.
function passage(v:View) {
  if (v.context) return v.context
  const words = (v.body || '').split(/\s+/)
  const index = v.sourceWord ?? 0
  return {before:words.slice(Math.max(0,index-9),index).join(' '),word:words[index] || '',after:words.slice(index+1,index+10).join(' ')}
}

function listContent(v:View,focus:number){
  const opts=v.options||[]
  const lines:string[]=[]
  let line=''
  for(const word of (v.body||'').split(/\s+/).filter(Boolean)){
    const next=line?line+' '+word:word
    if(line && getTextWidth(next)>512){lines.push(line);line=word}else line=next
  }
  if(line)lines.push(line)
  const description=lines.slice(0,opts.length?2:4)
  const capacity=Math.max(1,4-description.length)
  const start=Math.floor(focus/capacity)*capacity
  const rows=opts.slice(start,start+capacity).map((o,i)=>(start+i===focus?'›  ':'    ')+pxTruncate(o.label,483))
  return text('rows',24,102,528,143,[...description,...rows].join('\n'))
}
async function coverAt(src:string|undefined,x:number,y:number):Promise<Zone[]>{
  if(!src)return []
  try { return [bitmap('cover',x,y,96,144,await getImage(src),src)] }
  catch { return [] }
}
export async function compose(v:View,focus=0):Promise<Layout>{
  focus = Math.max(0,Math.min(focus,(v.options?.length ?? 1)-1))
  const parts:Zone[]=[]
  const add=(...zones:Zone[])=>parts.push(...zones)
  const top=()=>add(text('scope',24,13,528,34,pxTruncate(v.scope||'',524),2))
  const foot=(s:string)=>{
    const caption=v.agent || s
    if(caption)add(text('foot',24,247,528,36,pxTruncate(caption,516),2))
  }
  const readerDetails=(hidden:boolean)=>{
    const content=(value:string)=>hidden || (v.keepReaderSlots && !value) ? '\u200b' : value
    add(text('scope',24,13,528,34,content(pxTruncate(v.scope||'',524)),2),
      text('chapter',24,48,528,36,content(pxTruncate(v.title||'',523)),4),
      text('chapterLeft',24,207,345,34,content(v.meter||''),3),
      text('bookLeft',24,244,345,34,content(v.bookMeter||''),3),
      text('readerStatus',362,207,206,72,content([pxTruncate(v.agent||'',198) || '\u200b',v.foot].filter(Boolean).join('\n')),3))
  }
  const bigWord=(value:string,size?:number)=>{
    if(!size){
      const word=pxTruncate(value,556)
      const x=Math.max(0,Math.floor((576-getTextWidth(word))/2))
      // Direct G2 can position text without relying on spaces which its firmware may trim.
      add({...text('word',0,124,576,40,centerGlassesText(word),v.ink??4),left:x,word})
      return
    }
    const s=size as WordSize,b=wordImageBounds(s)
    add(bitmap('wordart',b.x,b.y,b.width,b.height,wordBytes(s,value,v.ink??4),s+':'+(v.ink??4)+':'+value))
  }
  if(v.kind==='widget'){
    const decl=v.compact?widgetLayout.card:widgetLayout.expanded
    const data:Record<string,string>={title:v.title||'',chapter:v.scope||'',progressCaption:v.detail||'',recent:v.recent||''}
    for(const t of decl.textObject)add(text(t.containerName,t.xPosition,t.yPosition,t.width,t.height,data[t.containerName]??t.content,['title','chapter'].includes(t.containerName)?4:2))
    const box=decl.imageObject[0];if(v.jacket)add(bitmap('cover',box.xPosition,box.yPosition,box.width,box.height,await getImage(v.jacket),v.jacket))
    return {width:v.compact?352:576,parts}
  }
  if(v.kind==='playing'){
    bigWord(v.word||'',v.size)
    if(v.keepReaderSlots) readerDetails(true)
    if (v.size && v.nextWord) wordBytes(v.size as WordSize,v.nextWord,v.ink??4)
  }else if(v.kind==='reader'){
    bigWord(v.word||'',v.size)
    readerDetails(false)
  }else if(v.kind==='edition'||v.kind==='transfer'){
    top();const cover=await coverAt(v.jacket,24,59),x=cover.length?140:24,w=550-x
    add(...cover)
    // Direct G2 has four bitmap slots. The cover takes two vertical tiles, leaving two for the title.
    add(...await headline(v.title||'',x,53,cover.length?400:w,cover.length?200:288))
    add(text('phase',x,112,w,44,pxTruncate(v.body||v.phase||'',w-4),4))
    add(text('detail',x,156,w,38,pxTruncate(v.detail||'',w-4),3))
    if(v.kind==='transfer')add(text('progress',x,196,w,43,v.progress===undefined?' ':v.progress+'%',4))
    else if(v.body && v.phase)add(text('availability',x,198,w,35,v.phase,2))
    if(v.options?.length)foot('›  '+v.options[focus].label+(v.options.length>1?'    ·    Scroll for choices':''))
    else foot(v.foot||'')
  }else if(v.kind==='setting'){
    top();add(text('setting',24,50,528,36,v.title||'',4))
    if(v.size || v.nativeSample)bigWord(v.word||'',v.size)
    else add(...await headline(v.word||'',24,115))
    add(text('settingValue',24,200,528,40,v.detail||'',4));foot(v.foot||'')
  }else if(v.kind==='passage'){
    const context=passage(v)
    const heading=[v.title,v.scope].filter(Boolean).join(' · ')
    // G2 needs 27 px per line and 4 px of padding on each edge.
    // Keep every box fixed so a swipe only changes the text.
    add(text('passageTitle',24,4,528,40,pxTruncate(heading,516),4),
      text('before',24,49,528,68,context.before || ' ',2),
      text('word',0,124,576,40,centerGlassesText(context.word)),
      text('after',24,171,528,68,context.after || ' ',2),
      text('foot',24,245,528,40,pxTruncate(v.agent || v.foot || '',516) || ' ',2))
  }else if(v.kind==='text-page'){
    add(text('scope',24,5,528,40,pxTruncate(v.scope || '',516),2),
      text('pageTitle',24,46,528,40,pxTruncate(v.title || '',516)),
      text('pageBody',24,88,528,151,v.body || ' '),
      text('foot',24,245,528,40,pxTruncate(v.foot || '',516),2))
  }else{
    top();add(...await headline(v.title||''))
    add(listContent(v,focus))
    const opts=v.options||[]
    foot(v.foot||(opts.length>1?opts.length+' choices   ·   Tap to choose':opts.length?'Tap to select':''))
  }
  return {width:576,parts}
}
export function nativeDisplay(bridge:EvenAppBridge,menu:MenuContainerProperty,alreadyStarted=false,receive:<T>(operation:Promise<T>)=>Promise<T>=p=>p){
  let previous:Zone[]=[],signature='',started=alreadyStarted,previousMenu=menu
  return async (layout:Layout,currentMenu=menu,force=false)=>{

    const parts=layout.parts.some(p=>!p.image)?layout.parts:[...layout.parts,text('input',0,110,576,70,' ')]
    const shape=parts.map(p=>[p.name,p.x,p.y,p.w,p.h,!!p.image].join('/')).join('|')
    const fresh=force||shape!==signature||!started||currentMenu!==previousMenu
    const capture=parts.findIndex(p=>!p.image)
    if(fresh){
      const boxes=parts.map((p,i)=>({containerID:i+1,containerName:p.name,xPosition:p.x,yPosition:p.y,width:p.w,height:p.h}))
      const textObject=parts.flatMap((p,i)=>p.image?[]:[new TextContainerProperty({...boxes[i],content:p.text||' ',textColor:p.level||4,isEventCapture:i===capture?1:0})])
      const imageObject=parts.flatMap((p,i)=>p.image?[new ImageContainerProperty(boxes[i])]:[])
      const page={containerTotalNum:parts.length,textObject,imageObject,menuObject:currentMenu}
      if(!started){
        const result=await receive(bridge.createStartUpPageContainer(new CreateStartUpPageContainer(page)))
        if(result!==0 && !await receive(bridge.rebuildPageContainer(new RebuildPageContainer(page))))throw Error('SDK rejected startup')
      }
      else if(!await receive(bridge.rebuildPageContainer(new RebuildPageContainer(page))))throw Error('SDK rejected layout')
      started=true;signature=shape;previousMenu=currentMenu
    }
    for(let i=0;i<parts.length;i++){
      const p=parts[i],o=previous[i],id={containerID:i+1,containerName:p.name}
      if(p.image && (fresh||p.key!==o?.key)){
        if(await receive(bridge.updateImageRawData(new ImageRawDataUpdate({...id,imageData:p.image})))!=='success')throw Error('SDK rejected '+p.name)
      }else if(!p.image && !fresh && (p.text!==o?.text||p.level!==o?.level)){
        if(!await receive(bridge.textContainerUpgrade(new TextContainerUpgrade({...id,content:p.text||' ',textColor:p.level||4}))))throw Error('SDK rejected text')
      }
    }
    previous=parts
  }
}
