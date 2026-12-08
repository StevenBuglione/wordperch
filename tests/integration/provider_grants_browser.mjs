import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { chromium } from 'playwright-core'

const [address, owner] = JSON.parse(readFileSync(0, 'utf8'))
const browser = await chromium.launch({executablePath: process.env.CHROME_BIN})
try {
  const page = await browser.newPage()
  page.setDefaultTimeout(7000)
  const separator = owner.indexOf('=')
  await page.context().addCookies([{
    name: owner.slice(0, separator), value: owner.slice(separator + 1), url: new URL(address).origin, httpOnly: true,
  }])
  await page.goto(address)
  await page.getByRole('heading', {name: 'Local model access'}).waitFor()
  await page.getByRole('button', {name: 'Allow access for alice', exact: true}).click()
  await page.getByRole('button', {name: 'Revoke access for alice', exact: true}).waitFor()
  assert.equal(await page.getByRole('button', {name: 'Allow access for bob', exact: true}).count(), 1)
  await page.reload()
  await page.getByRole('button', {name: 'Revoke access for alice', exact: true}).waitFor()
  const scheduling = page.getByRole('button', {name: 'Allow scheduling for alice', exact: true})
  await scheduling.click()
  await page.getByRole('button', {name: 'Revoke scheduling for alice', exact: true}).waitFor()
  await page.reload()
  await page.getByRole('button', {name: 'Revoke scheduling for alice', exact: true}).click()
  await scheduling.waitFor()
  console.log('Owner granted local model access and controlled its separate scheduling grant through browser reload.')
} finally {
  await browser.close()
}
