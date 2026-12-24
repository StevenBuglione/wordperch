package com.wordperch.app;

import android.app.Activity;
import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioDeviceCallback;
import android.media.AudioDeviceInfo;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.audiofx.AcousticEchoCanceler;
import android.media.audiofx.AudioEffect;
import android.media.audiofx.AutomaticGainControl;
import android.media.audiofx.NoiseSuppressor;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import java.util.ArrayList;
import java.util.List;

final class VoiceRoute {
    private final Activity activity;
    private final AudioManager audio;
    private final Runnable lost;
    private final Runnable moved;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final List<AudioEffect> effects = new ArrayList<>();
    private final AudioDeviceCallback devices = new AudioDeviceCallback() {
        @Override public void onAudioDevicesAdded(AudioDeviceInfo[] added) { choose(); }
        @Override public void onAudioDevicesRemoved(AudioDeviceInfo[] removed) { choose(); }
    };
    private AudioFocusRequest focus;
    private boolean open;
    private boolean headset;
    private int chosen;
    private int modeBefore;
    private int volumeBefore;
    private boolean speakerBefore;

    VoiceRoute(Activity activity, Runnable lost, Runnable moved) {
        this.activity = activity;
        this.lost = lost;
        this.moved = moved;
        audio = (AudioManager) activity.getSystemService(Context.AUDIO_SERVICE);
    }

    static AudioAttributes attributes(boolean conversation) {
        return new AudioAttributes.Builder()
                .setUsage(conversation ? AudioAttributes.USAGE_VOICE_COMMUNICATION : AudioAttributes.USAGE_ASSISTANT)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build();
    }

    boolean isOpen() {
        return open;
    }

    void open() {
        if (open) return;
        open = true;
        modeBefore = audio.getMode();
        volumeBefore = activity.getVolumeControlStream();
        speakerBefore = speakerOn();
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
                .setAudioAttributes(attributes(true))
                .setOnAudioFocusChangeListener(change -> {
                    if (open && (change == AudioManager.AUDIOFOCUS_LOSS
                            || change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT)) lost.run();
                }, main)
                .build();
        audio.requestAudioFocus(focus);
        audio.setMode(AudioManager.MODE_IN_COMMUNICATION);
        activity.setVolumeControlStream(AudioManager.STREAM_VOICE_CALL);
        chosen = 0;
        audio.registerAudioDeviceCallback(devices, main);
        choose();
    }

    void close() {
        if (!open) return;
        open = false;
        audio.unregisterAudioDeviceCallback(devices);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            audio.clearCommunicationDevice();
        } else {
            useHeadset(false);
            useSpeaker(speakerBefore);
        }
        audio.setMode(modeBefore);
        activity.setVolumeControlStream(volumeBefore);
        audio.abandonAudioFocusRequest(focus);
        focus = null;
    }

    void improve(int session) {
        plain();
        if (AcousticEchoCanceler.isAvailable()) use(AcousticEchoCanceler.create(session));
        if (NoiseSuppressor.isAvailable()) use(NoiseSuppressor.create(session));
        if (AutomaticGainControl.isAvailable()) use(AutomaticGainControl.create(session));
    }

    void plain() {
        for (AudioEffect effect : effects) effect.release();
        effects.clear();
    }

    private void use(AudioEffect effect) {
        if (effect == null) return;
        try { effect.setEnabled(true); } catch (IllegalStateException unavailable) { }
        effects.add(effect);
    }

    private static int preference(int type) {
        switch (type) {
            case AudioDeviceInfo.TYPE_BLE_HEADSET:
            case AudioDeviceInfo.TYPE_HEARING_AID:
            case AudioDeviceInfo.TYPE_BLUETOOTH_SCO: return 3;
            case AudioDeviceInfo.TYPE_WIRED_HEADSET:
            case AudioDeviceInfo.TYPE_WIRED_HEADPHONES:
            case AudioDeviceInfo.TYPE_USB_HEADSET: return 2;
            case AudioDeviceInfo.TYPE_BUILTIN_SPEAKER: return 1;
            default: return 0;
        }
    }

    private void choose() {
        if (!open) return;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            AudioDeviceInfo best = null;
            for (AudioDeviceInfo device : audio.getAvailableCommunicationDevices()) {
                int rank = preference(device.getType());
                if (rank > 0 && (best == null || rank > preference(best.getType()))) best = device;
            }
            if (best != null) audio.setCommunicationDevice(best);
            if (best != null) settled(preference(best.getType()));
            return;
        }
        int best = 0;
        for (AudioDeviceInfo device : audio.getDevices(AudioManager.GET_DEVICES_OUTPUTS)) {
            best = Math.max(best, preference(device.getType()));
        }
        useHeadset(best == 3 && audio.isBluetoothScoAvailableOffCall());
        useSpeaker(best < 2);
        settled(best);
    }

    private void settled(int kind) {
        if (chosen != 0 && chosen != kind) moved.run();
        chosen = kind;
    }

    @SuppressWarnings("deprecation")
    private boolean speakerOn() {
        return audio.isSpeakerphoneOn();
    }

    @SuppressWarnings("deprecation")
    private void useSpeaker(boolean on) {
        audio.setSpeakerphoneOn(on);
    }

    @SuppressWarnings("deprecation")
    private void useHeadset(boolean on) {
        if (on == headset) return;
        headset = on;
        if (on) audio.startBluetoothSco(); else audio.stopBluetoothSco();
        audio.setBluetoothScoOn(on);
    }
}
