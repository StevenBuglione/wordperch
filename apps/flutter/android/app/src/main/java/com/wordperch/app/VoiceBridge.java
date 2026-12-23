package com.wordperch.app;

import android.Manifest;
import android.app.Activity;
import android.content.pm.PackageManager;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import io.flutter.plugin.common.BinaryMessenger;
import io.flutter.plugin.common.MethodCall;
import io.flutter.plugin.common.MethodChannel;
import java.util.HashMap;
import java.util.Map;

/** The reader's microphone from hear until stopHearing. No audio files or background capture. */
final class VoiceBridge {
    static final int PERMISSION = 7041;
    private static final int RATE = 48000;
    private final Activity activity;
    private final MethodChannel channel;
    private final VoiceSpeaker speaker;
    private final VoiceRoute route;
    private volatile AudioRecord microphone;
    private MethodChannel.Result pending;
    private boolean prompting;
    private int turn;

    VoiceBridge(Activity activity, BinaryMessenger messenger) {
        this.activity = activity;
        channel = new MethodChannel(messenger, "wordperch/voice");
        route = new VoiceRoute(activity, this::lose, () -> channel.invokeMethod("moved", idMap(turn)));
        speaker = new VoiceSpeaker(route::isOpen, id -> {
            settle();
            channel.invokeMethod("drained", idMap(id));
        });
        channel.setMethodCallHandler(this::call);
    }

    private static Map<String, Object> idMap(int id) {
        Map<String, Object> values = new HashMap<>();
        values.put("id", id);
        return values;
    }

    private void call(MethodCall call, MethodChannel.Result result) {
        switch (call.method) {
            case "hear":
                closeMicrophone();
                if (prompting) { result.success("closed"); return; }
                turn = call.argument("id");
                if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO)
                        == PackageManager.PERMISSION_GRANTED) {
                    result.success(opened(turn));
                } else {
                    prompting = true;
                    pending = result;
                    activity.requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, PERMISSION);
                }
                return;
            case "stopHearing": stopHearing(); break;
            case "play":
                speaker.write(call.argument("id"), call.argument("pcm"));
                result.success(speaker.delay());
                return;
            case "silence": speaker.stop(); settle(); break;
            case "release": stop(); break;
            default: result.notImplemented(); return;
        }
        result.success(null);
    }

    void permission(boolean granted) {
        prompting = false;
        MethodChannel.Result waiting = pending;
        pending = null;
        if (waiting != null) waiting.success(granted ? opened(turn) : "refused");
    }

    private Object opened(int id) {
        return listen(id) ? (Object) true : "failed";
    }

    private boolean listen(int id) {
        try {
            route.open();
            int min = AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO,
                    AudioFormat.ENCODING_PCM_16BIT);
            AudioRecord mic = new AudioRecord(MediaRecorder.AudioSource.VOICE_COMMUNICATION, RATE,
                    AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, Math.max(min, RATE * 2 / 5));
            microphone = mic;
            route.improve(mic.getAudioSessionId());
            mic.startRecording();
            if (mic.getRecordingState() != AudioRecord.RECORDSTATE_RECORDING) {
                stopHearing();
                return false;
            }
            new Thread(() -> read(mic, id), "wordperch-voice-mic").start();
            return true;
        } catch (RuntimeException unavailable) {
            stopHearing();
            return false;
        }
    }

    private void read(AudioRecord mic, int id) {
        short[] samples = new short[RATE / 50];
        try {
            while (microphone == mic) {
                int count = mic.read(samples, 0, samples.length);
                if (count < 2) break;
                // Average adjacent 48 kHz samples into 24 kHz mono S16LE.
                byte[] pcm = new byte[count & ~1];
                for (int i = 0; i < pcm.length; i += 2) {
                    int mean = (samples[i] + samples[i + 1]) / 2;
                    pcm[i] = (byte) mean;
                    pcm[i + 1] = (byte) (mean >> 8);
                }
                activity.runOnUiThread(() -> {
                    if (microphone != mic) return;
                    Map<String, Object> data = idMap(id);
                    data.put("pcm", pcm);
                    channel.invokeMethod("chunk", data);
                });
            }
        } catch (IllegalStateException stopped) {
            // Closing the microphone releases a blocking read.
        } finally {
            activity.runOnUiThread(() -> { if (microphone == mic) lose(); });
        }
    }

    private void lose() {
        boolean heard = microphone != null;
        int id = turn;
        stopHearing();
        if (heard) channel.invokeMethod("lost", idMap(id));
    }

    private void settle() {
        if (microphone == null && !speaker.isBusy()) route.close();
    }

    private void stopHearing() {
        closeMicrophone();
        settle();
    }

    private void closeMicrophone() {
        if (pending != null) { pending.success("closed"); pending = null; }
        AudioRecord old = microphone;
        microphone = null;
        route.plain();
        if (old != null) {
            try { old.stop(); } catch (IllegalStateException ignored) { }
            old.release();
        }
    }

    void stop() {
        stopHearing();
        speaker.stop();
        settle();
    }

    void dispose() {
        stop();
        channel.setMethodCallHandler(null);
    }
}
