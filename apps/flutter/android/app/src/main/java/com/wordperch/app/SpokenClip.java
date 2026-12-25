package com.wordperch.app;

import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioTimestamp;
import android.media.AudioTrack;
import android.os.Handler;
import java.io.BufferedInputStream;
import java.io.DataInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

final class SpokenClip {
    interface Listener {
        void begun();
        void word(int start, int end);
        void done(boolean ok);
    }

    final String text, voice;
    final float rate;
    final File file;
    private final List<int[]> told = new ArrayList<>();
    private List<int[]> words = new ArrayList<>();
    private int hertz, encoding, channels;
    boolean made;

    SpokenClip(String text, float rate, String voice, File file) {
        this.text = text;
        this.rate = rate;
        this.voice = voice;
        this.file = file;
    }

    void format(int hertz, int encoding, int channels) {
        this.hertz = hertz;
        this.encoding = encoding;
        this.channels = channels;
    }

    void range(int first, int second, int third) {
        told.add(new int[] {first, second, third});
    }

    boolean finish() {
        words = ordered(0, 1, 2);
        if (words == null) words = ordered(1, 2, 0);
        if (words == null) words = new ArrayList<>();
        made = hertz > 0 && encoding == AudioFormat.ENCODING_PCM_16BIT && file.length() > HEADER;
        return made;
    }

    private List<int[]> ordered(int start, int end, int frame) {
        List<int[]> list = new ArrayList<>();
        int from = 0, at = 0;
        for (int[] one : told) {
            int[] word = {one[start], one[end], one[frame]};
            if (word[0] < from || word[1] <= word[0] || word[1] > text.length() || word[2] < at) return null;
            from = word[0];
            at = word[2];
            list.add(word);
        }
        return list;
    }

    boolean says(String wanted, float rate, String voice) {
        return this.rate == rate && Objects.equals(this.voice, voice)
            && (text.equals(wanted) || made && frameOf(wanted) > 0);
    }

    private int frameOf(String wanted) {
        if (wanted.isEmpty() || !text.endsWith(wanted)) return 0;
        int from = text.length() - wanted.length();
        for (int[] word : words) if (word[0] == from) return word[2];
        return 0;
    }

    private static final int HEADER = 44, STEP = 15;
    private static final long UNSURE = 400, LATE = 150, STUCK = 1500;
    private Playing playing;

    void play(String wanted, Handler work, Listener listener) {
        stop();
        playing = new Playing(wanted, work, listener);
        playing.start();
    }

    void stop() {
        if (playing != null) playing.stop();
        playing = null;
    }

    private final class Playing implements Runnable {
        private final Handler work;
        private final Listener listener;
        private final int skipped, from, frame;
        private final AudioTimestamp stamp = new AudioTimestamp();
        private AudioTrack track;
        private volatile boolean closed;
        private volatile long total = -1;
        private boolean begun;
        private int next;
        private long since, moved, last;

        Playing(String wanted, Handler work, Listener listener) {
            this.work = work;
            this.listener = listener;
            skipped = text.equals(wanted) ? 0 : frameOf(wanted);
            from = text.length() - wanted.length();
            frame = 2 * channels;
            while (next < words.size() && words.get(next)[0] < from) next++;
        }

        void start() {
            try {
                int mask = channels == 1 ? AudioFormat.CHANNEL_OUT_MONO : AudioFormat.CHANNEL_OUT_STEREO;
                int least = AudioTrack.getMinBufferSize(hertz, mask, encoding);
                track = new AudioTrack.Builder()
                    .setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build())
                    .setAudioFormat(new AudioFormat.Builder().setSampleRate(hertz).setEncoding(encoding)
                        .setChannelMask(mask).build())
                    .setBufferSizeInBytes(Math.max(least, hertz * frame / 4))
                    .build();
                track.play();
            } catch (RuntimeException ex) {
                work.post(() -> end(false));
                return;
            }
            since = moved = now();
            AudioTrack out = track;
            new Thread(() -> write(out), "voice-clip").start();
            work.post(this);
        }

        private void write(AudioTrack out) {
            long written = 0;
            try (DataInputStream in = new DataInputStream(new BufferedInputStream(new FileInputStream(file)))) {
                long skip = HEADER + (long) skipped * frame;
                while (skip > 0) {
                    long passed = in.skip(skip);
                    if (passed <= 0) throw new IOException();
                    skip -= passed;
                }
                byte[] part = new byte[2048 * frame];
                for (int read; !closed && (read = in.read(part)) > 0; ) written += put(out, part, read);
                total = written / frame;
                put(out, new byte[(out.getBufferSizeInFrames() + 1) * frame], (out.getBufferSizeInFrames() + 1) * frame);
            } catch (IOException | IllegalStateException ex) {
                total = written / frame;
            }
        }

        private int put(AudioTrack out, byte[] part, int size) throws IOException {
            int at = 0;
            while (at < size && !closed) {
                int taken = out.write(part, at, size - at);
                if (taken < 0) throw new IOException();
                at += taken;
            }
            return at;
        }

        private long heard() {
            long head = track.getPlaybackHeadPosition() & 0xffffffffL;
            if (track.getTimestamp(stamp) && stamp.framePosition > 0) {
                long since = Math.max(0, System.nanoTime() - stamp.nanoTime);
                return Math.min(head, stamp.framePosition + since * hertz / 1_000_000_000L);
            }
            return now() - since < UNSURE ? 0 : Math.max(0, head - hertz * LATE / 1000);
        }

        @Override public void run() {
            if (closed) return;
            long at;
            try { at = heard(); } catch (IllegalStateException ex) { end(false); return; }
            if (at > 0 && !begun) {
                begun = true;
                listener.begun();
            }
            for (; !closed && at > 0 && next < words.size() && words.get(next)[2] - skipped <= at; next++) {
                listener.word(words.get(next)[0] - from, words.get(next)[1] - from);
            }
            if (closed) return;
            if (at != last) moved = now();
            last = at;
            boolean stuck = now() - moved > STUCK;
            if (total >= 0 && (at >= total || stuck) || total < 0 && now() - moved > 4 * STUCK) {
                end(at > 0);
            } else {
                work.postDelayed(this, STEP);
            }
        }

        private void end(boolean ok) {
            if (closed) return;
            stop();
            listener.done(ok);
        }

        void stop() {
            closed = true;
            work.removeCallbacks(this);
            AudioTrack old = track;
            track = null;
            if (old == null) return;
            try {
                old.pause();
                old.flush();
            } catch (IllegalStateException ignored) { }
            old.release();
        }

        private long now() { return android.os.SystemClock.elapsedRealtime(); }
    }
}
