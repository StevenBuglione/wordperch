// A fresh, memory-only Web Audio graph for each explicit Talk session.
// Capture starts only inside hear() and lasts until stopHearing(). PCM on the wire is mono, 24 kHz, S16LE.
// Answers play through the same page output, so the browser's echo cancellation takes them out of the microphone.
globalThis.wordperchVoice = function () {
  let epoch = 0, answer = 0, input, speaker, next = 0, disposed = false;
  const playing = new Set();
  // Open the output graph from the Talk gesture for mobile Safari.
  try {
    speaker = new AudioContext();
    speaker.resume().catch(() => {});
  } catch (_) { /* Text still works on devices without an output. */ }

  function stopHearing() {
    ++epoch;
    if (!input) return;
    const { stream, source, processor } = input;
    input = null;
    stream.getTracks().forEach(track => track.stop());
    if (processor) {
      processor.onaudioprocess = null;
      processor.disconnect();
    }
    if (source) source.disconnect();
  }

  async function hear(chunk, lost) {
    stopHearing();
    if (disposed || !speaker) return 'closed';
    const mine = epoch;
    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true, autoGainControl: true }
      });
      if (mine !== epoch) {
        stream.getTracks().forEach(track => track.stop());
        return 'closed';
      }
      input = { stream };
      for (const track of stream.getTracks()) {
        track.onended = () => {
          if (mine !== epoch) return;
          stopHearing();
          if (lost) lost();
        };
      }
      const source = input.source = speaker.createMediaStreamSource(stream);
      const processor = input.processor = speaker.createScriptProcessor(4096, 1, 1);
      const step = speaker.sampleRate / 24000;
      let at = 0;
      processor.onaudioprocess = event => {
        if (mine !== epoch) return;
        const samples = event.inputBuffer.getChannelData(0);
        const bytes = new Uint8Array(2 * Math.ceil(samples.length / step));
        let count = 0;
        for (; at < samples.length; at += step) {
          const from = Math.floor(at);
          const to = Math.min(samples.length, Math.max(from + 1, Math.floor(at + step)));
          let sum = 0;
          for (let j = from; j < to; j++) sum += samples[j];
          const value = Math.max(-1, Math.min(1, sum / (to - from)));
          const n = (value < 0 ? value * 32768 : value * 32767) | 0;
          bytes[count++] = n & 255;
          bytes[count++] = (n >> 8) & 255;
        }
        at -= samples.length;
        chunk(bytes.subarray(0, count));
      };
      source.connect(processor);
      processor.connect(speaker.destination);
      await speaker.resume();
      return mine === epoch || 'closed';
    } catch (problem) {
      if (mine === epoch) stopHearing();
      return problem?.name === 'NotAllowedError' ? 'refused' : String(problem?.name || 'failed').toLowerCase();
    }
  }

  function play(pcm, drained) {
    if (disposed || !speaker || speaker.state === 'closed') return drained();
    const mine = answer;
    const schedule = () => {
      if (mine !== answer) return;
      if (disposed || !speaker || speaker.state !== 'running') return drained();
      const buffer = speaker.createBuffer(1, pcm.byteLength / 2, 24000);
      const output = buffer.getChannelData(0);
      const view = new DataView(pcm.buffer, pcm.byteOffset, pcm.byteLength);
      for (let i = 0; i < output.length; i++) output[i] = view.getInt16(i * 2, true) / 32768;
      const src = speaker.createBufferSource();
      src.buffer = buffer;
      src.connect(speaker.destination);
      src.onended = () => {
        if (playing.delete(src)) drained();
        src.disconnect();
      };
      playing.add(src);
      next = Math.max(next, speaker.currentTime);
      src.start(next);
      next += buffer.duration;
    };
    if (speaker.state === 'running') {
      schedule();
    } else {
      speaker.resume().then(schedule, drained);
    }
  }

  // How long after we hand sound over the reader hears it, as far as the browser can tell.
  function delay() {
    const late = speaker ? speaker.outputLatency || speaker.baseLatency || 0 : 0;
    return Math.min(1000, Math.round(late * 1000));
  }

  function silence() {
    ++answer;
    next = 0;
    const stopping = [...playing];
    playing.clear();
    for (const src of stopping) {
      src.stop();
      src.disconnect();
    }
  }

  function release() {
    disposed = true;
    stopHearing();
    silence();
    if (speaker) speaker.close().catch(() => {});
    speaker = null;
  }

  return { hear, stopHearing, play, delay, silence, release };
};
