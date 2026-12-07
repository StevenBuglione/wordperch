import assert from 'node:assert/strict'
import { chromium } from 'playwright-core'
import { readFileSync } from 'node:fs'

const [url, key] = JSON.parse(readFileSync(0, 'utf8'))
const browser = await chromium.launch({executablePath: process.env.CHROME_BIN || undefined})
try {
  const page = await browser.newPage()
  await page.goto(url)
  await page.getByLabel('Kavita Auth Key').fill(key)
  await page.getByRole('button', {name: 'Sign in', exact: true}).click()
  await page.getByText('Bob Private', {exact: true}).waitFor()
  await page.getByText('Night Crossing', {exact: true}).waitFor()
  assert.equal(await page.getByText('Alice Private', {exact: true}).count(), 0)
  await page.getByLabel('Search books').fill('Crossing')
  await page.getByRole('button', {name: 'Search', exact: true}).click()
  await page.getByText('Night Crossing', {exact: true}).waitFor()
  await page.getByText('Night Crossing', {exact: true}).click()
  await page.getByText('A📖 red bird', {exact: false}).waitFor()
  await page.getByRole('button', {name: 'Next section'}).click()
  await page.getByText('COPPER-MARKER', {exact: false}).waitFor()
  await page.getByRole('button', {name: 'Back to library'}).click()
  await page.getByRole('button', {name: 'Sign out'}).click()
  await page.getByLabel('Kavita Auth Key').waitFor()
  await page.reload()
  await page.getByLabel('Kavita Auth Key').waitFor()
  assert.equal(await page.getByText('Night Crossing', {exact: true}).count(), 0)
} finally {
  await browser.close()
}
console.log('Browser sign-in, scoped search, EPUB reading and sign-out passed.')
