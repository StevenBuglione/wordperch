import type { Gateway } from './kavita'
import type { DiagnosticMark } from './diagnostics'

const audioPrime = 'data:audio/wav;base64,UklGRigAAABXQVZFZm10IBAAAAABAAEAgD4AAAB9AAACABAAZGF0YQQAAAAAAAAA'
const sentenceEnded = new Set(['turn.ended','turn.completed','turn.finished','response.done','response.output_audio.done'])

function delay(milliseconds: number, signal: AbortSignal) {
  return new Promise<void>((resolve,reject) => {
    const timer = window.setTimeout(() => { cleanup(); resolve() },milliseconds)
    const abort = () => {cleanup(); reject(signal.reason)}
    const cleanup = () => {window.clearTimeout(timer); signal.removeEventListener('abort',abort)}
    if (signal.aborted) abort()
    else signal.addEventListener('abort',abort,{once:true})
  })
}

export function createGPTSpeech(gateway: () => Gateway | null, trace?: DiagnosticMark,
  backgrounded = () => false) {
  let audio: HTMLAudioElement | undefined
  let context: AudioContext | undefined
  let active: {signal:AbortSignal; connection:RTCPeerConnection; ready:Promise<{id:string;sdp:string}>;
    destination:MediaStreamAudioDestinationNode; nextAudio:number; transcript?: {text:string; at:number};
    dispose: () => void} | undefined
  const retryAfter = new WeakMap<AbortSignal,number>()
  let heard = 0
  let ended = 0
  let requestedAt = 0
  let requestedReply: {signal:AbortSignal; stop:AbortSignal; received:number; length:number; playing?:boolean; progress?:(ratio:number)=>void} | undefined
  let muted = false
  let client: string | undefined

  function clientId() {
    if (client) return client
    const name = 'wordperch.voice-client'
    try {
      const stored = localStorage.getItem(name)
      client = stored && /^[0-9a-f-]{36}$/.test(stored) ? stored : crypto.randomUUID()
      localStorage.setItem(name,client)
    } catch { client ??= crypto.randomUUID() }
    return client
  }

  function speaker() {
    if (!audio) {
      audio = new Audio()
      audio.preload = 'auto'
      audio.autoplay = true
      audio.setAttribute?.('playsinline','')
      if (typeof document !== 'undefined') { audio.hidden=true; document.body.append(audio) }
    }
    return audio
  }

  function playbackSession() {
    const session = (navigator as Navigator & {audioSession?: {type:string}}).audioSession
    if (!session || session.type === 'playback') return
    try { session.type = 'playback' } catch { /* The host controls the audio session. */ }
  }

  async function open(server: Gateway, signal: AbortSignal) {
    const output = speaker()
    playbackSession()
    context ??= new AudioContext()
    void context.resume().catch(() => {})
    const audioContext = context
    const destination = audioContext.createMediaStreamDestination()
    const connection = new RTCPeerConnection({iceServers:[]})
    trace?.('realtime.offer')
    connection.onconnectionstatechange = () => trace?.('realtime.connection',{connection:connection.connectionState})
    const events = connection.createDataChannel('oai-events')
    connection.addTrack(destination.stream.getAudioTracks()[0],destination.stream)
    output.muted = true
    function verifyMedia() {
      window.setTimeout(() => {
        if (signal.aborted || active?.connection !== connection) return
        void connection.getStats().then(stats => {
          for (const item of stats.values()) {
            if (item.type === 'inbound-rtp' && (item.kind === 'audio' || item.mediaType === 'audio')) {
              trace?.('realtime.media',{count:item.packetsReceived,bytes:item.bytesReceived,paused:output.paused,muted:output.muted})
              break
            }
          }
        }).catch(() => {})
      },650)
    }
    events.addEventListener('message', event => {
      try {
        const data = JSON.parse(String(event.data)) as {type?:string; turn?:{role?:string; transcript?:string};
          item?:{text?:string}}
        const live = active
        if (live?.connection !== connection || signal.aborted) return
        const reply = requestedReply
        if (reply?.stop.aborted) return
        if (reply?.signal === signal && data.type?.startsWith('output_transcript.')) {
          if (heard < requestedAt) {
            trace?.('realtime.output-transcript')
            verifyMedia()
          }
          heard = performance.now()
          if (data.type === 'output_transcript.added' && data.item?.text) {
            reply.received += data.item.text.length
            if (reply.playing) reply.progress?.(Math.min(.98,reply.received / reply.length))
          }
        } else if (!reply && data.type === 'turn.done' && data.turn?.role === 'user' && data.turn.transcript) {
          const text = data.turn.transcript.trim()
          live.transcript = {text,at:performance.now()}
        } else if (reply?.signal === signal &&
            ((data.type === 'turn.done' && data.turn?.role === 'assistant') || (data.type && sentenceEnded.has(data.type)))) {
          ended = performance.now()
        }
      } catch { /* Keep audio independent of an unknown event. */ }
    })
    connection.ontrack = event => {
      trace?.('realtime.audio-track',{muted:event.track.muted})
      if(signal.aborted || active?.connection!==connection)return
      output.srcObject = event.streams[0] ?? new MediaStream([event.track])
      void output.play().then(() => trace?.('realtime.playing'),error => trace?.('realtime.play-blocked',{code:error?.name}))
    }
    let id: string | undefined
    let heartbeat: ReturnType<typeof setInterval> | undefined
    const dispose = () => {
      clearInterval(heartbeat)
      connection.close()
      destination.stream.getTracks().forEach(track => track.stop())
      if (active?.connection === connection) {
        active = undefined
        output.pause()
        output.srcObject = null
      }
      if (id) void server.endLiveVoice(id).catch(() => {})
    }
    signal.addEventListener('abort',dispose,{once:true})
    const ready = (async () => {
      try {
        await connection.setLocalDescription(await connection.createOffer())
        const deadline = performance.now() + 1900
        while (connection.iceGatheringState !== 'complete' && performance.now() < deadline) await delay(30,signal)
        signal.throwIfAborted()
        // Wordperch resolves every turn against the reader before authorizing speech.
        const call = await server.startLiveVoice(connection.localDescription!.sdp,signal,false,clientId())
        id = call.id
        signal.throwIfAborted()
        await connection.setRemoteDescription({type:'answer',sdp:call.sdp})
        const connectedBy = performance.now() + 9000
        while (events.readyState !== 'open') {
          if (performance.now() > connectedBy || ['closed','failed'].includes(connection.connectionState))
            throw new Error('GPT realtime audio couldn’t connect.')
          await delay(45,signal)
        }
        heartbeat = setInterval(() => {void server.keepLiveVoice(call.id,signal).catch(() => {})},45000)
        trace?.('realtime.channel-ready')
        return call
      } catch (error) {
        if (!signal.aborted) retryAfter.set(signal,performance.now() + 3500)
        trace?.('realtime.open-failed',{connection:connection.connectionState,code:error instanceof Error ? error.name : undefined})
        signal.removeEventListener('abort',dispose)
        dispose()
        throw error
      }
    })()
    active = {signal,connection,ready,destination,nextAudio:0,dispose}
    return ready
  }

  function sendAudio(pcm: Uint8Array, signal: AbortSignal) {
    if (backgrounded()) return
    const server = gateway()
    if (!server || signal.aborted || typeof AudioContext === 'undefined' || typeof RTCPeerConnection === 'undefined') return
    if (active?.signal !== signal) begin(signal)
    const live = active
    const audioContext = context
    if (!live || !audioContext || pcm.byteLength < 2) return
    const input = new Int16Array(pcm.byteLength >> 1)
    const bytes = new DataView(pcm.buffer,pcm.byteOffset,pcm.byteLength)
    for (let i=0;i<input.length;i++) input[i] = bytes.getInt16(i*2,true)
    void live.ready.then(() => {
      if (active !== live || signal.aborted) return
      const buffer = audioContext.createBuffer(1,input.length,16000)
      const samples = buffer.getChannelData(0)
      for (let i=0;i<samples.length;i++) samples[i] = input[i] / 32768
      const source = audioContext.createBufferSource()
      source.buffer = buffer
      source.connect(live.destination)
      const at = Math.max(live.nextAudio,audioContext.currentTime + 0.055)
      source.start(at)
      live.nextAudio = at + buffer.duration
      const abort = () => {try { source.stop() } catch { /* The buffer may already have ended. */ }}
      signal.addEventListener('abort',abort,{once:true})
      source.onended = () => { signal.removeEventListener('abort',abort); source.disconnect(); samples.fill(0) }
    }).catch(() => {}).finally(() => input.fill(0))
  }

  function begin(signal: AbortSignal) {
    const server = gateway()
    if (backgrounded() || !server || signal.aborted || active?.signal === signal || performance.now() < (retryAfter.get(signal) ?? 0) ||
        typeof AudioContext === 'undefined' || typeof RTCPeerConnection === 'undefined') return
    void open(server,signal).catch(() => {})
  }

  function readyTone() {
    if (typeof AudioContext === 'undefined') return
    context ??= new AudioContext()
    const device = context
    const play = () => {
      const at = device.currentTime
      const oscillator = device.createOscillator()
      const volume = device.createGain()
      oscillator.frequency.setValueAtTime(620,at)
      oscillator.frequency.setValueAtTime(820,at+.065)
      volume.gain.setValueAtTime(.001,at)
      volume.gain.exponentialRampToValueAtTime(.048,at+.02)
      volume.gain.exponentialRampToValueAtTime(.001,at+.14)
      oscillator.connect(volume).connect(device.destination)
      oscillator.addEventListener('ended',() => {oscillator.disconnect();volume.disconnect()},{once:true})
      oscillator.start(at)
      oscillator.stop(at+.145)
      trace?.('realtime.ready-tone')
    }
    if (device.state === 'running') play()
    else void device.resume().then(play,() => trace?.('realtime.tone-blocked'))
  }

  async function transcript(signal: AbortSignal) {
    const live = active
    if (live?.signal !== signal) return
    const limit = performance.now() + 420
    while (active === live && !signal.aborted && performance.now() < limit) {
      const result = live.transcript
      live.transcript = undefined
      if (result && performance.now() - result.at < 5500) return result.text
      await delay(60,signal)
    }
  }

  async function fetchVoiceMedia(url:string,signal:AbortSignal) {
      const response=await fetch(url,{credentials:'omit',referrerPolicy:'no-referrer',
        signal:AbortSignal.any([signal,AbortSignal.timeout(65000)])})
      if(!response.ok || !response.headers.get('content-type')?.startsWith('audio/wav')){
        trace?.('realtime.media-fetch-error',{status:response.status})
        throw new Error('GPT audio could not be loaded')
      }
      return response.arrayBuffer()
  }

  async function playRunningContext(bytes:ArrayBuffer,signal:AbortSignal,started:number,report?:(ratio:number)=>void):Promise<{played:boolean; offset:number}>{
    const device=context
    const result={played:false,offset:0}
    if(device?.state!=='running')return result
    let source:AudioBufferSourceNode|undefined
    try{
      const samples=await device.decodeAudioData(bytes.slice(0))
      signal.throwIfAborted()
      if(device.state!=='running')return result
      source=device.createBufferSource()
      source.buffer=samples
      source.connect(device.destination)
      const node=source
      const from=device.currentTime
      const playingAt=performance.now()
      result.played=await new Promise<boolean>((resolve)=>{
        let progress=false
        const finish=(ok:boolean)=>{
          result.offset=Math.max(0,Math.min(samples.duration,device.currentTime-from))
          clearInterval(timer)
          signal.removeEventListener('abort',abort)
          node.onended=null
          resolve(ok)
        }
        const abort=()=>finish(false)
        const timer=setInterval(()=>{
          if(device.state!=='running' || performance.now()-playingAt>(samples.duration+3)*1000){finish(false);return}
          if(!progress && device.currentTime>from){
            progress=true
            trace?.('realtime.media-playing',{route:'audio-context',duration:Math.round(performance.now()-started)})
          }
          if(progress && samples.duration>0) report?.(Math.min(1,(device.currentTime-from)/samples.duration))
        },100)
        signal.addEventListener('abort',abort,{once:true})
        node.onended=()=>finish(device.currentTime>=from+samples.duration-.05)
        try{node.start()}catch{finish(false)}
      })
      return result
    }catch{return result}
    finally{
      if(source){try{source.stop()}catch{}source.disconnect()}
    }
  }

  async function playMediaReply(server:Gateway,text:string,signal:AbortSignal,report?:(ratio:number)=>void){
    if(active)active.dispose()
    const output=speaker()
    output.muted = muted
    playbackSession()
    trace?.('realtime.media-request')
    const started=performance.now()
    let url:string|undefined
    let objectUrl:string|undefined
    let advanced=false
    let nativeTicket:string|undefined
    let cancelNative:(()=>void)|undefined
    try{
      const delivery=await server.voiceReply(text,signal,backgrounded())
      url=delivery.url
      if(delivery.native){
        nativeTicket=delivery.ticket
        cancelNative=()=>{void server.cancelVoiceReply(delivery.ticket).catch(()=>{})}
        if(signal.aborted){cancelNative();return false}
        signal.addEventListener('abort',cancelNative,{once:true})
        trace?.('realtime.native-delivery')
        let playing=false
        while(!signal.aborted && performance.now()-started<125000){
          try{
            const status=await server.voiceStatus(delivery.ticket,signal)
            if(status.state==='ended'){
              trace?.('realtime.media-ended',{route:status.route,accepted:true})
              nativeTicket=undefined
              return true
            }
            if(['expired','cancelled','failed'].includes(status.state))return false
            if(status.state==='playing' && !playing){
              playing=true
              trace?.('realtime.media-playing',{route:status.route,duration:Math.round(performance.now()-started)})
            }
          }catch{signal.throwIfAborted()}
          await delay(650,signal)
        }
        return false
      }
      signal.throwIfAborted()
      trace?.('realtime.media-ticket',{duration:Math.round(performance.now()-started)})
      let resumeAt=0
      if(context?.state==='running' || !backgrounded()){
        const bytes=await fetchVoiceMedia(url,signal).catch(() => undefined)
        signal.throwIfAborted()
        if(bytes){
          const {played,offset}=await playRunningContext(bytes,signal,started,report)
          if(played){trace?.('realtime.media-ended',{route:'audio-context',accepted:true});return true}
          resumeAt=offset
          signal.throwIfAborted()
          objectUrl=URL.createObjectURL(new Blob([bytes],{type:'audio/wav'}))
          url=objectUrl
        }
      }
      output.srcObject=null
      output.src=url
      if(resumeAt>0)output.currentTime=resumeAt
      const finished=new Promise<boolean>((resolve,reject)=>{
        const done=(ok:boolean)=>{cleanup();resolve(ok)}
        const progress=()=>{
          if(!advanced && output.currentTime>resumeAt && !output.paused){
            advanced=true
            trace?.('realtime.media-playing',{duration:Math.round(performance.now()-started)})
          }
          if (!output.paused && Number.isFinite(output.duration) && output.duration > 0) report?.(output.currentTime / output.duration)
        }
        const ended=()=>{progress();done(advanced || output.currentTime>0)}
        const failed=()=>done(false)
        const cleanup=()=>{
          clearTimeout(timeout)
          output.removeEventListener('timeupdate',progress)
          output.removeEventListener('ended',ended)
          output.removeEventListener('error',failed)
          signal.removeEventListener('abort',failed)
        }
        const timeout=setTimeout(failed,125000)
        output.addEventListener('timeupdate',progress)
        output.addEventListener('ended',ended)
        output.addEventListener('error',failed)
        signal.addEventListener('abort',failed,{once:true})
        void output.play().catch(error=>{cleanup();reject(error)})
      })
      const ok=await finished
      if(!signal.aborted)trace?.(ok?'realtime.media-ended':'realtime.media-blocked',{paused:output.paused,accepted:advanced})
      return ok
    }catch(error){
      if(!signal.aborted)trace?.('realtime.media-blocked',{code:error instanceof Error?error.name:undefined,paused:output.paused})
      return false
    }finally{
      if(cancelNative)signal.removeEventListener('abort',cancelNative)
      if(nativeTicket && !signal.aborted)cancelNative?.()
      if(url){
        if(output.getAttribute('src')===url){output.pause();output.removeAttribute('src');output.load()}
      }
      if(objectUrl)URL.revokeObjectURL(objectUrl)
    }
  }

  async function speak(text: string, signal: AbortSignal, progress?:(ratio:number)=>void, connectionSignal = signal): Promise<boolean> {
    const server = gateway()
    if (!server || signal.aborted) return false
    if (backgrounded() || typeof RTCPeerConnection === 'undefined') return playMediaReply(server,text,signal,progress)
    let mediaAdvanced = false
    let reply: typeof requestedReply
    try {
      const {id} = await (active?.signal === connectionSignal ? active.ready : open(server,connectionSignal))
      signal.throwIfAborted()
      const output = speaker()
      // A previously tapped sample can leave the same element authorized to play replies.
      if (output.srcObject && output.paused) void output.play().catch(() => {})
      if (active?.signal === connectionSignal && context && active.nextAudio > context.currentTime) {
        await delay(Math.min(2400,(active.nextAudio - context.currentTime) * 1000 + 180),signal)
      }
      const start = performance.now()
      const initialStream = output.srcObject
      const initialTime = output.currentTime
      requestedAt = start
      reply = {signal:connectionSignal,stop:signal,received:0,length:Math.max(1,text.length),progress}
      requestedReply = reply
      output.muted = muted
      await server.speakLive(id,text,signal)
      trace?.('realtime.reply-sent',{paused:output.paused})
      const words = text.trim().split(/\s+/).length
      const deadline = start + Math.min(42000,5500 + words * 480)
      while (performance.now() < deadline) {
        const stream = output.srcObject as MediaStream | null
        const trackReady = stream?.getAudioTracks().some(track => track.readyState === 'live' && track.enabled && !track.muted)
        if (!mediaAdvanced && trackReady && !output.paused && !output.muted &&
            output.currentTime > (stream === initialStream ? initialTime : 0)) {
          mediaAdvanced = true
          reply.playing = true
          progress?.(Math.min(.98, reply.received / reply.length))
          trace?.('realtime.reply-playing',{route:'webrtc',duration:Math.round(performance.now()-start)})
        }
        if (heard < start && performance.now() - start > 6500) throw new Error('Realtime audio did not arrive.')
        if (ended >= start && heard >= start && !mediaAdvanced && performance.now() - ended > 1200)
          throw new Error('Realtime reply had no advancing audio track.')
        if (ended >= start && heard >= start && mediaAdvanced) {
          await delay(450,signal)
          if (output.paused) throw new Error('Realtime playback is paused.')
          return true
        }
        if (heard >= start && performance.now() - heard > Math.max(2200,words * 370)) break
        await delay(120,signal)
      }
      if (heard >= start && mediaAdvanced && !output.paused) return true
      throw new Error('Realtime audio did not play.')
    } catch (error) {
      if (signal.aborted) return false
      trace?.('realtime.reply-failed',{code:error instanceof Error ? error.name : undefined,paused:audio?.paused,
        reason:heard >= requestedAt ? 'audio-playback' : 'no-audio-events'})
      if (active?.signal === connectionSignal) active.dispose()
      if (!mediaAdvanced && !muted) return playMediaReply(server,text,signal,progress)
      return false
    }
    finally {
      if (reply && requestedReply === reply) {
        requestedReply = undefined
        if (active?.signal === connectionSignal && audio) audio.muted = true
      }
      if (active?.signal === connectionSignal) active.transcript = undefined
    }
  }

  function prepare() {
    playbackSession()
    const output = speaker()
    if (!output.srcObject && !output.getAttribute('src')) {
      output.src = audioPrime
      void output.play().catch(() => {})
    }
    if (typeof AudioContext !== 'undefined') {
      context ??= new AudioContext()
      void context.resume().catch(() => {})
    }
  }

  return {speak,prepare,begin,readyTone,
    async sample(text:string){
      prepare()
      const server=gateway()
      return server ? playMediaReply(server,text,new AbortController().signal) : false
    },sendAudio,transcript,
    mute(value:boolean) {
      muted = value
      if (audio) audio.muted = value || Boolean(active && !requestedReply)
    }}
}
