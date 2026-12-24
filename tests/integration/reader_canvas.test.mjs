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
    chromium: 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/146.0.0.0 Safari/537.36',
};

function opened(userAgent, kind, options) {
    let given;
    class HTMLCanvasElement { getContext(...it) { given = it; return 'context'; } }
    const untouched = HTMLCanvasElement.prototype.getContext;
    const loads = [];
    vm.runInNewContext(bootstrap, {
        HTMLCanvasElement, WebAssembly, Uint8Array, document: {body: {}}, MutationObserver: class { observe() {} },
        navigator: {userAgent, vendor: /AppleWebKit/.test(userAgent) && !/Chrome/.test(userAgent) ? 'Apple Computer, Inc.' : ''},
        sessionStorage: {getItem: () => null}, _flutter: {loader: {load: it => void loads.push(it)}},
    });
    assert.equal(loads.length, 1);
    assert.equal(new HTMLCanvasElement().getContext(kind, options), 'context');
    return {options: given[1] && {...given[1]}, wrapped: HTMLCanvasElement.prototype.getContext !== untouched, config: loads[0].config};
}

test('Firefox draws on an antialiased canvas and keeps the JavaScript build', () => {
    for (const agent of [agents.firefox, agents.firefoxOnAndroid]) {
        const it = opened(agent, 'webgl2', {antialias: 0, alpha: 1});
        assert.deepEqual(it.options, {antialias: true, alpha: 1});
        assert.equal(it.config.wasmAllowList.gecko, undefined);
        assert.deepEqual(opened(agent, '2d', {alpha: false}).options, {alpha: false});
    }
});

test('other browsers keep the canvas Flutter asks for', () => {
    for (const agent of [agents.firefoxOnIphone, agents.safari, agents.chromium]) {
        const it = opened(agent, 'webgl2', {antialias: 0, alpha: 1});
        assert.deepEqual(it.options, {antialias: 0, alpha: 1});
        assert.equal(it.wrapped, false);
    }
});
