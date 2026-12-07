import {bookInputFromEpub} from './import-book'
import {parseEpub} from './epub'

self.onmessage=({data}:{data:{bytes:ArrayBuffer; filename:string}})=>{
  try {self.postMessage({book:bookInputFromEpub(parseEpub(data.bytes),data.filename)})}
  catch(error){self.postMessage({error:error instanceof Error?error.message:'Could not read EPUB'})}
}
