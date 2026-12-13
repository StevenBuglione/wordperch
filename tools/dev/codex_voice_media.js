// Injected only in a disposable, operator-launched development browser. No auth
// tokens, network fetch, persistent storage, recording or general tool dispatcher.
({origin, book, source, sample, processor}) => {
    if (window !== top || location.origin !== origin || location.pathname !== '/reader/') return;
    localStorage.setItem('wordperch.welcomed', '1');
    let peer, channel, sound, context, stream, mic, timer, deadline, callback, gate;
    let checkReply, observer, partialReply = '', spoken = false, requested = false;
    // A provider can start talking before the server has acknowledged a save.
    // Discard that turn in full, including any tail arriving after the receipt.
    // Only keep activity flags. The processor is still idle during this interval.
    let earlyPartial = false, earlyAudio = false, earlyFinal = false;
    let lastActivity = 0;
    const quietMs = 650;
    function account(state) {
        probe.account = state;
        observer?.(state);
    }
    const words = text => text.toLowerCase().replace(/[^a-z0-9]+/g, ' ').trim();
    const probe = window.wpVoice = {
        origin, book, source, phase: 'ready', offer: null, account: 'available',
        get mounted() { return !!observer; },
        observe(listener) {
            observer = listener;
            listener(probe.account);
        },
        detach() {
            observer = null;
            requested = false;
            probe.estimate = '';
            probe.close();
        },
        connect() {
            if (probe.account !== 'available' || probe.phase !== 'ready' || !observer ||
                document.hidden || !navigator.userActivation.isActive) return;
            account('connecting');
        },
        linked() {
            if (probe.account !== 'connecting' || probe.phase !== 'ready' || !observer) return false;
            account('connected');
            return true;
        },
        get spoken() { return spoken; },
        estimate: '', stopped: true,
        ended(confirmed, stopped = true, estimate = '') {
            if (probe.phase !== 'closed') probe.close();
            if (probe.account !== 'ending') return;
            // No plan summary, thread ID or account identity enters the reader.
            probe.stopped = stopped === true;
            if (source !== 'offline' && requested) {
                probe.estimate = typeof estimate === 'string' && /^[1-9][0-9]{0,18}$/.test(estimate)
                    ? estimate : estimate === 'unused' ? '' : 'unknown';
            }
            account(confirmed === true ? 'ended' : 'unknown');
        },
        start(verify, listener, playReply = true) {
            if (probe.phase !== 'ready' || probe.account !== 'connected' || document.hidden ||
                !observer || !navigator.userActivation.isActive) return false;
            if (typeof playReply !== 'boolean') return false;
            spoken = playReply;
            callback = listener;
            checkReply = verify;
            probe.phase = 'checking';
            deadline = setTimeout(fail, 75000);
            callback('preparing', '');
            return true;
        },
        permitted() {
            if (probe.phase !== 'checking' || document.hidden) return fail();
            requested = true;
            probe.phase = 'starting';
            connect().catch(fail);
        },
        saved() {
            if (probe.phase !== 'saving') return;
            probe.phase = 'saved';
            lastActivity = performance.now();
        },
        close() {
            if (probe.phase === 'closed') return;
            probe.phase = 'closed';
            probe.ready = probe.handoff = probe.sampleEnded = false;
            account('ending');
            probe.input = probe.partial = probe.offer = probe.output = probe.finished = '';
            clearTimeout(timer);
            clearTimeout(deadline);
            stopInput();
            gate?.disconnect();
            gate?.port.postMessage('stop');
            if (sound) {
                sound.pause();
                sound.srcObject?.getTracks().forEach(track => track.stop());
                sound.srcObject = null;
                sound.remove();
            }
            stream?.getTracks().forEach(track => track.stop());
            channel?.close();
            peer?.close();
            context?.close().catch(() => {});
            callback = checkReply = null;
            partialReply = '';
        },
        event(name) {
            if (probe.phase === 'closed') return;
            let command = '';
            if (name === 'bookmark' || name === 'withdraw') {
                command = probe.commandText();
                if (!command || document.hidden) return;
                stopInput();
                probe.phase = name === 'bookmark' ? 'saving' : 'withdrawing';
            } else if (name === 'listening') {
                if (probe.phase !== 'starting' || !probe.ready || document.hidden) return;
                probe.phase = 'listening';
                if (source === 'mic') {
                    timer = setTimeout(fail, 15000);
                    mic.getAudioTracks()[0].enabled = true;
                } else {
                    // Pad the synthetic command so its first syllable cannot coincide with track startup.
                    samplePlayer.onended = () => {
                        if (probe.phase === 'listening') probe.sampleEnded = true;
                    };
                    samplePlayer.start(context.currentTime + .35);
                }
            }
            callback?.(name, command);
        },
        async answer(sdp) {
            await peer.setRemoteDescription({type:'answer', sdp});
        },
        get pendingEarly() { return earlyPartial || (earlyAudio && !earlyFinal); },
        get heardEarly() { return earlyAudio; },
        get finishedEarly() { return earlyFinal; },
        quiet() {
            return performance.now() - lastActivity >= quietMs;
        },
        reply() {
            if (!spoken || probe.phase !== 'saved' || probe.pendingEarly || !probe.quiet() ||
                document.hidden || probe.conflict) return false;
            probe.phase = 'reply';
            probe.output = probe.finished = partialReply = '';
            probe.voiced = 0;
            gate.port.postMessage('begin');
            return true;
        },
        confirmed() {
            return probe.phase === 'reply' && !partialReply && !probe.conflict && !!probe.finished &&
                probe.output === probe.finished && !!checkReply?.(probe.finished);
        },
        release() {
            if (!probe.confirmed() || document.hidden || probe.voiced < 6 || !probe.quiet()) return false;
            probe.phase = 'playing';
            callback('speaking', '');
            gate.port.postMessage('release');
            return true;
        },
        commandText() {
            if (probe.phase !== 'listening' || probe.conflict) return '';
            if (source === 'mic') return probe.input;
            if (!probe.sampleEnded) return '';
            // Only a known synthetic sample can finish through a client handoff.
            return probe.input || (probe.handoff ? probe.partial : '');
        },
        async sentPackets() {
            if (probe.phase === 'closed' || peer?.connectionState !== 'connected' ||
                channel?.readyState !== 'open' || context?.state !== 'running') return 0;
            const values = Array.from((await peer.getStats()).values());
            const sent = values.filter(s => s.type === 'outbound-rtp' && s.kind === 'audio');
            return sent.length === 1 ? sent[0].packetsSent || 0 : 0;
        },
        async stats() {
            const values = Array.from((await peer.getStats()).values());
            return values.filter(s => s.type === 'inbound-rtp' && s.kind === 'audio')
                .map(s => [s.bytesReceived, s.packetsReceived, s.totalAudioEnergy]);
        },
        conflict:false, input:'', partial:'', handoff:false, ready:false, sampleEnded:false, output:'', finished:'', voiced:0, played:false
    };
    let samplePlayer;
    function stopInput() {
        clearTimeout(timer);
        mic?.getTracks().forEach(track => track.stop());
    }
    function fail() {
        if (probe.phase !== 'closed') probe.event('failed');
        probe.close();
    }
    addEventListener('pagehide', () => {
        fail();
        probe.detach();
    });
    document.addEventListener('visibilitychange', () => {
        if (document.hidden && probe.phase !== 'ready') fail();
    });
    async function connect() {
        context = new AudioContext({sampleRate:48000});
        await context.resume();
        if (probe.phase !== 'starting') return;
        // In on-screen mode the receiver has no path to a speaker or reply buffer.
        if (spoken) {
            const module = URL.createObjectURL(new Blob([processor], {type:'text/javascript'}));
            try { await context.audioWorklet.addModule(module); }
            finally { URL.revokeObjectURL(module); }
            if (probe.phase !== 'starting') return;
            gate = new AudioWorkletNode(context, 'wordperch-reply', {outputChannelCount:[1]});
            gate.onprocessorerror = fail;
            gate.port.onmessage = ({data}) => {
                if (data === 'played' && probe.phase === 'playing') probe.played = true;
                if (data === 'failed') fail();
            };
            gate.connect(context.destination);
        }
        // Keep the WebRTC sender alive with silence after ending the source. Stopping
        // the WebRTC track itself can prevent the remote turn from completing.
        const out = context.createMediaStreamDestination();
        stream = out.stream;
        if (source === 'mic') {
            // getUserMedia is reachable only after the dedicated microphone button.
            mic = await navigator.mediaDevices.getUserMedia({audio:{echoCancellation:true},video:false});
            if (probe.phase !== 'starting') return stopInput();
            mic.getAudioTracks()[0].enabled = false;
            context.createMediaStreamSource(mic).connect(out);
        } else {
            samplePlayer = context.createBufferSource();
            const data = await context.decodeAudioData(Uint8Array.from(atob(sample), c => c.charCodeAt(0)).buffer);
            if (probe.phase !== 'starting') return;
            samplePlayer.buffer = data;
            samplePlayer.connect(out);
        }
        if (probe.phase !== 'starting' || document.hidden) { stopInput(); return fail(); }
        peer = new RTCPeerConnection({iceServers:[]});
        channel = peer.createDataChannel('oai-events');
        channel.onclose = channel.onerror = fail;
        peer.onconnectionstatechange = () => {
            if (['closed','disconnected','failed'].includes(peer.connectionState)) fail();
        };
        peer.addTrack(stream.getAudioTracks()[0],stream);
        peer.ontrack = ev => {
            if (!spoken || probe.phase === 'closed') return ev.track.stop();
            if (sound || ev.track.kind !== 'audio') return fail();
            const remote = ev.streams[0] || new MediaStream([ev.track]);
            sound = document.createElement('audio');
            sound.volume = 0;
            sound.srcObject = remote;
            document.body.appendChild(sound);
            sound.play().catch(fail);
            const analyser = context.createAnalyser();
            context.createMediaStreamSource(remote).connect(analyser);
            analyser.connect(gate);
            const samples = new Float32Array(analyser.fftSize);
            function measure() {
                if (probe.phase === 'closed') return;
                analyser.getFloatTimeDomainData(samples);
                if (probe.phase !== 'playing' && samples.some(x => Math.abs(x) > .015)) {
                    lastActivity = performance.now();
                    if (probe.phase === 'reply') probe.voiced++;
                    else earlyAudio = true;
                }
                requestAnimationFrame(measure);
            }
            measure();
        };
        channel.onmessage = e => {
            // Closing the peer does not remove callbacks already queued on the page.
            if (probe.phase === 'closed') return;
            if (typeof e.data !== 'string' || e.data.length > 1048576) return fail();
            let msg;
            try { msg = JSON.parse(e.data); }
            catch (_) { return fail(); }
            if (!msg || typeof msg.type !== 'string') return fail();
            // A transport reconnect needs a fresh user action and a new grant.
            // Neither a tool proposal nor another session can continue this turn.
            if (msg.type === 'session.started') {
                if (probe.ready || probe.phase !== 'starting') return fail();
                probe.ready = true;
            }
            if (msg.type === 'error' || msg.type === 'session.ended' || msg.type === 'tool.call' ||
                msg.type === 'function_call' || msg.type === 'response.function_call_arguments.done') return fail();
            if (msg.type === 'input_transcript.added') {
                if (typeof msg.item?.text !== 'string' || probe.input || probe.phase !== 'listening') return fail();
                probe.partial += msg.item.text;
                if (probe.partial.length > 160) return fail();
            }
            if (msg.type === 'delegation.created' && msg.item?.target === 'client' && msg.item?.id) {
                if (probe.phase === 'starting') return fail();
                probe.handoff = true;
            }
            if (msg.type === 'turn.done' && msg.turn?.role === 'user') {
                const text = msg.turn.transcript;
                if (typeof text !== 'string' || !text.trim() || text.length > 160 || probe.input)
                    return fail();
                // Only the fixed synthetic handoff can precede a late final. Extra
                // words invalidate the reply even if the write already completed.
                if (probe.phase !== 'listening' && (probe.phase === 'starting' || source === 'mic' ||
                    !probe.handoff || text.trim().toLowerCase() !== probe.partial.trim().toLowerCase())) return fail();
                if (probe.partial && !words(text).startsWith(words(probe.partial))) return fail();
                probe.input = text;
            }
            if (probe.phase === 'playing') return;
            // A short initial acknowledgment can precede the actual confirmation.
            // Preserve earlier turns. Never verify a partial or truncated sentence.
            if (msg.type === 'output_transcript.added' && msg.item?.text) {
                if (typeof msg.item.text !== 'string' || msg.item.text.length > 256) return fail();
                lastActivity = performance.now();
                if (probe.phase !== 'reply') {
                    earlyPartial = true;
                    return;
                }
                partialReply += msg.item.text;
                probe.output = probe.finished + partialReply;
            }
            if (msg.type === 'turn.done' && msg.turn?.role === 'assistant') {
                const text = msg.turn.transcript;
                if (typeof text !== 'string' || !text.trim() || text.length > 256) return fail();
                lastActivity = performance.now();
                if (probe.phase !== 'reply') {
                    earlyPartial = false;
                    earlyFinal = true;
                    return;
                }
                // A later final must not overwrite a contradictory delta from the same buffer.
                if (partialReply && (!words(text).startsWith(words(partialReply)) ||
                        /[^a-zA-Z ,.!'’\n\u00a0\u202f\u2013\u2014-]/.test(partialReply))) {
                    probe.conflict = true;
                    // Only record structural flags from the first disagreement.
                    // These flags are never used to authorize audio or actions.
                    if (source === 'sample') probe.disagreement ??= [
                        partialReply.includes('?'),
                        words(text).replaceAll(' ', '').startsWith(words(partialReply).replaceAll(' ', '')),
                        words(partialReply).length > words(text).length
                    ];
                }
                partialReply = '';
                probe.finished = (probe.finished + ' ' + text).trim();
                probe.output = probe.finished;
            }
            if (probe.output.length > 256) fail();
        };
        await peer.setLocalDescription(await peer.createOffer());
        for (let n=0;n<35 && peer.iceGatheringState!=='complete';n++) await new Promise(r=>setTimeout(r,40));
        if (probe.phase === 'starting' && !document.hidden) probe.offer = peer.localDescription.sdp;
    }
}
