package com.wordperch.app;

import android.media.AudioAttributes;
import android.media.MediaDataSource;
import android.media.MediaPlayer;
import android.os.Handler;
import android.os.Looper;
import io.flutter.plugin.common.BinaryMessenger;
import io.flutter.plugin.common.MethodChannel;
import java.util.HashMap;
import java.util.Map;

final class AudioBridge {
    private static final long TICK = 100;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final MethodChannel events;
    private final Runnable tick = this::report;
    private MediaPlayer player;
    private Object turn;

    AudioBridge(BinaryMessenger messenger) {
        events = new MethodChannel(messenger, "wordperch/audio");
        events.setMethodCallHandler((call, result) -> {
            switch (call.method) {
                case "play":
                    byte[] audio = call.argument("audio");
                    stop();
                    turn = call.argument("turn");
                    if (audio != null && start(audio)) {
                        result.success(null);
                    } else {
                        stop();
                        result.error("invalid_audio", null, null);
                    }
                    return;
                case "stop":
                    stop();
                    result.success(null);
                    return;
                default: result.notImplemented();
            }
        });
    }

    private boolean start(byte[] audio) {
        MediaPlayer next = new MediaPlayer();
        player = next;
        try {
            next.setAudioAttributes(new AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                .build());
            next.setDataSource(new Bytes(audio));
            next.setOnPreparedListener(ready -> {
                if (ready != player) return;
                ready.start();
                main.postDelayed(tick, TICK);
            });
            next.setOnCompletionListener(ended -> finish(ended, true));
            next.setOnErrorListener((failed, what, extra) -> {
                finish(failed, false);
                return true;
            });
            next.prepareAsync();
            return true;
        } catch (RuntimeException failure) {
            return false;
        }
    }

    private void report() {
        if (player == null) return;
        int length = player.getDuration();
        if (length > 0) {
            Map<String, Object> progress = new HashMap<>();
            progress.put("turn", turn);
            int at = player.getCurrentPosition();
            progress.put("at", at);
            progress.put("fraction", (double) at / length);
            events.invokeMethod("progress", progress);
        }
        main.postDelayed(tick, TICK);
    }

    private void finish(MediaPlayer finished, boolean ok) {
        if (finished != player) return;
        Map<String, Object> status = new HashMap<>();
        status.put("turn", turn);
        status.put("ok", ok);
        stop();
        events.invokeMethod("done", status);
    }

    private void stop() {
        main.removeCallbacks(tick);
        MediaPlayer previous = player;
        player = null;
        if (previous != null) previous.release();
    }

    void dispose() {
        events.setMethodCallHandler(null);
        stop();
    }

    private static final class Bytes extends MediaDataSource {
        private final byte[] audio;

        Bytes(byte[] audio) { this.audio = audio; }

        @Override public int readAt(long position, byte[] buffer, int offset, int size) {
            if (position >= audio.length) return -1;
            int count = (int) Math.min(size, audio.length - position);
            System.arraycopy(audio, (int) position, buffer, offset, count);
            return count;
        }

        @Override public long getSize() { return audio.length; }

        @Override public void close() {}
    }
}
