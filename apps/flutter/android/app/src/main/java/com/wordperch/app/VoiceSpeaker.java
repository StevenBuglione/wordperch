package com.wordperch.app;

import android.media.AudioFormat;
import android.media.AudioTimestamp;
import android.media.AudioTrack;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.BooleanSupplier;
import java.util.function.IntConsumer;

/** Write off the UI thread. A cancelled answer can never wake a later turn. */
final class VoiceSpeaker {
    private static final int RATE = 24000;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final BooleanSupplier conversation;
    private final IntConsumer drained;
    private ExecutorService writer;
    private AudioTrack track;
    private volatile int latest;
    private long written;

    VoiceSpeaker(BooleanSupplier conversation, IntConsumer drained) {
        this.conversation = conversation;
        this.drained = drained;
    }

    private AudioTrack openTrack() {
        int min = AudioTrack.getMinBufferSize(RATE, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT);
        AudioTrack opened = new AudioTrack.Builder()
                .setAudioAttributes(VoiceRoute.attributes(conversation.getAsBoolean()))
                .setAudioFormat(new AudioFormat.Builder().setSampleRate(RATE)
                        .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                        .setEncoding(AudioFormat.ENCODING_PCM_16BIT).build())
                .setTransferMode(AudioTrack.MODE_STREAM)
                .setBufferSizeInBytes(Math.max(RATE, min)).build();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) opened.setStartThresholdInFrames(RATE / 25);
        return opened;
    }

    void write(int id, byte[] pcm) {
        latest = id;
        try {
            if (track == null) {
                track = openTrack();
                track.play();
                writer = Executors.newSingleThreadExecutor();
            }
            final AudioTrack out = track;
            final long frames = written += pcm.length / 2;
            writer.execute(() -> {
                try {
                    int count = out.write(pcm, 0, pcm.length);
                    if (count == pcm.length) {
                        main.post(() -> waitUntilPlayed(out, id, frames));
                        return;
                    }
                } catch (IllegalStateException ignored) { }
                main.post(() -> { if (track == out) finish(latest); });
            });
        } catch (RuntimeException unavailable) {
            finish(id);
        }
    }

    private void waitUntilPlayed(AudioTrack out, int id, long frames) {
        if (track != out || id != latest) return;
        if (Integer.toUnsignedLong(out.getPlaybackHeadPosition()) >= frames) {
            finish(id);
        } else {
            main.postDelayed(() -> waitUntilPlayed(out, id, frames), 20);
        }
    }

    private void finish(int id) {
        stop();
        drained.accept(id);
    }

    int delay() {
        AudioTrack out = track;
        AudioTimestamp heard = new AudioTimestamp();
        if (out == null || !out.getTimestamp(heard)) return 0;
        long since = (System.nanoTime() - heard.nanoTime) * RATE / 1_000_000_000L;
        long taken = Integer.toUnsignedLong(out.getPlaybackHeadPosition());
        return (int) Math.max(0, (taken - heard.framePosition - since) * 1000 / RATE);
    }

    boolean isBusy() {
        return track != null;
    }

    void stop() {
        AudioTrack out = track;
        track = null;
        written = 0;
        if (writer != null) { writer.shutdownNow(); writer = null; }
        if (out == null) return;
        try { out.pause(); out.flush(); } catch (IllegalStateException ignored) { }
        out.release();
    }
}
