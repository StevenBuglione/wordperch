import {bookInputFromEpub} from './import-book'
import {parseEpub} from './epub'
import type {BookInput} from './library'

export async function prepareBook(bytes:ArrayBuffer,filename:string,signal?:AbortSignal):Promise<BookInput>{
  signal?.throwIfAborted()
  const inline=()=>bookInputFromEpub(parseEpub(bytes),filename)
  if(typeof Worker==='undefined')return inline()
  let worker:Worker
  try {worker=new Worker(new URL('./epub-worker.ts',import.meta.url),{type:'module'})}
  catch{return inline()}
  try {
    return await new Promise<BookInput>((resolve,reject)=>{
      const abort=()=>reject(signal?.reason)
      signal?.addEventListener('abort',abort,{once:true})
      const release=()=>signal?.removeEventListener('abort',abort)
      worker.onerror=()=>{release();try{signal?.throwIfAborted();resolve(inline())}catch(error){reject(error)}}
      worker.onmessage=({data})=>{release();if(data.error)reject(new Error(data.error));else resolve(data.book)}
      worker.postMessage({bytes,filename})
    })
  }finally{worker.terminate()}
}
