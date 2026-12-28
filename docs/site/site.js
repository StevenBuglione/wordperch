const select = s => document.querySelector(s)
const modes = document.querySelectorAll('.modes button')
for (const mode of modes) mode.onclick = () => {
  for (const button of modes) button.setAttribute('aria-pressed', String(button === mode))
  select('#mode-copy').textContent = {
    Page: 'Set the type, spacing and color. Turn a page, highlight a line, or jump back to a bookmark.',
    Focus: 'See one word at a time. Set the pace, tap to pause, and swipe back to reread a line.',
    Listen: 'Hear a chapter in your device’s voice. Pause, skip ahead, or return to the page at the same word.'
  }[mode.textContent]
  select('#preview').src = mode.textContent.toLowerCase() + '.png'
  select('#preview').alt = mode.textContent + ' mode showing The River Gate'
}
const search = select('#filter')
if (search) search.oninput = () => {
  const entries = [...document.querySelectorAll('aside a')]
  for (const entry of entries) entry.hidden = !entry.textContent.toLowerCase().includes(search.value.trim().toLowerCase())
  select('#empty').hidden = entries.some(entry => !entry.hidden)
}
const movie = select('dialog')
if (movie) {
  select('#watch').onclick = () => { movie.showModal(); select('video').play() }
  select('#close').onclick = () => movie.close()
  movie.onclose = () => select('video').pause()
}
const lookup = select('#lookup')
if (lookup) {
  const matches = select('#matches')
  let index
  if (location.hash === '#lookup') lookup.focus()
  lookup.oninput = async () => {
    const term = lookup.value.trim().toLowerCase()
    matches.replaceChildren()
    select('#contents').hidden = Boolean(term)
    if (!term) return
    index ??= fetch('search.json').then(r => r.json())
    try {
      const data = await index
      if (lookup.value.trim().toLowerCase() !== term) return
      const results = []
      for (const [title,heading,link,body] of data) {
        const name = (title + ' ' + heading).toLowerCase()
        const offset = body.toLowerCase().indexOf(term)
        if (name.includes(term) || offset >= 0) results.push({title,heading,link,body,offset,rank:heading.toLowerCase().includes(term)?0:name.includes(term)?1:2})
      }
      matches.textContent = results.length ? results.length + ' matching sections' : 'No matching sections'
      const more = document.createElement('button')
      more.textContent = 'Show more'
      const remaining = results.sort((a,b) => a.rank-b.rank)
      more.onclick = () => {
        more.remove()
        for (const r of remaining.splice(0,20)) {
          const item = document.createElement('a')
          item.href = r.link
          item.textContent = r.title === r.heading ? r.title : r.title + ' › ' + r.heading
          const excerpt = document.createElement('small')
          excerpt.textContent = r.body.slice(Math.max(0,r.offset-60),Math.max(0,r.offset-60)+185)
          item.append(excerpt)
          matches.append(item)
        }
        if (remaining.length) matches.append(more)
      }
      more.click()
    } catch {
      matches.textContent = 'Search is unavailable. Browse the sections below.'
      select('#contents').hidden = false
    }
  }
}
