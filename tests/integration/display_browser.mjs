import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { chromium } from 'playwright-core'

const [url, readerCookie, otherCookie] = JSON.parse(readFileSync(0, 'utf8'))
const readerUrl = new URL(url)
const displayUrl = new URL('?display=1', readerUrl)
const api = new URL('../api/v2/', readerUrl)
const cookies = value => ({
  name: value.split('=')[0], value: value.slice(value.indexOf('=') + 1),
  url: readerUrl.origin, httpOnly: true,
})
const displayState = new URL('display', api).href
const browser = await chromium.launch({executablePath: process.env.CHROME_BIN})
try {
  const phone = await browser.newContext()
  const tv = await browser.newContext()
  const other = await browser.newContext()
  await phone.addCookies([cookies(readerCookie)])
  await other.addCookies([cookies(otherCookie)])
  const phonePage = await phone.newPage()
  const tvPage = await tv.newPage()
  phonePage.setDefaultTimeout(8000)
  tvPage.setDefaultTimeout(8000)
  await Promise.all([phonePage.goto(readerUrl.href), tvPage.goto(displayUrl.href)])
  await tvPage.getByRole('button', {name: 'Start pairing'}).press('Enter')
  const codeText = tvPage.locator('[data-pairing-code]')
  await codeText.waitFor()
  const code = await codeText.textContent()
  assert.match(code, /^[23456789BCDFGHJKMNPQRSTVWXYZ]{8}$/)
  assert.equal((await tv.request.get(displayState)).status(), 401)
  assert.equal((await tv.request.get(new URL('books', api).href)).status(), 401)

  await phonePage.getByRole('button', {name: 'Pair a display'}).click()
  await phonePage.getByLabel('Code from the TV').fill(code)
  await phonePage.getByRole('button', {name: 'Review code'}).click()
  await phonePage.getByText('Allow WordPerch TV to connect as a display?', {exact: true}).waitFor()
  await phonePage.getByRole('button', {name: 'Approve display'}).click()
  await tvPage.getByRole('heading', {name: 'Display connected'}).waitFor({timeout: 12000})

  const profile = await tv.request.get(displayState)
  assert.equal(profile.status(), 200)
  const device = await profile.json()
  assert.equal(device.name, 'WordPerch TV')
  assert.equal((await tv.cookies()).find(item => item.name === 'wordperch-display')?.httpOnly, true)
  assert.equal((await tv.request.get(new URL('books', api).href)).status(), 401)
  assert.equal((await tv.request.get(new URL('devices', api).href)).status(), 401)
  assert.deepEqual(await (await other.request.get(new URL('devices', api).href)).json(), [])
  const wrongOwner = await other.request.delete(new URL(`devices/${device.id}`, api).href, {
    headers: {Origin: readerUrl.origin},
  })
  assert.equal(wrongOwner.status(), 404)
  await tvPage.reload()
  await tvPage.getByRole('heading', {name: 'Display connected'}).waitFor()

  const reading = new URL('display/reading', api).href
  assert.equal((await tv.request.get(reading)).status(), 204)
  await phonePage.getByLabel('Search books').fill('Harbor')
  await phonePage.getByRole('button', {name: 'Search', exact: true}).click()
  const shelf = phonePage.getByRole('list', {name: 'Books'})
  await shelf.getByText('The Glass Harbor', {exact: true}).waitFor()
  const matching = shelf.getByText('Alice Private', {exact: true})
  if (!await matching.count()) await phonePage.getByRole('button', {name: 'Next page'}).click()
  await matching.click({timeout: 8000})
  await phonePage.getByRole('heading', {name: 'The Glass Harbor', exact: true}).waitFor()
  await phonePage.getByText('Other Fixture Author', {exact: true}).waitFor()
  await phonePage.getByRole('button', {name: 'Show current word on TV'}).click()
  await phonePage.getByRole('button', {name: 'Show on WordPerch TV'}).click()
  await tvPage.locator('[data-display-word]').waitFor()
  assert.equal(await tvPage.locator('[data-display-word]').textContent(), 'A📖')
  const shared = await tv.request.get(reading)
  assert.equal((await shared.json()).revision, 1)
  await phonePage.getByRole('button', {name: 'Next section'}).click()
  await phonePage.getByText('Section 3 of 3', {exact: true}).waitFor()
  const nextWord = (await phonePage.locator('[data-reader-offset]').first().textContent()).trim().split(/\s/)[0]
  const updating = phonePage.waitForResponse(response => response.request().method() === 'PUT' && response.url().endsWith('/display'))
  await phonePage.getByRole('button', {name: 'Update TV position'}).click()
  const updated = await updating
  assert.equal(updated.status(), 200, await updated.text())
  assert.equal((await updated.json()).revision, 2)
  assert.equal(updated.request().postDataJSON().href, 'chapter-3.xhtml')
  await tvPage.waitForFunction(word => document.querySelector('[data-display-word]')?.textContent === word, nextWord)
  assert.equal((await (await tv.request.get(reading)).json()).revision, 2)
  assert.equal((await other.request.get(reading)).status(), 401)
  await phonePage.getByRole('button', {name: 'Back to library'}).click()
  if (await phonePage.getByRole('button', {name: 'Pair a display'}).isVisible())
    await phonePage.getByRole('button', {name: 'Pair a display'}).click()
  await phonePage.getByRole('button', {name: 'Refresh paired displays'}).click()
  await phonePage.getByRole('button', {name: 'Revoke WordPerch TV'}).click()
  await tvPage.getByText('This display was disconnected. Pair again to continue.', {exact: true}).waitFor({timeout: 12000})
  assert.equal((await tv.request.get(displayState)).status(), 401)
  assert.equal((await tv.request.get(reading)).status(), 401)
  assert.equal(await tvPage.locator('[data-display-word]').count(), 0)
  console.log('Browser display pairing, private scope, persistence and cross-reader revocation denial passed.')
} finally {
  await browser.close()
}
