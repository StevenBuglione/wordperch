import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {test} from 'node:test';
import vm from 'node:vm';

const bootstrap = readFileSync(new URL('../../apps/flutter/web_reader/flutter_bootstrap.js', import.meta.url), 'utf8')
    .replace('{{flutter_js}}', '').replace('{{flutter_build_config}}', '');
const agents = {
    firefox: 'Mozilla/5.0 (X11; Linux x86_64; rv:159.0) Gecko/20100101 Firefox/159.0',
    firefoxOnAndroid: 'Mozilla/5.0 (Android 16; Mobile; rv:159.0) Gecko/159.0 Firefox/159.0',
    firefoxOnIphone: 'Mozilla/5.0 (iPhone; CPU iPhone OS 26_2 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) FxiOS/159.0 Mobile/15E148 Safari/605.1.15',
    safari: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.2 Safari/605.1.15',
    webkitOnLinux: 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Safari/605.1.15',
    chromium: 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/146.0.0.0 Safari/537.36',
};
const cards = {
    nvidia: 'NVIDIA GeForce GTX 980, or similar',
    intel: 'Intel(R) HD Graphics, or similar',
    nvidiaOnWindows: 'ANGLE (NVIDIA, NVIDIA GeForce GTX 980 Direct3D11 vs_5_0 ps_5_0), or similar',
    apple: 'Apple M1, or similar',
};

function opened(userAgent, card, kind, options, platform = 'Linux x86_64') {
    let given;
    const styles = [];
    const context = {RENDERER: 7937, getParameter: it => it === 7937 ? card : null, getExtension: () => null};
    class HTMLCanvasElement { getContext(...it) { given = it; return card && context; } }
    const untouched = HTMLCanvasElement.prototype.getContext;
    const loads = [];
    vm.runInNewContext(bootstrap, {
        HTMLCanvasElement, WebAssembly, Uint8Array, document: {body: {}, head: {append: it => void styles.push(it.textContent)}, createElement: () => new HTMLCanvasElement()}, MutationObserver: class { observe() {} },
        navigator: {userAgent, platform, vendor: /AppleWebKit/.test(userAgent) && !/Chrome/.test(userAgent) ? 'Apple Computer, Inc.' : ''},
        sessionStorage: {getItem: () => null}, _flutter: {loader: {load: it => void loads.push(it)}},
    });
    assert.equal(loads.length, 1);
    new HTMLCanvasElement().getContext(kind, options);
    return {options: given[1] && {...given[1]}, wrapped: HTMLCanvasElement.prototype.getContext !== untouched, config: loads[0].config, styles};
}

test('Firefox on NVIDIA under Linux draws on an antialiased canvas and keeps the JavaScript build', () => {
    const it = opened(agents.firefox, cards.nvidia, 'webgl2', {antialias: 0, alpha: 1});
    assert.deepEqual(it.options, {antialias: true, alpha: 1});
    assert.equal(it.config.wasmAllowList.gecko, undefined);
    assert.deepEqual(opened(agents.firefox, cards.nvidia, '2d', {alpha: false}).options, {alpha: false});
});

test('Firefox on other graphics keeps the canvas Flutter asks for', () => {
    for (const card of [cards.intel, cards.nvidiaOnWindows, cards.apple, 'Mozilla', null]) {
        assert.equal(opened(agents.firefox, card, 'webgl2', {antialias: 0}).wrapped, false, card);
    }
    assert.equal(opened(agents.firefoxOnAndroid, 'Adreno (TM) 750, or similar', 'webgl2', {antialias: 0}).wrapped, false);
});

test('other browsers keep the canvas Flutter asks for', () => {
    for (const agent of [agents.firefoxOnIphone, agents.safari, agents.chromium]) {
        const it = opened(agent, cards.nvidia, 'webgl2', {antialias: 0, alpha: 1});
        assert.deepEqual(it.options, {antialias: 0, alpha: 1});
        assert.equal(it.wrapped, false);
    }
});

test('only WebKit under Linux hides the screen reader\'s tree without a filter', () => {
    const styles = (agent, platform) => opened(agent, cards.intel, 'webgl2', {}, platform).styles;
    const [style, ...more] = styles(agents.webkitOnLinux, 'Linux x86_64');
    assert.match(style, /^flt-semantics-host > flt-semantics \{ filter: none !important; opacity: 0; \}$/);
    assert.deepEqual(more, []);
    assert.equal(styles(agents.safari, 'Linux x86_64').length, 1, 'Playwright\'s WebKit names itself Safari on a Mac');
    assert.deepEqual(styles(agents.safari, 'MacIntel'), []);
    assert.deepEqual(styles(agents.firefoxOnIphone, 'iPhone'), []);
    for (const agent of [agents.chromium, agents.firefox]) assert.deepEqual(styles(agent, 'Linux x86_64'), []);
});
