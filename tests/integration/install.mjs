import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { createHash, randomBytes } from 'node:crypto'
import http from 'node:http'
import https from 'node:https'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import net from 'node:net'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const flags = process.argv.slice(2)
assert.equal(flags.length, 4, 'Use --library external|managed --ingress loopback|private-https')
const [libraryFlag, library, ingressFlag, ingress] = flags
assert.equal(libraryFlag, '--library')
assert.ok(['external', 'managed'].includes(library))
assert.equal(ingressFlag, '--ingress')
assert.ok(['loopback', 'private-https'].includes(ingress), 'A second enrolled device is required for tailnet evidence.')

const project = 'wpfixture-' + randomBytes(6).toString('hex')
const directory = mkdtempSync(join(tmpdir(), 'wordperch-compose-'))
const externalStock = library === 'external' && process.env.WORDPERCH_TEST_EXTERNAL_STOCK === '1'
const testReading = library === 'managed' || externalStock
const restoreManaged = process.env.WORDPERCH_TEST_MANAGED_RESTORE === '1'
assert.ok(!restoreManaged || library === 'managed')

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
  WORDPERCH_IMAGE: process.env.WORDPERCH_IMAGE ?? 'wordperch:v2-development',
  COMPOSE_PROFILES: '',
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
  const result = spawnSync('docker', ['compose', '--env-file', '/dev/null', '-f', 'compose.yaml', ...overlay, '-p', project, ...profile, ...args],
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

let started = false
let externalContainer
let ingressServer
let proxyCertificate

async function webRequest(path, options = {}) {
  const transport = privateHttps ? https : http
  const {body, ...config} = options
  return new Promise((resolve, reject) => {
    const request = transport.request(origin + path, {agent: false, ca: proxyCertificate, ...config}, response => {
      const chunks = []
      response.on('data', chunk => chunks.push(chunk))
      response.on('error', reject)
      response.on('end', () => resolve({
        status: response.statusCode, headers: response.headers, data: Buffer.concat(chunks),
      }))
    })
    request.on('error', reject)
    request.end(body)
  })
}

async function api(path, {cookie, body, method, status = 200, headers = {}} = {}) {
  const response = await webRequest(base + '/api/v2/' + path, {
    method: method ?? (body ? 'POST' : 'GET'),
    headers: {Origin: origin, 'Content-Type': 'application/json', ...(cookie ? {Cookie: cookie} : {}), ...headers},
    body: body && JSON.stringify(body),
  })
  assert.equal(response.status, status, path)
  return {
    value: response.data.length ? JSON.parse(response.data.toString()) : null,
    cookie: response.headers['set-cookie']?.[0].split(';', 1)[0],
  }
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
      const upstream = http.request(loopback + req.url, {agent: false, method: req.method, headers: req.headers}, response => {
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
    const fixture = spawnSync('python3', ['tests/fixtures/generate.py', join(directory, 'books')], {encoding: 'utf8'})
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
  assert.deepEqual(await (await fetch(loopback + '/health/ready')).json(), {status: 'ok'})
  if (externalStock) {
    const pin = JSON.parse(readFileSync('tests/fixtures/kavita-image.json', 'utf8'))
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

  const shell = await webRequest(base + '/reader/')
  assert.equal(shell.status, 200)
  const html = shell.data.toString()
  assert.match(html, /name="wordperch-flutter-reader" content="1"/)
  assert.match(html, /name="wordperch-shell" content="[0-9a-f]{64}"/)
  assert.doesNotMatch(html, /wordperch\.js|wordperch-flutter-voice-lab/)
  for (const file of ['startup.js', 'flutter_bootstrap.js', 'main.dart.js', 'canvaskit/canvaskit.wasm']) {
    const asset = await webRequest(base + '/reader/' + file)
    assert.equal(asset.status, 200, file)
    assert.ok(asset.data.length, file)
    if (file.endsWith('.wasm')) {
      assert.equal(asset.data.readUInt32BE(0), 0x0061736d, file)
    } else {
      assert.match(asset.headers['content-type'], /javascript/, file)
      assert.ok(!['wpSelect', 'wpVoice', 'wpReview'].some(marker => asset.data.includes(marker)), file)
    }
  }
  assert.match(html, /manifest\.webmanifest/)
  const recovery = compose('exec', '-T', 'wordperch', 'wordperch', 'admin', 'recover')
  const {cookie: owner} = await api('setup/claim', {body: {code: recovery, name: 'Fixture Owner'}, status: 201})
  assert.ok(owner)
  compose('restart', 'wordperch')
  const deadline = Date.now() + 30_000
  while (true) {
    const ready = await fetch(loopback + '/health/ready').catch(() => null)
    if (ready?.ok) break
    assert.ok(Date.now() < deadline, 'WordPerch did not return after restart')
    await new Promise(resolve => setTimeout(resolve, 250))
  }
  assert.equal((await api('me', {cookie: owner})).value.name, 'Fixture Owner')
  await api('me', {status: 401})
  console.log(`Compose ${library}, ${ingress} passed boot, web shell, first-claim race, recovery and owner restart checks.`)
  if (testReading) {
    const seed = spawnSync('python3', ['tests/integration/seed_managed_kavita.py', String(kavitaPort)],
      {encoding: 'utf8', timeout: 120_000})
    assert.equal(seed.status, 0, seed.error?.message ?? seed.stderr)
    const readers = JSON.parse(seed.stdout)
    const {value: {items}} = await api('admin/marketplace', {cookie: owner})
    const kavita = items.find(item => item.id === 'wordperch-kavita')
    await api('admin/marketplace/wordperch-kavita/get', {cookie: owner, status: 202, body: {
      version: kavita.version, permissions: kavita.permissions,
    }})
    await api('admin/library', {cookie: owner, body: {
      origin: externalStock ? `http://${project}-external-kavita:5000` : 'http://kavita:5000',
      authKey: readers.alice,
    }})
    const password = 'Nine quiet lamps along the quay.'
    async function join(reader) {
      const {value: {code}} = await api('admin/account-invitations', {cookie: owner, body: {username: reader}})
      const {cookie} = await api('auth/enroll', {body: {username: reader, password, invitation: code}})
      const {value: linked} = await api('me/credentials/library/kavita', {
        method: 'PUT', cookie, body: {secret: readers[reader]},
      })
      assert.equal(linked.state, 'linked')
    }
    async function openBook(reader) {
      const {cookie, value: profile} = await api('auth/wordperch', {body: {username: reader, password}})
      assert.equal(profile.name, reader)
      const {value: {books}} = await api('books', {cookie})
      const own = reader === 'alice' ? 'Alice Private' : 'Bob Private'
      const other = reader === 'alice' ? 'Bob Private' : 'Alice Private'
      assert.ok(!books.some(book => book.library === other))
      const book = books.find(book => book.library === own)
      assert.ok(book)
      const {value: copy} = await api(`books/${book.id}/prepare`, {cookie, body: {}})
      const edition = 'editions/' + copy.editionId
      const download = await webRequest(base + '/api/v2/' + edition + '/content', {headers: {Cookie: cookie}})
      assert.equal(download.status, 200)
      assert.equal(createHash('sha256').update(download.data).digest('hex'), copy.sourceSha256)
      return {cookie, profile, edition}
    }
    const saved = new Map()
    for (const reader of ['alice', 'bob']) {
      await join(reader)
      const {cookie, profile, edition} = await openBook(reader)
      const {value: position} = await api(edition + '/progress', {
        method: 'PUT', cookie, body: {href: 'chapter-1.xhtml', offset: reader === 'alice' ? 4 : 8},
        headers: {'WordPerch-Reader': profile.id, 'If-None-Match': '*', 'Idempotency-Key': randomBytes(20).toString('hex')},
      })
      assert.equal(position.revision, 1)
      const {value: persisted} = await api(edition + '/progress', {cookie})
      assert.equal(persisted.offset, position.offset)
      assert.equal(persisted.href, position.href)
      assert.equal(persisted.revision, position.revision)
      saved.set(reader, persisted)
    }
    console.log(`Compose ${library} verified two separate stock Kavita libraries, EPUB downloads and saved positions.`)
    if (restoreManaged) {
      const receipt = await restoreManagedLibrary()
      for (const [reader, position] of saved) {
        const {cookie, edition} = await openBook(reader)
        assert.deepEqual((await api(edition + '/progress', {cookie})).value, position)
      }
      console.log('Fresh Kavita volume retained separate libraries and bookmarks.', receipt)
    }
  }
} finally {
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
