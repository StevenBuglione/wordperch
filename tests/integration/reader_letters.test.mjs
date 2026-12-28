import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {test} from 'node:test';
import vm from 'node:vm';

const host = new URL('../../apps/flutter/web_reader/', import.meta.url);
const scope = 'https://books.test/reader/';
const edition = '0123456789abcdef';
const letters = scope + 'letters/' + edition + '/';

function worker() {
    const stores = new Map(), listeners = {}, asked = [];
    const open = name => {
        if (!stores.has(name)) stores.set(name, new Map());
        const store = stores.get(name);
        return {
            match: async url => store.get(url)?.clone(),
            put: async (url, response) => void store.set(url, response),
            keys: async () => [...store.keys()].map(url => ({url})),
            delete: async request => store.delete(request.url),
        };
    };
    const context = {
        URL, Map, Object, Set, console,
        caches: {open: async name => open(name), keys: async () => [...stores.keys()], delete: async name => stores.delete(name)},
        fetch: async request => {
            asked.push(request.url);
            return new Response(request.url.includes('missing') ? '' : 'letters', {status: request.url.includes('missing') ? 404 : 200});
        },
        self: {registration: {scope}, navigator: {language: 'en'}, location: {href: scope + 'sw.js'}, clients: {claim: async () => {}},
            addEventListener: (name, run) => void (listeners[name] = run)},
    };
    vm.runInNewContext(readFileSync(new URL('sw.js', host), 'utf8').replaceAll('@LETTERS@', edition), context);
    return {
        stores, asked, open,
        get: async url => {
            let answer;
            listeners.fetch({request: {method: 'GET', url, mode: 'cors', headers: new Headers()}, respondWith: it => void (answer = it)});
            return answer;
        },
        activate: async () => {
            let done;
            listeners.activate({waitUntil: it => void (done = it)});
            await done;
        },
    };
}

test('a file of letters is asked for once and then opens offline', async () => {
    const it = worker();
    const file = letters + 'notosansjp/v56/a.7.woff2';
    for (let i = 0; i < 3; i++) assert.equal(await (await it.get(file)).text(), 'letters');
    assert.deepEqual(it.asked, [file]);
});

test('a missing file of letters is never kept', async () => {
    const it = worker();
    assert.equal((await it.get(letters + 'missing.woff2')).status, 404);
    assert.equal(it.stores.get('wordperch-letters').size, 0);
});

test('an update drops the letters of another edition and keeps its own', async () => {
    const it = worker();
    await it.get(letters + 'a.woff2');
    await it.open('wordperch-letters').put(scope + 'letters/old/a.woff2', new Response('old'));
    await it.activate();
    assert.deepEqual([...it.stores.get('wordperch-letters').keys()], [letters + 'a.woff2']);
});

test('the engine asks only the reader\'s own server for letters', () => {
    const start = readFileSync(new URL('flutter_bootstrap.js', host), 'utf8');
    assert.match(start, /fontFallbackBaseUrl: 'letters\/@LETTERS@\/'/);
    assert.doesNotMatch(start, /gstatic|googleapis/);
});
