import { createKeywordSpotter } from '@sherpaw/kws'
import { dictionary } from 'cmu-pronouncing-dictionary'

const builtIn: Record<string,string> = {wordperch: 'W ER1 D P ER1 CH'}

export function pronunciation(value: string): string[] | undefined {
  const text = value.normalize('NFKD').replace(/\p{Mark}/gu,'').toLowerCase().trim()
  if (!/^[a-z][a-z '.-]{0,39}$/.test(text)) return
  const words = text.split(/[ .-]+/).filter(Boolean)
  const phones = words.map(word => builtIn[word] ?? dictionary[word])
  if (phones.some(sound => typeof sound !== 'string')) return
  return ['HH','EY1',...phones.join(' ').split(' ')]
}

export async function openWakeWord(value: string, signal: AbortSignal) {
  const tokens = pronunciation(value)
  if (!tokens) throw new Error('Enter a pronunciation using common English words.')
  const [model, metadata] = await Promise.all(['data','json'].map(ext =>
    fetch(new URL('./assets/wake-model.' + ext, document.baseURI),{signal})))
  if (!model.ok || !metadata.ok) throw new Error('Couldn’t load the wake phrase model.')
  const shortName = tokens.length <= 5
  return createKeywordSpotter({
    model: {data:await model.arrayBuffer(),metadata:await metadata.json()},
    keywords: [{label:'wake',matches:[{tokens, threshold:shortName ? 0.1 : 0.18, score:shortName ? 3 : 2}]}],
    signal, maxActivePaths:12,
  })
}
