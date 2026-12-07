export function startCadence(
  dwell: number,
  advance: () => Promise<boolean>,
  nativeWait?: (milliseconds:number)=>Promise<boolean>|undefined,
  acknowledged=false,
) {
  let deadline = performance.now() + dwell
  let earliest = deadline
  let timer: number | undefined
  let active = true
  let transferTime = 0

  function arm() {
    const wait = Math.max(deadline, earliest) - performance.now()
    const native = wait > 2 ? nativeWait?.(wait) : undefined
    if (native) {
      void native.then(ok=>{if(ok) void beat();else if(active) timer=window.setTimeout(()=>void beat(),Math.max(0,wait))},
        ()=>{if(active) timer=window.setTimeout(()=>void beat(),Math.max(0,wait))})
      return
    }
    // At sub-timer intervals, yield so input and pause events still run.
    if (wait <= 2 && dwell > 2) queueMicrotask(() => void beat())
    else timer = window.setTimeout(() => void beat(), Math.max(0, wait))
  }

  async function beat() {
    if (!active) return
    const started = performance.now()
    if (started < Math.max(deadline, earliest) - 2) { arm(); return }
    if (!await advance() || !active) return
    const delivered = performance.now()
    if (acknowledged) {
      // Estimate the next transfer while the current word is visible. Slow transfers
      // reset the clock rather than accumulating a backlog of unread words.
      transferTime = transferTime ? transferTime * .8 + (delivered-started) * .2 : delivered-started
      deadline = delivered + Math.max(0,dwell-transferTime)
      earliest = Math.max(started+dwell*.9,delivered+3)
      arm()
      return
    }
    deadline = Math.max(deadline + dwell, started - dwell)
    // A slow update can stretch a word, but never catch up by flashing the next one.
    earliest = nativeWait ? Math.max(started+dwell*.9,delivered+dwell/2) : started+dwell/2
    arm()
  }

  arm()
  return () => {
    active = false
    if (timer !== undefined) window.clearTimeout(timer)
  }
}
