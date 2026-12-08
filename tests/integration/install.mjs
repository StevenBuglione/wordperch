import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash, randomBytes } from 'node:crypto'
import http from 'node:http'
import https from 'node:https'
import { accessSync, constants, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import net from 'node:net'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { chromium } from 'playwright-core'

const flags = process.argv.slice(2)
assert.equal(flags.length, 4, 'Use --library external|managed --ingress loopback|private-https')
const [libraryFlag, library, ingressFlag, ingress] = flags
assert.equal(libraryFlag, '--library')
assert.ok(['external', 'managed'].includes(library))
assert.equal(ingressFlag, '--ingress')
assert.ok(['loopback', 'private-https'].includes(ingress), 'A second enrolled device is required for tailnet evidence.')

const project = 'wpfixture-' + randomBytes(6).toString('hex')
const directory = mkdtempSync(join(tmpdir(), 'wordperch-compose-'))
const bundle = process.env.WORDPERCH_TEST_BUNDLE_DIR
const composeFile = bundle ? resolve(bundle, 'compose.yaml') : 'compose.yaml'
const bundledImage = bundle ? JSON.parse(readFileSync(resolve(bundle, 'manifest.json'), 'utf8')).image : undefined
const externalStock = library === 'external' && process.env.WORDPERCH_TEST_EXTERNAL_STOCK === '1'
const testReading = library === 'managed' || externalStock
const restoreManaged = process.env.WORDPERCH_TEST_MANAGED_RESTORE === '1'
assert.ok(!restoreManaged || library === 'managed')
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
const privateHttps = ingress === 'private-https'
const httpsPort = privateHttps ? await availablePort() : undefined
const loopback = `http://127.0.0.1:${port}`
const origin = privateHttps ? `https://127.0.0.1:${httpsPort}` : loopback
const base = library === 'managed' ? '/private' : ''
const composeEnv = {
  ...process.env,
  WORDPERCH_IMAGE: bundledImage ?? 'wordperch:v2-development',
  WORDPERCH_HOST_PORT: String(port),
  KAVITA_HOST_PORT: String(kavitaPort),
  WORDPERCH_PUBLIC_ORIGIN: privateHttps ? origin : '',
  WORDPERCH_BASE_PATH: base,
  WORDPERCH_ALLOW_PRIVATE_HTTP: testReading ? 'true' : 'false',
  WORDPERCH_KAVITA_URL: '',
  KAVITA_BOOKS: join(directory, 'books/library'),
}

let restoreVolume
let restoreOverlay
function compose(...args) {
  const profile = library === 'managed' ? ['--profile', 'kavita'] : []
  const overlay = restoreOverlay ? ['-f', restoreOverlay] : []
  const result = spawnSync('docker', ['compose', '-f', composeFile, ...overlay, '-p', project, ...profile, ...args],
    {env: composeEnv, encoding: 'utf8', timeout: 180_000})
  if (result.status !== 0) throw new Error(`Compose ${args[0]} failed: ${result.error ?? result.stderr}`)
  return result.stdout.trim()
}

function docker(...args) {
  const result = spawnSync('docker', args, {encoding: 'utf8', timeout: 90_000})
  if (result.status !== 0) throw new Error(`Docker ${args[0]} failed: ${result.error ?? result.stderr}`)
  return result.stdout.trim()
}

async function restoreManagedLibrary() {
  const startedAt = performance.now()
  const running = compose('ps', '-q', 'kavita')
  const [original] = JSON.parse(docker('inspect', running))
  const originalVolume = original.Mounts.find(mount => mount.Destination === '/kavita/config').Name
  assert.equal(originalVolume, project + '_kavita-config')
  compose('stop', 'kavita')
  const snapshot = '--mount=type=bind,src=' + directory + ',dst=/backup'
  const image = original.Image
  function archive(volume, mode, action) {
    docker('run', '--rm', '--pull', 'never', '--user', '0', '--entrypoint', '/bin/sh',
      '--mount=type=volume,src=' + volume + ',dst=/saved' + mode,
      snapshot, image, '-eu', '-c', action)
  }
  archive(originalVolume, ',readonly', 'tar -C /saved -cpf /backup/kavita-config.tar .')
  const file = join(directory, 'kavita-config.tar')
  const sha256 = createHash('sha256').update(readFileSync(file)).digest('hex')
  restoreVolume = docker('volume', 'create', project + '-restored-kavita')
  archive(restoreVolume, '', 'tar -C /saved -xpf /backup/kavita-config.tar')
  restoreOverlay = join(directory, 'restore.json')
  writeFileSync(restoreOverlay, JSON.stringify({
    services: {kavita: {volumes: ['restored-kavita:/kavita/config']}},
    volumes: {'restored-kavita': {name: restoreVolume, external: true}},
  }))
  compose('up', '--no-build', '--pull', 'never', '-d', 'kavita')
  const [restored] = JSON.parse(docker('inspect', compose('ps', '-q', 'kavita')))
  assert.equal(restored.Mounts.find(mount => mount.Destination === '/kavita/config').Name, restoreVolume)
  assert.equal(restored.Image, image)
  await waitForKavita()
  return {sha256, restoreMillis: Math.round(performance.now() - startedAt)}
}

async function waitForKavita() {
  const deadline = Date.now() + 30_000
  while (true) {
    const response = await fetch(`http://127.0.0.1:${kavitaPort}/`).catch(() => null)
    if (response?.ok) return
    assert.ok(Date.now() < deadline, 'Stock Kavita did not start')
    await new Promise(resolve => setTimeout(resolve, 250))
  }
}

let browser
let started = false
let externalContainer
let ingressServer
let proxyCertificate

async function webRequest(path, options = {}) {
  if (!privateHttps) return fetch(origin + path, options)
  return new Promise((resolve, reject) => {
    const request = https.request(origin + path, {ca: proxyCertificate, ...options}, response => {
      response.resume()
      response.on('end', () => resolve({status: response.statusCode, headers: response.headers}))
    })
    request.on('error', reject)
    request.end(options.body)
  })
}

try {
  if (privateHttps) {
    const key = join(directory, 'proxy.key')
    const certificate = join(directory, 'proxy.pem')
    const generated = spawnSync(process.env.OPENSSL_BIN ?? 'openssl', ['req', '-x509', '-newkey', 'rsa:2048',
      '-nodes', '-days', '1', '-subj', '/CN=127.0.0.1', '-addext', 'subjectAltName=IP:127.0.0.1', '-keyout', key, '-out', certificate],
    {encoding: 'utf8', timeout: 15_000})
    assert.equal(generated.status, 0, generated.error?.message ?? generated.stderr)
    proxyCertificate = readFileSync(certificate)
    ingressServer = https.createServer({key: readFileSync(key), cert: proxyCertificate}, (req, res) => {
      const upstream = http.request(loopback + req.url, {method: req.method, headers: req.headers}, response => {
        res.writeHead(response.statusCode, response.headers)
        response.pipe(res)
      })
      upstream.on('error', () => { res.writeHead(502); res.end() })
      req.pipe(upstream)
    })
    await new Promise((resolve, reject) => {
      ingressServer.once('error', reject)
      ingressServer.listen(httpsPort, '127.0.0.1', resolve)
    })
  }
  if (testReading) {
    const fixture = spawnSync('python3', ['fixtures/v2/generate.py', join(directory, 'books')], {encoding: 'utf8'})
    assert.equal(fixture.status, 0, fixture.stderr)
  }
  compose('config', '--quiet')
  started = true
  try {
    compose('up', '--no-build', ...(bundle ? ['--pull', 'never'] : []), '-d', '--wait', '--wait-timeout', '80')
  } catch (error) {
    console.error(compose('logs', '--no-color', '--tail=25', 'wordperch'))
    throw error
  }
  assert.equal(compose('exec', '-T', 'wordperch', 'id', '-u'), '10001')
  assert.deepEqual(await (await fetch(loopback + '/health/ready')).json(), {status: 'ok'})
  if (externalStock) {
    const pin = JSON.parse(readFileSync('fixtures/v2/kavita-image.json', 'utf8'))
    const image = `${pin.repository}@${pin.indexDigest}`
    externalContainer = docker('run', '--pull', 'never', '-d', '--name', `${project}-external-kavita`,
      '--network', `${project}_default`, '-p', `127.0.0.1:${kavitaPort}:5000`, '--tmpfs', '/kavita/config:rw',
      '--mount', `type=bind,source=${join(directory, 'books/library')},target=/books,readonly`, image)
  }
  if (testReading) await waitForKavita()

  const code = compose('exec', '-T', 'wordperch', 'wordperch', 'admin', 'claim')
  assert.match(code, /^[A-Za-z0-9_-]{43}$/)
  const claim = () => webRequest(base + '/api/v2/setup/claim', {
    method: 'POST', headers: {Origin: origin, 'Content-Type': 'application/json'},
    body: JSON.stringify({name: 'Fixture Owner', code}),
  })
  const race = await Promise.all([claim(), claim()])
  assert.deepEqual(race.map(response => response.status).sort(), [201, 409])
  if (privateHttps) assert.match(race.find(response => response.status === 201).headers['set-cookie'][0], /;\s*Secure/i)

  browser = await chromium.launch({executablePath})
  const page = await browser.newPage({ignoreHTTPSErrors: privateHttps})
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
    const ready = await fetch(loopback + '/health/ready').catch(() => null)
    if (ready?.ok) break
    assert.ok(Date.now() < deadline, 'WordPerch did not return after restart')
    await new Promise(resolve => setTimeout(resolve, 250))
  }
  await page.reload()
  await page.getByText('Signed in as Fixture Owner, the instance owner.').waitFor()
  assert.equal((await webRequest(base + '/api/v2/me')).status, 401)
  console.log(`Compose ${library}, ${ingress}: healthy boot, first-claim race, browser recovery and owner after restart passed.`)
  if (testReading) {
    const seed = spawnSync('python3', ['tests/integration/seed_managed_kavita.py', String(kavitaPort)],
      {encoding: 'utf8', timeout: 120_000})
    assert.equal(seed.status, 0, seed.error?.message ?? seed.stderr)
    const readers = JSON.parse(seed.stdout)
    assert.equal(compose('exec', '-T', 'wordperch', 'wordperch', 'admin', 'init-key'), '')
    await page.getByLabel('Kavita server URL').fill(externalStock ? `http://${project}-external-kavita:5000` : 'http://kavita:5000')
    await page.getByLabel('Verification Auth Key').fill(readers.alice)
    await page.getByRole('button', {name: 'Verify and connect'}).click()
    await page.getByText('Connected to Kavita', {exact: false}).waitFor()
    async function openBook(reader, invitation) {
      const client = await browser.newPage({ignoreHTTPSErrors: privateHttps})
      await client.goto(origin + base + '/reader/')
      await client.getByLabel('Kavita Auth Key').fill(readers[reader])
      if (invitation) {
        await client.getByRole('button', {name: 'Use an invitation'}).click()
        await client.getByLabel('Reader invitation code').fill(invitation)
      }
      await client.getByRole('button', {name: 'Sign in', exact: true}).click()
      await client.getByText(`Signed in as ${reader}`, {exact: true}).waitFor()
      await client.getByText(reader === 'alice' ? 'Alice Private' : 'Bob Private', {exact: true}).waitFor()
      assert.equal(await client.getByText(reader === 'alice' ? 'Bob Private' : 'Alice Private', {exact: true}).count(), 0)
      await client.getByText(reader === 'alice' ? 'Alice Private' : 'Bob Private', {exact: true}).click()
      await client.getByText('A📖 red bird', {exact: false}).waitFor()
      return client
    }
    for (const reader of ['alice', 'bob']) {
      await page.getByLabel('Exact Kavita username').fill(reader)
      const issuing = page.waitForResponse(response => response.url().endsWith('/admin/reader-invitations'))
      await page.getByRole('button', {name: 'Create invitation'}).click()
      const result = await issuing
      assert.equal(result.status(), 201)
      const invitation = (await result.json()).code
      await page.getByLabel('New invitation code').waitFor()
      const client = await openBook(reader, invitation)
      const download = client.waitForEvent('download')
      await client.getByRole('link', {name: 'Download EPUB file'}).click()
      assert.equal((await download).suggestedFilename(), 'book.epub')
      await client.getByRole('button', {name: 'Save reading position'}).click()
      await client.getByText('Reading position saved.', {exact: true}).waitFor()
      await client.close()
    }
    console.log(`Compose ${library}: two stock Kavita readers with disjoint libraries opened their own EPUBs and saved a position.`)
    if (restoreManaged) {
      const receipt = await restoreManagedLibrary()
      for (const reader of ['alice', 'bob']) {
        const fresh = await openBook(reader)
        await fresh.getByRole('button', {name: 'Resume saved position'}).waitFor()
        await fresh.close()
      }
      console.log('Managed Kavita restored to a fresh configuration volume. Fresh browser clients retained separate libraries and bookmarks.', receipt)
    }
  }
} finally {
  await browser?.close()
  if (ingressServer) await new Promise(resolve => ingressServer.close(resolve))
  try {
    try {
      if (externalContainer) docker('container', 'rm', '-f', externalContainer)
    } finally {
      if (started) {
        const overlay = restoreOverlay
        try {
          compose('down', '--volumes', '--remove-orphans')
        } finally {
          restoreOverlay = undefined
          if (overlay) compose('down', '--volumes', '--remove-orphans')
          if (restoreVolume) docker('volume', 'rm', restoreVolume)
        }
      }
    }
  } finally {
    rmSync(directory, {recursive: true, force: true})
  }
}
