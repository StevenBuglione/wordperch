export type HeadsetView = {title:string; choices:string[]; selected:number; description?:string}

function comparable(value: string) {
  return value.normalize('NFKD').toLocaleLowerCase().replace(/\p{M}/gu,'')
    .replace(/[^\p{L}\p{N}]+/gu,' ').trim()
}

export function choiceIndex(choices: string[], requested: string, selected = 0) {
  const spoken = comparable(requested).replace(/^the /,'')
  const sections: Record<string,string> = {authors:'by author',titles:'by title',genres:'by genre',downloads:'downloaded'}
  const query = sections[spoken] ?? spoken
  if (!query || /^(?:selected|highlighted|current)(?: one| item| option)?$/.test(query))
    return choices[selected] === undefined ? undefined : selected
  const labels = choices.map(comparable)
  const exact = labels.map((label,index) => label === query ? index : -1).filter(index => index >= 0)
  if (exact.length) return exact.length === 1 ? exact[0] : undefined
  const position = query.match(/^(?:(?:option|choice|answer|item|number) )?(\d+|first|second|third|fourth|fifth|sixth|seventh|eighth|ninth|tenth|one|two|three|four|five|six|seven|eight|nine|ten|[a-d])(?: one| option)?$/)
  if (position) {
    const ordinals = 'first second third fourth fifth sixth seventh eighth ninth tenth'.split(' ')
    const numbers = 'one two three four five six seven eight nine ten'.split(' ')
    const value = position[1]
    const index = /^\d+$/.test(value) ? Number(value)-1 : /^[a-d]$/.test(value) ? 'abcd'.indexOf(value) : Math.max(ordinals.indexOf(value),numbers.indexOf(value))
    if (choices[index] !== undefined) return index
  }
  const matches = labels.map((label,index) => query.length > 2 && label.includes(query) ? index : -1).filter(index => index >= 0)
  return matches.length === 1 ? matches[0] : undefined
}

export function visibleChoices(view: HeadsetView) {
  const start = Math.floor(view.selected / 4) * 4
  return view.choices.slice(start,start + 4)
}
