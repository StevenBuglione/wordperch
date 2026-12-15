// Review controls only. Compose owns every reader screen and interaction.
(() => {
  const $ = id => document.getElementById(id)
  const device = $('device'), example = $('example'), options = $('options')
  const groups = new Map()
  const timeout = setTimeout(() => fail("This is taking longer than expected. You can keep waiting or reload."), 45000)
  function fail(message) {
    $('message').textContent = message
    $('retry').hidden = false
    $('splash').hidden = false
  }
  $('retry').onclick = () => location.reload()
  addEventListener('error', () => fail("The preview couldn't draw this screen. Reload to restart the example."))
  addEventListener('unhandledrejection', () => fail("The preview stopped. Reload to restart the example."))
  function link() {
    const path = new URLSearchParams({ display: device.value, example: example.value })
    for (const id of ['paper','still','illustrated']) path.set(id, $(id).checked ? '1' : '0')
    history.replaceState(null, '', '#' + path.toString())
  }
  window.design = {
    add(group, key, title) {
      if (group === 'Display') return device.add(new Option(title, key))
      if (!groups.has(group)) {
        const section = document.createElement('optgroup')
        section.label = group
        example.append(section)
        groups.set(group, section)
      }
      groups.get(group).append(new Option(title, key))
    },
    install(change) {
      const path = new URLSearchParams(location.hash.slice(1))
      device.value = path.get('display') || 'PHONE'
      if (!device.value) device.value = 'PHONE'
      example.value = path.get('example') || 'FOCUS'
      if (!example.value) example.value = 'FOCUS'
      function open() {
        if (['scene-HANDOFF','scene-PAIR','scene-REMOTE'].includes(example.value)) device.value = 'TV'
        if (device.value === 'TV' && ['scene-MODELS','scene-CATALOG','scene-ADD','scene-NOTE'].includes(example.value)) device.value = 'PHONE'
        change('frame', device.value)
        change('scene', example.value)
        link()
      }
      for (const id of ['paper','still','illustrated']) {
        const box = $(id)
        if (path.has(id)) box.checked = path.get(id) === '1'
        else if (id === 'still') box.checked = matchMedia('(prefers-reduced-motion: reduce)').matches
        box.onchange = () => { change(id, String(box.checked)); link() }
        change(id, String(box.checked))
      }
      device.onchange = () => { change('frame', device.value); link() }
      example.onchange = open
      $('back').onclick = () => change('back', '')
      $('more').onclick = () => { $('link').hidden = true; $('copy').textContent = 'Copy review link'; options.showModal() }
      $('done').onclick = () => options.close()
      $('copy').onclick = async () => {
        try { await navigator.clipboard.writeText(location.href); $('copy').textContent = 'Link copied' }
        catch {
          // Some browsers restrict the clipboard to HTTPS. Keep the review URL selectable.
          const field = $('link')
          field.hidden = false
          field.value = location.href
          field.focus()
          field.select()
          $('copy').textContent = 'Select and copy below'
        }
      }
      $('paired').onclick = () => change('phone','')
      for (const id of ['toggle','next']) $(id).onclick = () => change(id, '')
      for (const button of options.querySelectorAll('[data-open],[data-action]')) button.onclick = () => {
        options.close()
        if (button.dataset.open) { example.value = button.dataset.open; open(); return }
        const action = button.dataset.action
        if (action === 'read') example.value = 'PAGE'
        if (action === 'ideas') example.value = 'IDEAS'
        change(action, '')
        link()
      }
      open()
    },
    status(paired, phone, step, playing) {
      $('guide').hidden = !paired && !step
      $('paired').hidden = !paired
      $('paired').textContent = phone ? 'Show TV' : 'Show phone'
      $('step').textContent = step
      $('toggle').hidden = $('next').hidden = !step
      $('toggle').textContent = playing ? 'Pause' : 'Play'
    },
    ready() { clearTimeout(timeout); $('splash').hidden = true }
  }
  const files = ['river-gate.jpg','river-gate-wide.jpg','river-gate-study.jpg','harbour.jpg','audio-review.jpg','library-review.jpg']
  window.designImages = Object.create(null)
  Promise.all(files.map(async name => {
    const response = await fetch(name)
    if (!response.ok) throw Error(name)
    const blob = await response.blob()
    window.designImages[name] = await new Promise((resolve, reject) => {
      const reader = new FileReader()
      reader.onload = () => resolve(reader.result.split(',')[1])
      reader.onerror = reject
      reader.readAsDataURL(blob)
    })
  })).then(() => {
    $('message').textContent = 'Opening the Kotlin Playground…'
    const script = document.createElement('script')
    script.src = 'wordperch.js'
    script.onerror = () => fail("Couldn’t load the Playground. Check Tailscale and reload.")
    document.body.appendChild(script)
  }).catch(() => fail("Couldn’t load the sample books. Check Tailscale and reload."))
})()
