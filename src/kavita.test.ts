import { afterEach, expect, it, vi } from 'vitest'
import { Gateway } from './kavita'

afterEach(() => vi.unstubAllGlobals())

it('uses only the chosen gateway and sends a key only for that connection', async () => {
  const request = vi.fn(async (_url: string, _init: RequestInit) => Response.json([]))
  vi.stubGlobal('fetch', request)

  await new Gateway({url: 'https://private.example/wordperch/', accessKey: 'test-key'}).library()
  await new Gateway({url: 'https://tailnet.example/wordperch'}).library()

  const [[privateUrl, privateRequest], [tailnetUrl, tailnetRequest]] = request.mock.calls
  expect(privateUrl).toBe('https://private.example/wordperch/library')
  expect(new Headers(privateRequest.headers).get('Authorization')).toBe('Bearer test-key')
  expect(privateRequest.redirect).toBe('error')
  expect(tailnetUrl).toBe('https://tailnet.example/wordperch/library')
  expect(new Headers(tailnetRequest.headers).has('Authorization')).toBe(false)
})
