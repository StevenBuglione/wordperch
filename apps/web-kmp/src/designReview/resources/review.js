// Review controls only. Compose owns every reader screen and interaction.
(() => {
  const $ = id => document.getElementById(id)
  const device = $('device'), example = $('example'), options = $('options')
  const groups = new Map()
  let tour = null
  const timeout = setTimeout(() => fail("This is taking longer than expected. You can keep waiting or reload."), 45000)
  function fail(message) {
    $('message').textContent = message
    $('retry').hidden = false
    $('splash').hidden = false
  }
  $('retry').onclick = () => location.reload()
  addEventListener('error', () => fail("The preview couldn't draw this screen. Reload to restart the example."))
  addEventListener('unhandledrejection', () => fail("The preview stopped. Reload to restart the example."))
  let blank = false
  function link() {
    const path = new URLSearchParams({ display: device.value, example: example.value })
    if (blank && !tour && example.value === 'BOOKS') path.set('blank','1')
    for (const id of ['paper','still']) path.set(id, $(id).checked ? '1' : '0')
    if (tour) {
      path.set('display', tour.base)
      path.set('tour', tour.mode)
      path.set('at', String(tour.position))
    }
    const hash = '#' + path.toString()
    if (location.hash !== hash) history.replaceState(null, '', hash)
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
    prose(write) {
      // Only intercept direct keyboard text for a focused block. IME, paste, mobile
      // dictation, selection and every other field stay with the platform input service.
      let key = ''
      window.addEventListener('keydown', e => {
        if (e.key === 'Enter' && !e.isComposing && !e.altKey && !e.ctrlKey && !e.metaKey &&
            !e.shiftKey && e.cancelable && !e.defaultPrevented && !options.open &&
            $('app').contains(e.target) && write('\n')) {
          e.preventDefault()
          e.stopImmediatePropagation()
          return
        }
        key = !e.isComposing && !e.altKey && !e.ctrlKey && !e.metaKey && e.key.length === 1 ? e.key : ''
      }, true)
      window.addEventListener('keyup', () => { key = '' }, true)
      window.addEventListener('beforeinput', e => {
        if (!key || e.isComposing || !e.cancelable || e.defaultPrevented || options.open ||
            e.inputType !== 'insertText' || e.data !== key || !$('app').contains(e.target)) return
        key = ''
        if (write(e.data)) {
          e.preventDefault()
          e.stopPropagation()
        }
      }, true)
    },
    keys(handle) {
      // Leave text composition, review controls and open dialogs with the browser.
      window.addEventListener('keydown', e => {
        if (e.isComposing || options.open || e.altKey || e.repeat || e.defaultPrevented) return
        if (e.target !== document.body && !$('app').contains(e.target)) return
        const find = e.key === '/' || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k')
        if (!find && e.key !== 'Escape') return
        if (!handle(find ? 'search' : 'back')) return
        e.preventDefault()
        e.stopPropagation()
        if (find) $('app').querySelector('[tabindex="0"]')?.focus({preventScroll: true})
      }, true)
    },
    install(change) {
      const path = new URLSearchParams(location.hash.slice(1))
      device.value = path.get('display') || 'PHONE'
      if (!device.value) device.value = 'PHONE'
      example.value = path.get('example') || 'HOME'
      if (!example.value) example.value = 'HOME'
      function open() {
        blank = false
        if (['scene-HANDOFF','scene-PAIR','scene-REMOTE'].includes(example.value)) device.value = 'TV'
        if (device.value === 'TV' && ['scene-MODELS','scene-CATALOG','scene-ADD','scene-NOTE'].includes(example.value)) device.value = 'PHONE'
        const label = example.value === 'CHATS' ? 'Play five Ask stories' : example.value === 'BOOKS' ? 'Play five Notebook stories' : 'Play all displays'
        $('play').setAttribute('aria-label', label)
        $('play').title = label
        change('frame', device.value)
        change('scene', example.value)
        link()
      }
      for (const id of ['paper','still']) {
        const box = $(id)
        if (path.has(id)) box.checked = path.get(id) === '1'
        else if (id === 'still') box.checked = matchMedia('(prefers-reduced-motion: reduce)').matches
        box.onchange = () => { change(id, String(box.checked)); link() }
        change(id, String(box.checked))
      }
      for (const entry of device.options) $('askDisplay').add(new Option(entry.text, entry.value))
      $('askDisplay').onchange = () => {
        change('askFrame', $('askDisplay').value)
        options.close()
      }
      device.onchange = () => { change('frame', device.value); link() }
      example.onchange = open
      $('back').onclick = () => change('back', '')
      $('play').onclick = () => change('tour', example.value === 'CHATS' ? 'ASK' : example.value === 'BOOKS' ? 'NOTEBOOK' : 'SHOWCASE')
      $('run').onclick = () => change('play', '')
      // Touching empty space on the Compose canvas may never hit a Compose control.
      // Pause at the viewport boundary and still deliver the original tap to the reader.
      for (const type of ['pointerdown','touchstart','wheel']) {
        $('app').addEventListener(type, () => { if (tour) change('interrupt', '') }, {capture:true, passive:true})
      }
      $('position').onpointerdown = () => change('pause', '')
      $('position').onchange = () => change('seek', $('position').value)
      $('prev').onclick = () => change('seek', String(tour.position - 1))
      $('forward').onclick = () => change('seek', String(tour.position + 1))
      $('speed').onchange = () => change('speed', $('speed').value)
      $('more').onclick = $('settings').onclick = () => {
        change('pause', '')
        $('switchAsk').hidden = !['ASK', 'NOTEBOOK'].includes(tour?.mode)
        $('askDisplay').value = tour?.base || device.value
        $('single').textContent = 'Only ' + device.selectedOptions[0].text
        $('link').hidden = true
        $('copy').textContent = 'Copy review link'
        options.showModal()
      }
      $('explore').onclick = () => { change('explore', ''); options.close() }
      document.addEventListener('visibilitychange', () => { if (document.hidden) change('pause', '') })
      for (const button of options.querySelectorAll('[data-tour]')) button.onclick = () => {
        options.close()
        change('tour', button.dataset.tour)
      }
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
        blank = action === 'blank'
        if (blank) example.value = 'BOOKS'
        if (action === 'read') example.value = 'PAGE'
        if (action === 'ideas') example.value = 'IDEAS'
        change(action, '')
        link()
      }
      open()
      if (example.value === 'BOOKS' && path.get('blank') === '1' && !path.has('tour')) {
        blank = true
        change('blank', '')
        link()
      }
      if (path.has('tour')) {
        if ([...device.options].some(item => item.value === path.get('display'))) change('frame', path.get('display'))
        change('tour', path.get('tour') + '/' + (path.get('at') || '0'))
      }
    },
    chapters(labels) {
      const menu = $('position')
      menu.replaceChildren()
      let section
      if (!labels) return
      labels.split('\n').forEach((line, i) => {
        const split = line.indexOf(' · ')
        const title = line.slice(0, split)
        if (!section || section.label !== title) {
          section = document.createElement('optgroup')
          section.label = title
          menu.append(section)
        }
        section.append(new Option((i + 1) + '. ' + line.slice(split + 3), i))
      })
      if (tour) menu.value = tour.position
    },
    tour(mode, base, frame, position, count, caption, playing, finished) {
      if (position < 0 && !tour) return
      const active = position >= 0
      tour = active ? { mode, base, position } : null
      $('tour').hidden = $('explore').hidden = !active
      $('controls').hidden = active
      if (active) {
        device.value = frame
        $('position').value = position
        $('place').textContent = (position + 1) + ' / ' + count + ' · ' + device.selectedOptions[0].text
        $('caption').textContent = finished ? 'Tour complete' : caption
        $('run').textContent = finished ? 'Replay' : playing ? 'Pause' : 'Play'
        $('meter').style.width = ((position + 1) * 100 / count) + '%'
        $('prev').disabled = position === 0
        $('forward').disabled = position === count - 1
      }
      link()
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
  const files = ['river-gate.jpg','more-jackets.jpg','audio-review.jpg','library-review.jpg']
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
