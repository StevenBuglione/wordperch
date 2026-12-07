import {useEffect,useState} from 'react'
import {createRoot} from 'react-dom/client'
import {flushSync} from 'react-dom'
import '@astryxdesign/core/reset.css'
import '@astryxdesign/core/astryx.css'
import {AppShell} from '@astryxdesign/core/AppShell'
import {HStack,VStack} from '@astryxdesign/core/Stack'
import {TextInput} from '@astryxdesign/core/TextInput'
import {Button} from '@astryxdesign/core/Button'
import {Text} from '@astryxdesign/core/Text'
import {Theme} from '@astryxdesign/core/theme'
import {themes,defaultThemeSlug} from '../../src/astryx-themes'
import {waitForEvenAppBridge,MenuContainerProperty,MenuItemProperty} from '@evenrealities/even_hub_sdk'
import {actionForEvenHubEvent} from '../../src/events'
import {compose,nativeDisplay,type Layout} from './display'
import {lookup,scenes} from './scenes'
import {Walkthrough} from './controller'

const params=new URLSearchParams(location.search),native=params.has('native'),audit=params.has('capture')
const host='http://127.0.0.1:5282'
let drawSDK:((l:Layout)=>Promise<void>)|undefined,revision=0,queue=Promise.resolve()
let current:Layout|undefined
const model=new Walkthrough(()=>{void update().catch(report)})
const notify=()=>window.dispatchEvent(new Event('wordperch-design'))
function report(e:unknown){console.error('Wordperch design',String(e));document.getElementById('issue')!.textContent=String(e)}

const cache=new Map<string,HTMLImageElement>()
async function mirror(layout:Layout){
  const canvas=document.querySelector('canvas')!, surface=document.createElement('canvas')
  surface.width=layout.width;surface.height=288
  const ctx=surface.getContext('2d')!
  ctx.fillStyle='black';ctx.fillRect(0,0,layout.width,288)
  for(const p of layout.parts){
    if(p.image){
      let im=cache.get(p.key!)
      if(!im){const uri=URL.createObjectURL(new Blob([new Uint8Array(p.image)],{type:'image/png'}))
        try{im=new Image();im.src=uri;await im.decode();if(cache.size>125)cache.clear();cache.set(p.key!,im)}finally{URL.revokeObjectURL(uri)}}
      ctx.drawImage(im,p.x,p.y,p.w,p.h)
    }else{
      ctx.save();ctx.beginPath();ctx.rect(p.x,p.y,p.w,p.h);ctx.clip();ctx.fillStyle=p.level===2?'#888':p.level===3?'#bbb':'white';ctx.font='20px Arial'
      const lines:string[]=[]
      for(const s of (p.text||'').split('\n')){
        if(s.startsWith(' ')){lines.push(s);continue}
        let row='';for(const w of s.split(' ')){const next=row?row+' '+w:w;if(row && ctx.measureText(next).width>p.w){lines.push(row);row=w}else row=next}lines.push(row)
      }
      lines.forEach((l,i)=>ctx.fillText(l,p.x,p.y+22+i*27));ctx.restore()
    }
  }
  ctx.globalCompositeOperation='multiply';ctx.fillStyle='#8dff88';ctx.fillRect(0,0,surface.width,288)
  canvas.width=layout.width;canvas.height=288;canvas.getContext('2d')!.drawImage(surface,0,0)
}
function update(){
  const rev=++revision,id=model.id,v=model.view(),focus=model.focus
  const render=async()=>{
    if(rev!==revision)return
    const layout=await compose(v,focus)
    if(rev!==revision)return
    if(drawSDK)await drawSDK(layout)
    await mirror(layout);current=layout;notify()
    console.info('Wordperch screen',id,focus)
  }
  queue=queue.catch(()=>{}).then(render);return queue
}
function Controls(){
  const [,refresh]=useState(0),[utterance,setUtterance]=useState('')
  useEffect(()=>{const fn=()=>refresh(v=>v+1);window.addEventListener('wordperch-design',fn);return()=>window.removeEventListener('wordperch-design',fn)},[])
  return <Theme theme={themes[defaultThemeSlug]} mode="dark"><AppShell><VStack as="section" gap={4} hAlign="center">
    <Text type="supporting">Wordperch glasses preview</Text>
    <label>Screen <select value={model.id} onChange={e=>model.reset(e.target.value)}>{[...new Set(scenes.map(s=>s.family))].map(f=><optgroup key={f} label={f}>{scenes.filter(s=>s.family===f).map(s=><option key={s.id} value={s.id}>{s.label}</option>)}</optgroup>)}</select></label>
    <canvas aria-label="Glasses display" width={576} height={288} style={{maxWidth:'100%',height:'auto'}}/>
    <HStack gap={2} wrap="wrap"><Button label="Up" onClick={()=>model.scroll(-1)}/><Button label="Down" onClick={()=>model.scroll(1)}/><Button label="Tap" onClick={()=>model.tap()}/><Button label="Back" onClick={()=>model.back()}/><Button label="Menu" onClick={()=>model.menu()}/></HStack>
    <Text type="supporting">Arrow keys scroll. Enter selects. Escape goes back. M opens the menu.</Text>
    <form onSubmit={e=>{e.preventDefault();model.say(utterance);setUtterance('')}}><HStack gap={2}>
      <TextInput label="Try an agent request" value={utterance} onChange={setUtterance}/>
      <Button label="Send to Jeff" type="submit"/>
    </HStack></form>
    <Text type="supporting">{model.feedback||'Try “Open Fiction to chapter two”, then “the second one”. Typed speech uses the sample library.'}</Text>
    <output id="issue" aria-live="polite"/>
  </VStack></AppShell></Theme>
}
flushSync(()=>createRoot(document.getElementById('controls')!).render(<Controls/>))
window.addEventListener('keydown',e=>{
  if((e.target as HTMLElement)?.closest('select,button,input'))return
  const act:Record<string,()=>void>={ArrowUp:()=>model.scroll(-1),ArrowDown:()=>model.scroll(1),Enter:()=>model.tap(),Escape:()=>model.back(),m:()=>model.menu()}
  if(act[e.key]){e.preventDefault();act[e.key]()}
})
const sleep=(ms:number)=>new Promise(r=>setTimeout(r,ms))
async function initialize(){
  if(native){
    const bridge=await waitForEvenAppBridge()
    const entries=['Quick actions','Library','Chapter quiz','Dictate note','Talk to Jeff']
    const menu=new MenuContainerProperty({menuItems:entries.map((itemName,i)=>new MenuItemProperty({itemID:i+1,itemName}))})
    drawSDK=nativeDisplay(bridge,menu)
    bridge.onEvenHubEvent(e=>{
      if(e.menuItemClickEvent){const id=['menu','library','quiz','mic','talk'][Number(e.menuItemClickEvent.itemID)-1];if(id)model.go(id);return}
      switch(actionForEvenHubEvent(e)){
        case 'toggle':model.tap();break
        case 'advance':model.scroll(1);break
        case 'rewind':model.scroll(-1);break
        case 'assistant':model.go('inline');break
        case 'exit':model.back();break
      }
    })
  }
  const id=params.get('screen')||'reader'
  model.reset(lookup.has(id)?id:'reader');await queue
  if(audit){
    for(const scene of scenes){
      model.reset(scene.id,true);await queue;await sleep(95)
      const res=await fetch(host+'/capture',{method:'POST',body:JSON.stringify({id:scene.id,label:scene.label,family:scene.family,before:scene.before,width:current!.width,parts:current!.parts.map(z=>({name:z.name,text:z.text}))})})
      if(!res.ok)throw Error('Capture failed for '+scene.id)
    }
    model.reset('reader');await queue;await fetch(host+'/done',{method:'POST',body:'{}'})
  }
}
void initialize().catch(report)
