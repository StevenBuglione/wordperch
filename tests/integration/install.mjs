import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import { accessSync, constants, mkdtempSync, rmSync } from 'node:fs'
import net from 'node:net'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { chromium } from 'playwright-core'

const flags = process.argv.slice(2)
assert.equal(flags.length, 4, 'Use --library external|managed --ingress loopback')
const [libraryFlag, library, ingressFlag, ingress] = flags
assert.equal(libraryFlag, '--library')
assert.ok(['external', 'managed'].includes(library))
assert.equal(ingressFlag, '--ingress')
assert.equal(ingress, 'loopback', 'This runner verifies only loopback. A second enrolled device is required for tailnet evidence.')

const project = 'wpfixture-' + randomBytes(6).toString('hex')
const directory = mkdtempSync(join(tmpdir(), 'wordperch-compose-'))
const executablePath = [process.env.CHROME_BIN, '/run/current-system/sw/bin/chromium', '/usr/bin/chromium', '/usr/bin/google-chrome']
  .filter(Boolean).find(path => {
    try {
      accessSync(path, constants.X_OK)
      return true
    } catch {
      return false
    }
  })
assert.ok(executablePath, 'Install Chromium or set CHROME_BIN.')

function availablePort() {
  return new Promise((resolve, reject) => {
    const listener = net.createServer()
    listener.on('error', reject)
    listener.listen(0, '127.0.0.1', () => {
      const {port} = listener.address()
      listener.close(error => error ? reject(error) : resolve(port))
    })
  })
}

const port = await availablePort()
const kavitaPort = await availablePort()
const origin = `http://127.0.0.1:${port}`
const base = library === 'managed' ? '/private' : ''
const composeEnv = {
  ...process.env,
  WORDPERCH_IMAGE: 'wordperch:v2-development',
  WORDPERCH_HOST_PORT: String(port),
  KAVITA_HOST_PORT: String(kavitaPort),
  WORDPERCH_PUBLIC_ORIGIN: '',
  WORDPERCH_BASE_PATH: base,
  WORDPERCH_ALLOW_PRIVATE_HTTP: library === 'managed' ? 'true' : 'false',
  WORDPERCH_KAVITA_URL: '',
  KAVITA_BOOKS: join(directory, 'books/library'),
}

function compose(...args) {
  const profile = library === 'managed' ? ['--profile', 'kavita'] : []
  const result = spawnSync('docker', ['compose', '-f', 'compose.yaml', '-p', project, ...profile, ...args],
    {env: composeEnv, encoding: 'utf8', timeout: 180_000})
  if (result.status !== 0) throw new Error(`Compose ${args[0]} failed: ${result.error ?? result.stderr}`)
  return result.stdout.trim()
}

let browser
let started = false
try {
  if (library === 'managed') {
    const fixture = spawnSync('python3', ['fixtures/v2/generate.py', join(directory, 'books')], {encoding: 'utf8'})
    assert.equal(fixture.status, 0, fixture.stderr)
  }
  compose('config', '--quiet')
  started = true
  try {
    compose('up', '--no-build', '-d', '--wait', '--wait-timeout', '80')
  } catch (error) {
    console.error(compose('logs', '--no-color', '--tail=25', 'wordperch'))
    throw error
  }
  assert.equal(compose('exec', '-T', 'wordperch', 'id', '-u'), '10001')
  assert.deepEqual(await (await fetch(origin + '/health/ready')).json(), {status: 'ok'})
  if (library === 'managed') {
    const deadline = Date.now() + 30_000
    while (true) {
      const kavita = await fetch(`http://127.0.0.1:${kavitaPort}/`).catch(() => null)
      if (kavita?.ok) break
      assert.ok(Date.now() < deadline, 'Managed Kavita did not start')
      await new Promise(resolve => setTimeout(resolve, 250))
    }
  }

  const code = compose('exec', '-T', 'wordperch', 'wordperch', 'admin', 'claim')
  assert.match(code, /^[A-Za-z0-9_-]{43}$/)
  const claim = () => fetch(origin + base + '/api/v2/setup/claim', {
    method: 'POST', headers: {Origin: origin, 'Content-Type': 'application/json'},
    body: JSON.stringify({name: 'Fixture Owner', code}),
  })
  const race = await Promise.all([claim(), claim()])
  assert.deepEqual(race.map(response => response.status).sort(), [201, 409])

  browser = await chromium.launch({executablePath})
  const page = await browser.newPage()
  await page.goto(origin + '/wordperch/reader/')
  assert.match(page.url(), /\/reader\/$/)
  const recoveryField = page.getByRole('textbox', {name: 'Owner name'})
  await recoveryField.fill('Fixture Owner')
  const recovery = compose('exec', '-T', 'wordperch', 'wordperch', 'admin', 'recover')
  await page.getByLabel('Recovery code').fill(recovery)
  await page.getByRole('button', {name: 'Recover owner access'}).click()
  await page.getByText('Signed in as Fixture Owner, the instance owner.').waitFor()
  compose('restart', 'wordperch')
  const deadline = Date.now() + 30_000
  while (true) {
    const ready = await fetch(origin + '/health/ready').catch(() => null)
    if (ready?.ok) break
    assert.ok(Date.now() < deadline, 'WordPerch did not return after restart')
    await new Promise(resolve => setTimeout(resolve, 250))
  }
  await page.reload()
  await page.getByText('Signed in as Fixture Owner, the instance owner.').waitFor()
  assert.equal((await fetch(origin + base + '/api/v2/me')).status, 401)
  console.log(`Compose ${library}, ${ingress}: healthy boot, first-claim race, browser recovery and owner after restart passed.`)
  if (library === 'managed') {
    const seed = spawnSync('python3', ['tests/integration/seed_managed_kavita.py', String(kavitaPort)],
      {encoding: 'utf8', timeout: 120_000})
    assert.equal(seed.status, 0, seed.error?.message ?? seed.stderr)
    const readers = JSON.parse(seed.stdout)
    assert.equal(compose('exec', '-T', 'wordperch', 'wordperch', 'admin', 'init-key'), '')
    await page.getByLabel('Kavita server URL').fill('http://kavita:5000')
    await page.getByLabel('Verification Auth Key').fill(readers.alice)
    await page.getByRole('button', {name: 'Verify and connect'}).click()
    await page.getByText('Connected to Kavita', {exact: false}).waitFor()
    for (const reader of ['alice', 'bob']) {
      await page.getByLabel('Exact Kavita username').fill(reader)
      const issuing = page.waitForResponse(response => response.url().endsWith('/admin/reader-invitations'))
      await page.getByRole('button', {name: 'Create invitation'}).click()
      const result = await issuing
      assert.equal(result.status(), 201)
      const invitation = (await result.json()).code
      await page.getByLabel('New invitation code').waitFor()
      const client = await browser.newPage()
      await client.goto(origin + base + '/reader/')
      await client.getByLabel('Kavita Auth Key').fill(readers[reader])
      await client.getByRole('button', {name: 'Use an invitation'}).click()
      await client.getByLabel('Reader invitation code').fill(invitation)
      await client.getByRole('button', {name: 'Sign in', exact: true}).click()
      await client.getByText(`Signed in as ${reader}`, {exact: true}).waitFor()
      await client.getByText(reader === 'alice' ? 'Alice Private' : 'Bob Private', {exact: true}).waitFor()
      assert.equal(await client.getByText(reader === 'alice' ? 'Bob Private' : 'Alice Private', {exact: true}).count(), 0)
      await client.getByText(reader === 'alice' ? 'Alice Private' : 'Bob Private', {exact: true}).click()
      await client.getByText('A📖 red bird', {exact: false}).waitFor()
      const download = client.waitForEvent('download')
      await client.getByRole('link', {name: 'Download EPUB file'}).click()
      assert.equal((await download).suggestedFilename(), 'book.epub')
      await client.getByRole('button', {name: 'Save reading position'}).click()
      await client.getByText('Reading position saved.', {exact: true}).waitFor()
      await client.close()
    }
    console.log('Managed Compose: two stock Kavita readers with disjoint libraries opened their own EPUBs and saved a position.')
  }
} finally {
  await browser?.close()
  try {
    if (started) compose('down', '--volumes', '--remove-orphans')
  } finally {
    rmSync(directory, {recursive: true, force: true})
  }
}
