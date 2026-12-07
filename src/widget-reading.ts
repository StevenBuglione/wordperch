import type {Gateway} from './kavita'

export type WidgetReading = {
  id:string; edition:string; title:string; chapter:string; fraction:number; complete:boolean;
  openedAt:number; savedAt:number; index:number; textOffset?:number; spine:number; wpm:number; cover?:string
}

// Keep only the newest pending reading position for this gateway. A delayed upload
// must never clear a newer position or a cover that finished decoding in the meantime.
export function widgetPublisher(server:()=>Gateway|null){
  let pending:WidgetReading|undefined
  let source=''
  let sending=false
  let lastRevision=0
  const key=(url:string)=>'wordperch.widget.pending:'+url
  function use(url:string){
    if(source===url)return
    source=url
    try{pending=JSON.parse(localStorage.getItem(key(url))||'null')??undefined}catch{pending=undefined}
  }
  async function flush(){
    const gateway=server()
    if(!gateway || sending)return
    use(gateway.url)
    if(!pending)return
    sending=true
    try{
      while(pending && server()?.url===gateway.url && source===gateway.url){
        const frame:WidgetReading=pending
        await gateway.publishWidget(frame)
        if(frame===pending){
          pending=undefined
          try{localStorage.removeItem(key(gateway.url))}catch{}
        }
      }
    }catch{ /* The next foreground, network, or heartbeat event retries. */ }
    finally{sending=false;if(server() && server()?.url!==gateway.url)void flush()}
  }
  return {flush,update(frame:WidgetReading){
    const gateway=server()
    if(!gateway)return
    use(gateway.url)
    if(pending && pending.openedAt>frame.openedAt)return
    lastRevision=Math.max(Date.now(),frame.openedAt,lastRevision+1,(pending?.savedAt??0)+1)
    pending={...frame,savedAt:lastRevision}
    try{localStorage.setItem(key(source),JSON.stringify(pending))}catch{}
    void flush()
  }}
}
