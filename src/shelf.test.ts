import { expect, it } from 'vitest'
import { bookFromInput } from './library'
import { shelfItems, viewShelf } from './shelf'

const source = 'https://example.test/wordperch'
const catalog = [
  {id: '1', title: 'The Quiet Coast', author: 'Fóster, Robin', cover: true},
  {id: '2', title: 'The Quiet Coast', author: 'Casey Shore', cover: false},
]
const input = {title: 'The Quiet Coast', author: 'Robin Foster', originalFilename: 'coast.epub', text: 'the tide rose'}

it('uses a saved copy for a matching catalog book before downloading it', () => {
  const saved = bookFromInput('saved', input)
  const items = shelfItems(catalog, [saved], source)

  expect(items).toHaveLength(2)
  expect(viewShelf(items, 'downloaded', 'title')).toMatchObject([{entry: catalog[0], book: {id: 'saved'}}])
})

it('shows one copy across saved sources and uses its most recent reading position', () => {
  const saved = {...bookFromInput('saved', input), lastOpenedAt: 20}
  const old = {...bookFromInput('old', {...input, text: 'different file text', kavitaId: '42', source: source + '/old'}), lastOpenedAt: 10}
  const current = bookFromInput('current', {...input, title: 'The Quiet Coast - The Quiet Coast', kavitaId: '1', source})

  expect(shelfItems(catalog.slice(0, 1), [saved, old, current], source)).toMatchObject([{entry: catalog[0], book: {id: 'saved'}}])
  expect(shelfItems(catalog.slice(0, 1), [old, current], source)).toHaveLength(1)
})

it('matches a title without author metadata only when its named author is unambiguous', () => {
  const saved = bookFromInput('saved', {...input, author: ''})
  expect(shelfItems(catalog.slice(0, 1), [saved], source)).toHaveLength(1)
  expect(shelfItems(catalog, [saved], source)).toHaveLength(3)
})
