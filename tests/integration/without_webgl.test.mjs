// The sign-in page and the Notebook's moving light stand still only in Firefox without WebGL (#367). Runs the reader's
// own startup script as each browser.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import vm from 'node:vm';

const source = readFileSync(new URL('../../apps/flutter/web_reader/flutter_bootstrap.js', import.meta.url), 'utf8')
  .replace(/\{\{\s*\w+\s*\}\}/g, '');
const browsers = {
  firefox: ['', 'Mozilla/5.0 (X11; Linux x86_64; rv:157.0) Gecko/20100101 Firefox/157.0'],
  chromium: ['Google Inc.', 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/161.0.0.0 Safari/537.36'],
  safari: ['Apple Computer, Inc.', 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Safari/605.1.15'],
};

function still(name, card) {
  const [vendor, userAgent] = browsers[name];
  const gl = card === null ? null : { RENDERER: 1, getParameter: () => card, getExtension: () => null };
  let loaded = 0;
  class HTMLCanvasElement { getContext() { return gl; } }
  const node = () => ({ observe() {} });
  const page = vm.createContext({
    navigator: { vendor, userAgent }, WebAssembly, HTMLCanvasElement, console,
    MutationObserver: class { observe() {} }, sessionStorage: { getItem: () => null },
    document: { body: {}, createElement: () => new HTMLCanvasElement(), querySelectorAll: () => [], querySelector: node },
    _flutter: { loader: { load() { loaded++; } } },
  });
  vm.runInContext(source, page);
  assert.equal(loaded, 1);
  return page.wordperchWithoutWebGL;
}

test('Firefox without WebGL shows the still pictures', () => {
  assert.equal(still('firefox', null), true);
});

test('they move in Firefox with WebGL, and always in Chromium and Safari', () => {
  for (const card of ['NVIDIA GeForce GTX 980, or similar', 'Intel(R) HD Graphics, or similar', '']) {
    assert.equal(still('firefox', card), false, card);
  }
  for (const name of ['chromium', 'safari']) for (const card of [null, 'Any card']) assert.equal(still(name, card), false, name);
});
