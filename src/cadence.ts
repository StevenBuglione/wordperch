// The reader and the on-glasses pace test must use the same lock-screen clock.
export function startCadence(dwell: number, advance: () => Promise<boolean>) {
  let deadline = performance.now() + dwell
  let earliest = deadline
  let timer: number | undefined
  let active = true

  function arm() {
    const wait = Math.max(deadline, earliest) - performance.now()
    // At sub-timer intervals, yield so input and pause events still run.
    if (wait <= 2 && dwell > 2) queueMicrotask(() => void beat())
    else timer = window.setTimeout(() => void beat(), Math.max(0, wait))
  }

  async function beat() {
    if (!active) return
    const started = performance.now()
    if (started < Math.max(deadline, earliest) - 2) { arm(); return }
    if (!await advance() || !active) return
    deadline = Math.max(deadline + dwell, started - dwell)
    earliest = started + dwell / 2
    arm()
  }

  arm()
  return () => {
    active = false
    if (timer !== undefined) window.clearTimeout(timer)
  }
}
