import assert from 'node:assert/strict'
import { chromium } from 'playwright-core'
import { readFileSync, writeFileSync, existsSync } from 'node:fs'
import { createHash } from 'node:crypto'

const [url, key, stopFile, setup, compete, expire, revokeFile, browseOnly] = JSON.parse(readFileSync(0, 'utf8'))
const browser = await chromium.launch({executablePath: process.env.CHROME_BIN || undefined})

async function signIn(page) {
  await page.getByLabel('Kavita Auth Key').fill(key)
  await page.getByRole('button', {name: 'Sign in', exact: true}).click()
  await page.getByLabel('Search books').waitFor()
}

async function openCrossing(page) {
  await page.getByLabel('Search books').fill('Crossing')
  await page.getByRole('button', {name: 'Search', exact: true}).click()
  await page.getByText('Night Crossing', {exact: true}).click()
  await page.getByRole('heading', {name: 'Night Crossing', exact: true}).waitFor()
}

async function mark(page, word) {
  await page.locator('[data-reader-offset]').filter({hasText: word}).evaluate((node, word) => {
    const text = node.firstChild
    const start = text.textContent.indexOf(word)
    const range = document.createRange()
    range.setStart(text, start)
    range.setEnd(text, start + word.length)
    window.getSelection().removeAllRanges()
    window.getSelection().addRange(range)
  }, word)
  await page.getByRole('button', {name: 'Mark selected word'}).click()
  await page.getByText('Selected position. Save it to resume here.', {exact: true}).waitFor()
}

async function exercise() {
  const page = await browser.newPage()
  if (expire) await page.clock.install()
  await page.goto(url)
  if (setup) {
    await page.getByLabel(setup.recovery ? 'Owner name' : 'Your name').fill('Independent owner')
    await page.getByLabel(setup.recovery ? 'Recovery code' : 'Claim code').fill(setup.code)
    await page.getByRole('button', {name: setup.recovery ? 'Recover owner access' : 'Claim server'}).click()
    await page.getByLabel('Kavita server URL').fill(setup.origin)
    await page.getByLabel('Verification Auth Key').fill(setup.key)
    const connecting = page.waitForResponse(response => response.url().endsWith('/admin/library') && response.request().method() === 'POST')
    await page.getByRole('button', {name: 'Verify and connect'}).click()
    const connected = await connecting
    assert.equal(connected.status(), 200, await connected.text())
    await page.getByText('Connected to Kavita', {exact: false}).waitFor()
    await page.getByLabel('Exact Kavita username').fill('alice')
    await page.getByRole('button', {name: 'Create invitation'}).click()
    await page.getByLabel('New invitation code').waitFor()
    const code = await page.getByLabel('New invitation code').inputValue()
    assert.match(code, /^[A-Za-z0-9_-]{43}$/)
    await page.getByRole('button', {name: 'Use an invitation'}).click()
    await page.getByLabel('Reader invitation code').fill(code)
  }
  await signIn(page)
  if (setup) {
    await page.getByText('Signed in as alice', {exact: true}).waitFor()
    console.log('Browser owner claim, Kavita setup, reader invitation and redemption passed.')
    return
  }
  if (browseOnly) {
    await page.getByText('This Kavita account can browse.', {exact: false}).waitFor()
    await page.getByText('The Glass Harbor', {exact: true}).waitFor()
    const row = page.getByRole('list', {name: 'Books'})
    assert.equal(await row.getByRole('button', {name: /The Glass Harbor/}).count(), 0)
    console.log('A browse-only reader can see the authorized title and why opening it requires a download grant.')
    return
  }
  const marker = revokeFile ? 'MINT-REVEAL' : 'COPPER-MARKER'
  assert.equal(await page.getByText('Alice Private', {exact: true}).count(), 0)
  await openCrossing(page)
  await page.getByText('A📖 red bird', {exact: false}).waitFor()
  const originalLink = page.getByRole('link', {name: 'Download EPUB file'})
  const content = new URL(await originalLink.getAttribute('href'))
  const manifest = await page.request.get(new URL('manifest', content).href)
  assert.equal(manifest.status(), 200)
  const downloading = page.waitForEvent('download')
  await originalLink.click()
  const download = await downloading
  assert.equal(download.suggestedFilename(), 'book.epub')
  const downloadedFile = readFileSync(await download.path())
  assert.equal(createHash('sha256').update(downloadedFile).digest('hex'), (await manifest.json()).sourceSha256)
  const readRanges = new URL('read-ranges?href=chapter-1.xhtml', content).href
  const coverage = async () => {
    const response = await page.request.get(readRanges)
    assert.equal(response.status(), 200)
    return (await response.json()).ranges
  }
  const initialCoverage = await coverage()
  await page.getByRole('button', {name: 'Speed reader'}).click()
  await page.getByLabel('Words per minute').fill('100')
  await page.getByRole('button', {name: 'Set speed'}).click()
  const speedWord = page.locator('[data-speed-word]')
  assert.equal(await speedWord.textContent(), 'A📖')
  await page.getByRole('button', {name: 'Play'}).click()
  await page.waitForFunction(() => document.querySelector('[data-speed-word]')?.textContent === 'red')
  await page.getByRole('button', {name: 'Pause'}).click()
  assert.equal(await speedWord.locator('strong').textContent(), 'e')
  await page.getByText('Reading position saved.', {exact: true}).waitFor()
  assert.deepEqual(await coverage(), [{href: 'chapter-1.xhtml', start: 0, end: 4}])
  assert.ok(initialCoverage.length === 0 || initialCoverage[0].end === 4)
  await page.getByRole('button', {name: 'Back to page'}).click()
  await page.getByText('red bird', {exact: true}).waitFor()
  await page.reload()
  await openCrossing(page)
  await page.getByText('red bird', {exact: true}).waitFor()
  await page.getByRole('button', {name: 'Speed reader'}).click()
  assert.equal(await page.getByLabel('Words per minute').inputValue(), '100')
  await page.getByRole('button', {name: 'Back to page'}).click()
  await page.getByRole('button', {name: 'Next section'}).click()
  await page.getByText(marker, {exact: false}).waitFor()
  await mark(page, marker)
  await page.getByRole('button', {name: 'Save reading position'}).click()
  await page.getByText('Reading position saved.', {exact: true}).waitFor()
  await page.reload()
  await openCrossing(page)
  await page.getByText(marker + '.', {exact: true}).waitFor()
  assert.deepEqual(await coverage(), [{href: 'chapter-1.xhtml', start: 0, end: 4}])
  const later = await page.request.get(new URL('read-ranges?href=chapter-3.xhtml', content).href)
  assert.equal(later.status(), 200)
  assert.deepEqual((await later.json()).ranges, [])
  await page.getByRole('button', {name: 'Download for offline'}).click()
  await page.getByText('Book saved for offline reading.', {exact: true}).waitFor()
  await page.waitForFunction(() => navigator.serviceWorker.controller)
  const context = page.context()
  await context.setOffline(true)
  await page.reload()
  await page.getByText('Offline library', {exact: true}).waitFor()
  await page.getByText('Night Crossing', {exact: true}).click()
  await page.getByText(marker + '.', {exact: true}).waitFor()
  await page.getByRole('button', {name: 'Previous section'}).click()
  await page.getByText('A📖 red bird', {exact: false}).waitFor()
  await page.getByRole('button', {name: 'Save reading position'}).click()
  await page.getByText('Position saved on this device. Reconnect to sync it.', {exact: true}).waitFor()
  await page.reload()
  await page.getByText('Offline library', {exact: true}).waitFor()
  await page.getByText('Night Crossing', {exact: true}).click()
  await page.getByText('A📖 red bird', {exact: false}).waitFor()
  if (expire) {
    await page.clock.fastForward(8 * 60 * 60 * 1000 + 60_000)
    await page.getByText('Offline access expired.', {exact: false}).waitFor()
    assert.equal(await page.locator('[data-reading-text]').count(), 0)
    assert.equal(await page.getByText('Night Crossing', {exact: true}).count(), 0)
    await page.reload()
    await page.getByText('Offline access expired.', {exact: false}).waitFor()
    assert.equal(await page.getByText('Night Crossing', {exact: true}).count(), 0)
    console.log('The offline lease expired with the reader open, and remained expired after reload.')
  } else {
    await page.getByRole('button', {name: 'Back to library'}).click()
  }
  if (revokeFile) {
    writeFileSync(revokeFile, 'revoke')
    for (let i = 0; i < 150 && !existsSync(revokeFile + '.ready'); i++) {
      await new Promise(resolve => setTimeout(resolve, 100))
    }
    assert.ok(existsSync(revokeFile + '.ready'), 'The upstream permission was not revoked')
    await context.setOffline(false)
    await page.getByRole('button', {name: 'Reconnect'}).click()
    await page.getByLabel('Search books').fill('Crossing')
    await page.getByRole('button', {name: 'Search', exact: true}).click()
    await page.getByText('No books found.', {exact: true}).waitFor()
    await context.setOffline(true)
    await page.reload()
    await page.getByText('No downloaded books.', {exact: true}).waitFor()
    assert.equal(await page.getByText('Night Crossing', {exact: true}).count(), 0)
    writeFileSync(revokeFile + '.restore', 'restore')
    for (let i = 0; i < 150 && !existsSync(revokeFile + '.restored'); i++) {
      await new Promise(resolve => setTimeout(resolve, 100))
    }
    assert.ok(existsSync(revokeFile + '.restored'), 'The upstream permission was not restored')
    await context.setOffline(false)
    await page.getByRole('button', {name: 'Reconnect'}).click()
    await openCrossing(page)
    await page.getByText('A📖 red bird', {exact: false}).waitFor()
    const resumed = page.locator('[data-reader-offset]').first()
    assert.equal(await resumed.getAttribute('data-reader-offset'), '0')
    console.log('The revoked download disappeared from the offline shelf, and the queued bookmark synced after access returned.')
    return
  }
  const second = compete ? await browser.newPage() : undefined
  if (second) {
    await second.goto(url)
    await signIn(second)
    await openCrossing(second)
    await second.getByRole('button', {name: 'Previous section'}).click()
    await second.getByText('A📖 red bird', {exact: false}).waitFor()
    await mark(second, 'red')
    await second.getByRole('button', {name: 'Save reading position'}).click()
    await second.getByText('Reading position saved.', {exact: true}).waitFor()
  }
  if (stopFile) {
    writeFileSync(stopFile, 'stop')
    for (let i = 0; i < 70 && !existsSync(stopFile + '.stopped'); i++) {
      await new Promise(resolve => setTimeout(resolve, 100))
    }
    assert.ok(existsSync(stopFile + '.stopped'), 'The server was not stopped')
    await context.setOffline(false)
    await page.reload()
    await page.getByText(expire ? 'Offline access expired. Reconnect to verify your library.' : 'Offline library',
      {exact: true}).waitFor()
    writeFileSync(stopFile + '.restart', 'restart')
    for (let i = 0; i < 200 && !existsSync(stopFile + '.ready'); i++) {
      await new Promise(resolve => setTimeout(resolve, 100))
    }
    assert.ok(existsSync(stopFile + '.ready'), 'The server did not recover')
  }
  await context.setOffline(false)
  await page.getByRole('button', {name: 'Reconnect'}).click()
  await openCrossing(page)
  await page.getByText('A📖 red bird', {exact: false}).waitFor()
  if (expire && !compete) {
    const pendingText = page.getByText('This position has not synced yet.', {exact: false})
    assert.equal(await pendingText.count(), 0)
    console.log('The same online account recovered its queued checkpoint after lease expiry.')
  }
  if (second) {
    await page.getByText('Another device saved a position.', {exact: false}).waitFor()
    await page.reload()
    await openCrossing(page)
    await page.getByText('Another device saved a position.', {exact: false}).waitFor()
    await page.getByRole('button', {name: 'Resume saved position'}).click()
    await page.getByText('red bird', {exact: true}).waitFor()
    assert.equal(await page.getByText('Another device saved a position.', {exact: false}).count(), 0)
    await page.getByRole('button', {name: 'Back to library'}).click()
    await openCrossing(page)
    await page.getByText('red bird', {exact: true}).waitFor()
    await second.reload()
    await openCrossing(second)
    await second.getByText('red bird', {exact: true}).waitFor()
    await second.close()
    console.log('Two independent browser sessions resolved an offline checkpoint conflict.')
  }
  assert.equal(await page.getByText('This position has not synced yet.', {exact: false}).count(), 0)
  await page.getByRole('button', {name: 'Sign out'}).click()
  await page.getByLabel('Kavita Auth Key').waitFor()
  await page.reload()
  await page.getByLabel('Kavita Auth Key').waitFor()
  assert.equal(await page.getByText('Night Crossing', {exact: true}).count(), 0)
}

try { await exercise() } finally { await browser.close() }
console.log('Browser sign-in, scoped search, EPUB reading, offline relaunch and sign-out passed.')
