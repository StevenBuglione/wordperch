// The WebRTC receiver is connected only to this node. Its output is silence until
// the host verifies both the bookmark and the complete confirmation transcript.
// Only incoming playback enters this short buffer. No audio leaves the worklet
// except through its speaker output. It accepts a single reply per session.
class WordPerchReply extends AudioWorkletProcessor {
    constructor() {
        super();
        this.samples = new Float32Array(22 * sampleRate);
        this.state = 'idle';
        this.end = this.cursor = 0;
        this.port.onmessage = ({data}) => {
            if (data === 'begin' && this.state === 'idle') {
                this.state = 'waiting';
            } else if (data === 'release' && this.state === 'waiting' && this.end > 0) {
                this.state = 'playing';
            } else {
                this.finish(data === 'stop' ? 'stopped' : 'failed');
            }
        };
    }

    finish(event) {
        this.state = 'closed';
        this.samples.fill(0);
        this.port.postMessage(event);
    }

    process(inputs, outputs) {
        const input = inputs[0]?.[0];
        const output = outputs[0][0];
        output.fill(0);
        if (this.state === 'waiting' && input) {
            // Skip transport silence before speech. Keep pauses between words.
            if (!this.end && !input.some(x => Math.abs(x) > 0.001)) return true;
            if (this.end + input.length > this.samples.length) {
                this.finish('failed');
                return false;
            }
            this.samples.set(input, this.end);
            this.end += input.length;
        } else if (this.state === 'playing') {
            // Freeze the end at release. No later speech can join this reply.
            const count = Math.min(output.length, this.end - this.cursor);
            for (let i = 0; i < count; i++) {
                output[i] = this.samples[this.cursor];
                this.samples[this.cursor++] = 0;
            }
            if (this.cursor === this.end) this.finish('played');
        }
        return this.state !== 'closed';
    }
}
registerProcessor('wordperch-reply', WordPerchReply);
