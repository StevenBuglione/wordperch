// A local RTCPeerConnection for the offline lab only. A short tone stands in for
// a spoken response, so the same browser media and teardown checks can run offline.
async offer => {
    const context = new AudioContext();
    await context.resume();
    const out = context.createMediaStreamDestination();
    const peer = new RTCPeerConnection({iceServers:[]});
    peer.addTrack(out.stream.getAudioTracks()[0],out.stream);
    peer.ondatachannel = ev => {
        const data = ev.channel;
        const send = payload => data.send(JSON.stringify(payload));
        data.onopen = () => send({type:'session.started'});
        data.onclose = () => { peer.close(); context.close(); };
        function playTone(duration) {
            const tone = context.createOscillator();
            tone.connect(out);
            tone.start();
            tone.stop(context.currentTime + duration);
        }
        window.testProgress = () => send({type:'output_transcript.added', item:{text:'One moment'}});
        window.testProgressEnd = () => {
            send({type:'output_transcript.added', item:{text:' please.'}});
            send({type:'turn.done', turn:{role:'assistant', transcript:'One moment please.'}});
            // The WebRTC audio can arrive later than its transcript.
            playTone(0.4);
        };
        window.testSpeak = scenario => {
            playTone(0.6);
            send({type:'turn.done', turn:{role:'assistant', transcript:'Sure, adding it now.'}});
            // Hold the final turn past the old fixed delay and send a delta before it.
            setTimeout(() => {
                playTone(0.5);
                send({type:'output_transcript.added', item:{text:scenario === 'conflict'
                    ? 'I have not saved it.' : 'Done — I’ve saved'}});
                // 'late' completes the confirmation after the host's reply window.
                setTimeout(() => send({type:'turn.done', turn:{role:'assistant',
                    transcript:scenario === 'question' ? 'Done, I’ve saved the bookmark. Anything else?' : 'Done — I’ve saved a\u00a0bookmark.'}}),
                    scenario === 'late' ? 5350 : 350);
            }, 3100);
        };
        window.testPartial = (text = 'Please add a bookmark here.') => send({type:'input_transcript.added', item:{text}});
        window.testHear = (transcript = 'Please add a bookmark here.') => send({type:'turn.done', turn:{role:'user',transcript}});
    };
    await peer.setRemoteDescription({type:'offer',sdp:offer});
    await peer.setLocalDescription(await peer.createAnswer());
    for (let n=0;n<35 && peer.iceGatheringState!=='complete';n++) await new Promise(r=>setTimeout(r,40));
    return peer.localDescription.sdp;
}
