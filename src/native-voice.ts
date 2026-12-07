import {Capacitor,registerPlugin} from '@capacitor/core'
import type {Gateway} from './kavita'
import {diagnosticPreference} from './diagnostics'

type ReceiverState={enabled:boolean; state:string; route:string}
const receiver=registerPlugin<{
  start(options:{url:string}):Promise<ReceiverState>
  stop():Promise<ReceiverState>
  status():Promise<ReceiverState>
}>('AssistantAudio')

export function nativeVoiceReceiver(server:()=>Gateway|null) {
  if(Capacitor.getPlatform()!=='ios' || !Capacitor.isPluginAvailable('AssistantAudio'))return
  return {
    status:()=>receiver.status(),
    async set(on:boolean){
      if(!on)return receiver.stop()
      const gateway=server()
      if(!gateway)throw Error('Connect your private library gateway first.')
      return receiver.start({url:await gateway.startVoiceReceiver(diagnosticPreference())})
    },
  }
}
export type NativeVoiceReceiver=ReturnType<typeof nativeVoiceReceiver>
