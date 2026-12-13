// Exercise timing and teardown in the same bridge that the disposable Kotlin reader uses.
// The deterministic peer supplies events only. No hardware, account or network is involved.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {test} from 'node:test';
import {runInNewContext} from 'node:vm';

const code = readFileSync(new URL('../../tools/dev/codex_voice_media.js', import.meta.url), 'utf8');
const command = 'Please add a bookmark here.';
const reply = 'Your bookmark is saved.';

async function fixture(spoken = true) {
    const origin = 'http://127.0.0.1:8000';
    const window = {};
    let peer;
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
            constructor() { calls.push('worklet'); }
            port = {postMessage: message => calls.push(message)};
            connect() {}
            disconnect() { calls.push('gate disconnected'); }
        },
        RTCPeerConnection: class {
            constructor() { peer = this; }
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
    voice.start(text => text === reply, (name, value) => events.push([name, value]), spoken);
    voice.permitted();
    await new Promise(resolve => setImmediate(resolve));
    assert.equal(voice.offer, 'offline');
    const receive = channel.onmessage;
    const send = payload => receive({data: JSON.stringify(payload)});
    send({type: 'session.started'});
    return {
        voice, calls, events, send,
        leave: () => listeners.pagehide(),
        incoming: () => peer.ontrack({track}),
        connection(state) { peer.connectionState = state; peer.onconnectionstatechange(); },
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

test('withdrawal consumes the turn and never opens a write or reply window', async () => {
    const {voice, events, send, turn, quiet} = await fixture();
    voice.event('listening');
    const cancel = 'Please cancel that.';
    send({type:'input_transcript.added', item:{text:cancel}});
    voice.event('withdraw');
    assert.equal(voice.phase, 'listening');
    turn('user', cancel);
    voice.event('withdraw');
    voice.event('withdraw');
    voice.event('bookmark');
    voice.saved();
    quiet();
    assert.equal(voice.phase, 'withdrawing');
    assert.equal(voice.reply(), false);
    assert.deepEqual(events.filter(([name]) => ['bookmark','withdraw'].includes(name)), [['withdraw', cancel]]);
    voice.close();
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
    assert.deepEqual(calls, ['worklet', 'begin', 'release', 'gate disconnected', 'stop', 'track stopped',
        'channel closed', 'peer closed', 'context closed']);
});

test('transport changes and tool proposals terminate the turn before any write', async () => {
    for (const signal of ['disconnected', 'failed', 'session.started', 'session.ended', 'error',
        'tool.call', 'function_call', 'response.function_call_arguments.done']) {
        const {voice, events, turn, connection, send} = await fixture();
        voice.event('listening');
        turn('user', command);
        if (signal === 'disconnected' || signal === 'failed') connection(signal);
        else send({type:signal, name:'bookmark', arguments:command});
        connection('connected');
        send({type:'session.started'});
        voice.event('bookmark');
        assert.equal(voice.phase, 'closed', signal);
        assert.equal(voice.input, '');
        assert.equal(voice.ready, false);
        assert.equal(voice.linked(), false);
        assert.equal(voice.start(() => true, () => {}), false);
        assert.equal(events.filter(([e]) => e === 'failed').length, 1);
        assert.equal(events.filter(([e]) => e === 'bookmark').length, 0);
    }
});

test('leaving during save discards a late receipt and cannot restart audio', async () => {
    const {voice, calls, events, turn, quiet} = await fixture();
    voice.event('listening');
    turn('user', command);
    voice.event('bookmark');
    voice.detach();
    voice.saved();
    voice.event('complete');
    turn('assistant', reply);
    quiet();
    assert.equal(voice.reply(), false);
    assert.equal(voice.release(), false);
    assert.equal(voice.mounted, false);
    assert.equal(voice.offer, '');
    assert.equal(events.filter(([e]) => e === 'bookmark').length, 1);
    assert.equal(events.filter(([e]) => e === 'complete').length, 0);
    assert.equal(calls.filter(c => c === 'peer closed').length, 1);
});

test('screen-only confirmation has no speaker path and cannot change mode after start', async () => {
    const {voice, calls, turn, quiet, incoming} = await fixture(false);
    assert.equal(voice.spoken, false);
    assert.equal(voice.start(() => true, () => {}, true), false);
    incoming();
    assert.ok(calls.includes('track stopped'));
    assert.ok(!calls.includes('worklet'));
    voice.event('listening');
    turn('user', command);
    voice.event('bookmark');
    voice.saved();
    quiet();
    assert.equal(voice.phase, 'saved');
    assert.equal(voice.reply(), false);
    assert.equal(voice.release(), false);
    assert.equal(voice.played, false);
    voice.close();
    assert.ok(!calls.includes('begin') && !calls.includes('release'));
});

test('ended reports stop independently from logout and rejects unrelated receipt data', async () => {
    for (const [value, expected] of [
        ['1001000', '1001000'], ['unused', ''], ['0', 'unknown'], [true, 'unknown'],
        [100, 'unknown'], [{account: 'private'}, 'unknown'], ['1.2', 'unknown']
    ]) {
        const {voice} = await fixture();
        voice.close();
        voice.ended(true, false, value);
        assert.equal(voice.account, 'ended');
        assert.equal(voice.stopped, false);
        assert.equal(voice.estimate, expected);
        voice.ended(false, true, '50');
        assert.equal(voice.estimate, expected);
        assert.equal(voice.stopped, false);
    }
});

test('leaving the preview clears usage and discards a late estimate', async () => {
    for (const exit of ['detach', 'pagehide']) {
        for (const late of [true, false]) {
            const {voice, leave} = await fixture();
            voice.close();
            if (!late) {
                voice.ended(true, true, '50');
                assert.equal(voice.estimate, '50');
            }
            if (exit === 'detach') voice.detach();
            else leave();
            if (late) voice.ended(true, true, '50');
            assert.equal(voice.mounted, false);
            assert.equal(voice.estimate, '');
        }
    }
});
