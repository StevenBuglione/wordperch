// Exercise timing and teardown in the same bridge that the disposable Kotlin reader uses.
// The deterministic peer supplies events only. No hardware, account or network is involved.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {test} from 'node:test';
import {runInNewContext} from 'node:vm';

const code = readFileSync(new URL('../../tools/dev/codex_voice_media.js', import.meta.url), 'utf8');
const command = 'Please add a bookmark here.';
const reply = 'Your bookmark is saved.';

async function fixture() {
    const origin = 'http://127.0.0.1:8000';
    const window = {};
    const events = [];
    const calls = [];
    const channel = {close() { calls.push('channel closed'); }};
    const track = {stop() { calls.push('track stopped'); }};
    const sample = {connect() {}, start() { this.onended(); }};
    let now = 0;
    const listeners = {};
    const listen = (name, handler) => { listeners[name] = handler; };
    const document = {hidden: false, addEventListener: listen};
    const sandbox = {
        window, top: window, document, location: {origin, pathname: '/reader/'},
        localStorage: {setItem() {}}, navigator: {userActivation: {isActive: true}},
        addEventListener: listen, setTimeout() {}, clearTimeout() {}, performance: {now: () => now},
        URL, Blob, atob,
        AudioContext: class {
            audioWorklet = {addModule: async () => {}};
            async resume() {}
            createMediaStreamDestination() {
                return {stream: {getAudioTracks: () => [track], getTracks: () => [track]}};
            }
            createBufferSource() { return sample; }
            async decodeAudioData() { return {}; }
            async close() { calls.push('context closed'); }
        },
        AudioWorkletNode: class {
            port = {postMessage: message => calls.push(message)};
            connect() {}
            disconnect() { calls.push('gate disconnected'); }
        },
        RTCPeerConnection: class {
            iceGatheringState = 'complete';
            localDescription = {sdp: 'offline'};
            createDataChannel() { return channel; }
            addTrack() {}
            async createOffer() {}
            async setLocalDescription() {}
            close() { calls.push('peer closed'); }
        }
    };
    runInNewContext(code, sandbox)({origin, source: 'sample', sample: '', processor: ''});
    const voice = window.wpVoice;
    voice.observe(() => {});
    voice.connect();
    assert.ok(voice.linked());
    voice.start(text => text === reply, (name, value) => events.push([name, value]));
    voice.permitted();
    await new Promise(resolve => setImmediate(resolve));
    assert.equal(voice.offer, 'offline');
    const receive = channel.onmessage;
    const send = payload => receive({data: JSON.stringify(payload)});
    send({type: 'session.started'});
    return {
        voice, calls, events, send,
        turn: (role, transcript) => send({type: 'turn.done', turn: {role, transcript}}),
        quiet() { now += 700; },
        hide() { document.hidden = true; listeners.visibilitychange(); }
    };
}

test('an old final or client handoff cannot authorize a future listening window', async () => {
    for (const payload of [
        {type: 'turn.done', turn: {role: 'user', transcript: command}},
        {type: 'delegation.created', item: {target: 'client', id: 'stale'}}
    ]) {
        const {voice, events, send} = await fixture();
        send(payload);
        voice.event('listening');
        send({type: 'input_transcript.added', item: {text: command}});
        voice.event('bookmark');
        assert.equal(voice.phase, 'closed');
        assert.ok(!events.some(([name]) => name === 'bookmark'));
    }
});

test('only a matching late final can follow a synthetic handoff', async () => {
    for (const suffix of ['', ' Actually, cancel.', ' 取消', '?']) {
        const {voice, send, turn, quiet} = await fixture();
        voice.event('listening');
        send({type: 'input_transcript.added', item: {text: command}});
        send({type: 'delegation.created', item: {target: 'client', id: 'current'}});
        voice.event('bookmark');
        assert.equal(voice.phase, 'saving');
        turn('user', command + suffix);
        voice.saved();
        quiet();
        assert.equal(voice.reply(), suffix === '');
        assert.equal(voice.phase, suffix ? 'closed' : 'reply');
        voice.close();
    }
});

test('interrupting spoken feedback silences the gate and ignores queued data', async () => {
    const {voice, calls, turn, events, quiet, hide} = await fixture();
    voice.event('listening');
    turn('user', command);
    voice.event('bookmark');
    voice.event('bookmark');
    voice.saved();
    quiet();
    assert.ok(voice.reply());
    turn('assistant', reply);
    voice.voiced = 8;
    quiet();
    assert.ok(voice.release());
    assert.equal(voice.release(), false);
    hide();
    voice.close();
    turn('user', command);
    assert.equal(voice.phase, 'closed');
    assert.equal(voice.input, '');
    assert.equal(voice.output, '');
    assert.equal(voice.release(), false);
    assert.equal(events.filter(([name]) => name === 'bookmark').length, 1);
    assert.equal(events.filter(([name]) => name === 'speaking').length, 1);
    assert.deepEqual(calls, ['begin', 'release', 'gate disconnected', 'stop', 'track stopped',
        'channel closed', 'peer closed', 'context closed']);
});
