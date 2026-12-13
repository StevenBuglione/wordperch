// Exercise the exact processor with deterministic audio blocks. No output device,
// account, microphone, WebRTC peer or network connection is needed.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {test} from 'node:test';
import {runInNewContext} from 'node:vm';

const code = readFileSync(new URL('../../tools/dev/codex_voice_reply.js', import.meta.url), 'utf8');

function fixture() {
    let gate;
    const events = [];
    runInNewContext(code, {
        sampleRate: 128,
        AudioWorkletProcessor: class {
            port = {postMessage: event => events.push(event)};
        },
        registerProcessor(name, Type) {
            assert.equal(name, 'wordperch-reply');
            gate = new Type();
        }
    });
    const message = data => gate.port.onmessage({data});
    function block(amplitude, expected = 0) {
        const output = new Float32Array(128).fill(1);
        const alive = gate.process([[new Float32Array(128).fill(amplitude)]], [[output]]);
        assert.ok(output.every(sample => sample === expected));
        if (!alive) assert.ok(gate.samples.every(sample => sample === 0));
        return alive;
    }
    return {events, message, block};
}

test('only the frozen reply plays once, including the pause between words', () => {
    const {events, message, block} = fixture();
    block(0.75);
    message('begin');
    block(0);
    block(0.25);
    block(0);
    block(-0.5);
    message('release');
    block(1, 0.25);
    block(1, 0);
    assert.equal(block(1, -0.5), false);
    assert.deepEqual(events, ['played']);
});

test('silence, invalid release, duplicate release and stop cannot play an unchecked reply', () => {
    for (const steps of [['release'], ['begin', 'release'], ['begin', 1, 'stop'],
                         ['begin', 1, 'release', 'stop'], ['begin', 1, 'release', 'release']]) {
        const {events, message, block} = fixture();
        for (const step of steps) typeof step === 'number' ? block(step) : message(step);
        assert.equal(block(1), false);
        assert.deepEqual(events, [steps.at(-1) === 'stop' ? 'stopped' : 'failed']);
    }
});

test('overflow discards the entire reply', () => {
    const {events, message, block} = fixture();
    message('begin');
    for (let i = 0; i < 22; i++) assert.equal(block(1), true);
    assert.equal(block(1), false);
    assert.deepEqual(events, ['failed']);
});
