package com.wordperch.app;

import android.content.Context;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import android.speech.tts.Voice;
import io.flutter.plugin.common.BinaryMessenger;
import io.flutter.plugin.common.MethodCall;
import io.flutter.plugin.common.MethodChannel;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/** A lazy single-utterance bridge. Only the current Flutter reader can speak. */
final class SpeechBridge extends UtteranceProgressListener {
    private final Handler main = new Handler(Looper.getMainLooper());
    private final MethodChannel events;
    private final Context context;
    private final List<MethodChannel.Result> requests = new ArrayList<>();
    private TextToSpeech engine;
    private MethodCall active;
    private boolean ready, failed, closed;

    SpeechBridge(Context context, BinaryMessenger messenger) {
        this.context = context.getApplicationContext();
        events = new MethodChannel(messenger, "wordperch/speech");
        events.setMethodCallHandler((call, result) -> {
            switch (call.method) {
                case "stop":
                    stop();
                    result.success(null);
                    return;
                case "voices":
                    requests.add(result);
                    prepare();
                    return;
                case "speak":
                    stop();
                    active = call;
                    result.success(null);
                    prepare();
                    return;
                default: result.notImplemented();
            }
        });
    }

    private void prepare() {
        if (engine == null && !failed) {
            try {
                engine = new TextToSpeech(context, status -> main.post(() -> {
                    if (closed) return;
                    ready = status == TextToSpeech.SUCCESS;
                    failed = !ready;
                    if (ready) engine.setOnUtteranceProgressListener(this);
                    flush();
                }));
            } catch (RuntimeException ex) {
                failed = true;
                flush();
            }
        } else if (ready || failed) {
            flush();
        }
    }

    private List<Voice> available() {
        List<Voice> list = new ArrayList<>();
        if (!ready) return list;
        Locale locale = Locale.getDefault();
        Set<Voice> all = engine.getVoices();
        if (all != null) for (Voice v : all) {
            if (v.isNetworkConnectionRequired() || !v.getLocale().getLanguage().equals(locale.getLanguage())) continue;
            if (v.getFeatures() != null && v.getFeatures().contains(TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED)) continue;
            list.add(v);
        }
        list.sort(Comparator.<Voice, Boolean>comparing(v -> !v.getLocale().equals(locale))
            .thenComparingInt(v -> -v.getQuality()).thenComparing(Voice::getName));
        return list;
    }

    private void flush() {
        List<Map<String, String>> rows = new ArrayList<>();
        if (!requests.isEmpty()) {
            Map<String, Integer> counts = new HashMap<>();
            try {
                for (Voice v : available()) {
                    String language = v.getLocale().getDisplayName();
                    Map<String, String> row = new HashMap<>();
                    row.put("id", v.getName());
                    row.put("language", language);
                    row.put("name", "Voice " + counts.merge(language, 1, Integer::sum));
                    rows.add(row);
                }
            } catch (RuntimeException ex) { rows.clear(); }
            for (MethodChannel.Result request : requests) request.success(rows);
            requests.clear();
        }
        if (active == null || started) return;
        started = true;
        try {
            String chosen = active.argument("voice");
            boolean local = Boolean.TRUE.equals(active.argument("local"));
            if (!ready) { finish(id(), false); return; }
            if (chosen != null || local) {
                Voice match = null;
                for (Voice v : available()) {
                    if (chosen == null || chosen.equals(v.getName())) { match = v; break; }
                }
                boolean selected = match != null && engine.setVoice(match) == TextToSpeech.SUCCESS
                    && match.equals(engine.getVoice());
                if (!selected && local) { finish(id(), false); return; }
                if (!selected) engine.setLanguage(Locale.getDefault());
            } else {
                engine.setLanguage(Locale.getDefault());
            }
            Number rate = active.argument("rate");
            engine.setSpeechRate(rate.floatValue());
            String text = active.argument("text");
            if (engine.speak(text, TextToSpeech.QUEUE_FLUSH, new Bundle(), id()) != TextToSpeech.SUCCESS)
                finish(id(), false);
        } catch (RuntimeException ex) { finish(id(), false); }
    }

    private boolean started;
    private String id() { return active == null ? "" : "wp-" + active.argument("turn"); }
    private Map<String, Object> event() {
        Map<String, Object> info = new HashMap<>();
        info.put("turn", active.argument("turn"));
        return info;
    }
    @Override public void onStart(String id) {}
    @Override public void onRangeStart(String id, int from, int to, int frame) {
        main.post(() -> {
            if (active == null || !id.equals(id())) return;
            Map<String, Object> range = event();
            range.put("start", from);
            range.put("end", to);
            events.invokeMethod("word", range);
        });
    }
    private void finish(String id, boolean ok) {
        main.post(() -> {
            if (active == null || !id.equals(id())) return;
            Map<String, Object> status = event();
            active = null;
            started = false;
            status.put("ok", ok);
            events.invokeMethod("done", status);
        });
    }
    @Override public void onDone(String id) { finish(id, true); }
    @Override public void onStop(String id, boolean interrupted) { finish(id, false); }
    @SuppressWarnings("deprecation")
    @Override public void onError(String id) { finish(id, false); }
    @Override public void onError(String id, int code) { finish(id, false); }

    private void stop() {
        active = null;
        started = false;
        if (ready) engine.stop();
    }
    void dispose() {
        closed = true;
        events.setMethodCallHandler(null);
        stop();
        for (MethodChannel.Result request : requests) request.success(new ArrayList<>());
        requests.clear();
        if (engine != null) engine.shutdown();
    }
}
