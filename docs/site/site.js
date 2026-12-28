const select = s => document.querySelector(s)
const modes = document.querySelectorAll('.modes button')
for (const mode of modes) mode.onclick = () => {
  for (const button of modes) button.setAttribute('aria-pressed', String(button === mode))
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
