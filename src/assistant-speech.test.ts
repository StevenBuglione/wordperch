import { afterEach, expect, it, vi } from 'vitest'
import { createGPTSpeech } from './assistant-speech'
import type { Gateway } from './kavita'

afterEach(() => {vi.useRealTimers(); vi.unstubAllGlobals()})

it.each([true, false])('uses the microphone session for transcription and verifies reply playback (audio track attached: %s)', async hasTrack => {
  vi.useFakeTimers()
  vi.stubGlobal('window',globalThis)
  let output!: {muted:boolean; currentTime:number}
  vi.stubGlobal('Audio',class {
    currentTime = 0
    muted = false
    paused = false
    constructor() {output = this}
    getAttribute() {return null}
    async play() {}
    pause() {}
  })
  vi.stubGlobal('AudioContext',class {
    async resume() {}
    createMediaStreamDestination() {
      return {stream:{getAudioTracks:() => [{}],getTracks:() => []}}
    }
  })
  const events = Object.assign(new EventTarget(),{readyState:'open'})
  vi.stubGlobal('RTCPeerConnection',class {
    connectionState = 'connected'
    iceGatheringState = 'complete'
    localDescription = {sdp:'offer'}
    createDataChannel() {return events}
    addTrack() {}
    async createOffer() {return this.localDescription}
    async setLocalDescription() {}
    ontrack?: (event: unknown) => void
    async setRemoteDescription() {
      if (hasTrack) {
        const track = {kind:'audio',readyState:'live',enabled:true,muted:false}
        this.ontrack?.({track,streams:[{getAudioTracks:() => [track]}]})
      }
    }
    async getStats() {return new Map()}
    close() {}
  })
  const trace = vi.fn()
  const endLiveVoice = vi.fn().mockResolvedValue(undefined)
  const startLiveVoice = vi.fn().mockResolvedValue({id:'sample',sdp:'answer',duplex:false})
  const emit = (data:unknown) => events.dispatchEvent(new MessageEvent('message',{data:JSON.stringify(data)}))
  const speakLive = vi.fn(async () => {
    expect(output.muted).toBe(false)
    output.currentTime = .2
    emit({type:'output_transcript.added',item:{text:'The keeper guided the ferry.'}})
    emit({type:'turn.done',turn:{role:'assistant'}})
  })
  const voiceReply = vi.fn().mockRejectedValue(new Error('Media unavailable'))
  const speech = createGPTSpeech(() => ({startLiveVoice,endLiveVoice,speakLive,voiceReply}) as unknown as Gateway,trace)
  const controller = new AbortController()
  speech.begin(controller.signal)
  await vi.advanceTimersByTimeAsync(100)
  expect(startLiveVoice).toHaveBeenCalledWith('offer',controller.signal,false,expect.any(String))
  emit({type:'output_transcript.added',item:{text:'Which book did you mean?'}})
  emit({type:'turn.done',turn:{role:'user',transcript:'Can you summarize Chapter 3?'}})
  expect(output.muted).toBe(true)
  expect(trace).not.toHaveBeenCalledWith('realtime.output-transcript')
  expect(await speech.transcript(controller.signal)).toBe('Can you summarize Chapter 3?')
  await vi.advanceTimersByTimeAsync(100)
  const progress = vi.fn()
  const guide = new AbortController()
  const spoken = speech.speak('The keeper guided the ferry.',guide.signal,progress,controller.signal)
  await vi.advanceTimersByTimeAsync(1800)
  expect(await spoken).toBe(hasTrack)
  expect(voiceReply).toHaveBeenCalledTimes(hasTrack ? 0 : 1)
  if (!hasTrack) {
    controller.abort()
    return
  }
  expect(progress).toHaveBeenCalledWith(.98)
  expect(output.muted).toBe(true)
  expect(endLiveVoice).not.toHaveBeenCalled()
  guide.abort()
  expect(startLiveVoice).toHaveBeenCalledTimes(1)
  expect(endLiveVoice).not.toHaveBeenCalled()
  controller.abort()
})

it('plays a locked reply once through media, reporting progress only after the playback clock advances',async()=>{
  vi.stubGlobal('window',globalThis)
  const trace=vi.fn()
  const offer=vi.fn()
  let output!:ElementAudio
  class ElementAudio extends EventTarget {
    src=''
    srcObject=null
    currentTime=0
    paused=true
    constructor(){super();output=this}
    getAttribute(){return this.src}
    removeAttribute(){this.src=''}
    setAttribute(){}
    async play(){this.paused=false}
    pause(){this.paused=true}
    load(){}
  }
  vi.stubGlobal('Audio',ElementAudio)
  const voiceReply=vi.fn(async()=>({url:'https://private.test/voice-media/sample'}))
  const speech=createGPTSpeech(()=>({startLiveVoice:offer,voiceReply}) as unknown as Gateway,trace,()=>true)
  const signal=new AbortController().signal
  speech.begin(signal)
  const spoken=speech.speak('Chapter two.',signal)
  await vi.waitFor(()=>expect(output?.paused).toBe(false))
  expect(trace.mock.calls.some(([event])=>event==='realtime.media-playing')).toBe(false)
  output.currentTime=.5
  output.dispatchEvent(new Event('timeupdate'))
  output.dispatchEvent(new Event('ended'))
  expect(await spoken).toBe(true)
  expect(trace.mock.calls.some(([event])=>event==='realtime.media-playing')).toBe(true)
  expect(voiceReply).toHaveBeenCalledTimes(1)
  expect(offer).not.toHaveBeenCalled()
})

it('delivers a locked reply to the running iPhone audio context and waits for audio completion',async()=>{
  vi.useFakeTimers()
  vi.stubGlobal('window', globalThis)
  const trace=vi.fn()
  let node!: {start:ReturnType<typeof vi.fn>; onended:(()=>void)|null}
  let clock=0
  class DeviceAudio extends EventTarget {
    src=''
    getAttribute(){return this.src}
    async play(){}
    setAttribute(){}
  }
  vi.stubGlobal('Audio',DeviceAudio)
  vi.stubGlobal('AudioContext',class {
    state='running'
    destination={}
    get currentTime(){return clock}
    async resume(){}
    async decodeAudioData(){return {duration:1.5}}
    createBufferSource(){return node=Object.assign({onended:null,start:vi.fn()},{connect:vi.fn(),stop:vi.fn(),disconnect:vi.fn()})}
  })
  vi.stubGlobal('fetch',vi.fn(async()=>new Response(new Uint8Array(16),{headers:{'Content-Type':'audio/wav'}})))
  const voiceReply=vi.fn(async()=>({url:'https://private.test/voice-media/test'}))
  const speech=createGPTSpeech(()=>({voiceReply}) as unknown as Gateway,trace,()=>true)
  speech.prepare()
  const spoken=speech.speak('Reading paused.',new AbortController().signal)
  await vi.advanceTimersByTimeAsync(10)
  expect(node.start).toHaveBeenCalledOnce()
  expect(trace.mock.calls.some(([name])=>name==='realtime.media-playing')).toBe(false)
  clock=.25
  await vi.advanceTimersByTimeAsync(150)
  expect(trace).toHaveBeenCalledWith('realtime.media-playing',expect.objectContaining({route:'audio-context'}))
  clock=1.5
  node.onended?.()
  expect(await spoken).toBe(true)
})

it('waits for native playback confirmation and uses the selected output only once',async()=>{
  vi.useFakeTimers()
  vi.stubGlobal('window',globalThis)
  const play=vi.fn()
  vi.stubGlobal('Audio',class {play=play;getAttribute(){return ''};setAttribute(){} })
  const trace=vi.fn()
  const voiceStatus=vi.fn().mockResolvedValueOnce({state:'delivering',route:''})
    .mockResolvedValueOnce({state:'playing',route:'bluetooth'}).mockResolvedValue({state:'ended',route:'bluetooth'})
  const gw={voiceReply:async()=>({url:'https://private.test/media',ticket:'sample',native:true}),voiceStatus,cancelVoiceReply:vi.fn()}
  const speech=createGPTSpeech(()=>gw as unknown as Gateway,trace,()=>true)
  const result=speech.speak('Reading speed set.',new AbortController().signal)
  await vi.advanceTimersByTimeAsync(1600)
  expect(await result).toBe(true)
  expect(play).not.toHaveBeenCalled()
  expect(trace).toHaveBeenCalledWith('realtime.media-ended',{route:'bluetooth',accepted:true})
})
