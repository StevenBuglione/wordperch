package com.wordperch.app;

import android.content.Context;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import android.speech.tts.Voice;
import io.flutter.plugin.common.BinaryMessenger;
import io.flutter.plugin.common.MethodCall;
import io.flutter.plugin.common.MethodChannel;
import java.io.File;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import java.util.Set;

final class SpeechBridge extends UtteranceProgressListener {
    private final Handler main = new Handler(Looper.getMainLooper());
    private final MethodChannel events;
    private final Context context;
    private final List<MethodChannel.Result> requests = new ArrayList<>();
    private TextToSpeech engine;
    private int openings;
    private MethodCall active;
    private boolean ready, failed, closed, retried, warms;
    private String warming, warmed;
    private long used;
    private final Set<Integer> turns = new HashSet<>();
    private static final long STAYS_WARM = 5 * 60_000;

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
                    retried = false;
                    result.success(Boolean.TRUE.equals(call.argument("words")) ? true : null);
                    renew();
                    prepare();
                    return;
                case "follow":
                    result.success(follow(call));
                    return;
                case "warm":
                    warming = call.argument("voice");
                    warms = true;
                    result.success(null);
                    renew();
                    prepare();
                    return;
                default: result.notImplemented();
            }
        });
    }

    private void renew() {
        if (!failed) return;
        failed = false;
        restart();
    }

    private void restart() {
        ready = false;
        warmed = null;
        TextToSpeech old = engine;
        engine = null;
        if (old != null) old.shutdown();
    }

    private void prepare() {
        if (engine == null && !failed) {
            try {
                int opening = ++openings;
                engine = new TextToSpeech(context, status -> main.post(() -> {
                    if (closed || opening != openings) return;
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
        if (active != null) {
            if (!started) begin();
        } else if (warms) {
            warm();
        }
    }

    private boolean choose(String chosen, boolean local, boolean words) {
        if (chosen != null || local) {
            for (Voice v : available()) {
                if (chosen != null && !chosen.equals(v.getName())) continue;
                if (engine.setVoice(v) == TextToSpeech.SUCCESS && v.equals(engine.getVoice())) return true;
                break;
            }
            if (local) return false;
        }
        engine.setLanguage(Locale.getDefault());
        Voice usual = words ? engine.getVoice() : null;
        if (usual != null && usual.isNetworkConnectionRequired()) {
            List<Voice> own = available();
            if (!own.isEmpty()) engine.setVoice(own.get(0));
        }
        return true;
    }

    private void begin() {
        started = true;
        int turn = active.argument("turn");
        turns.add(turn);
        try {
            if (!ready) { finish(name(turn), false); return; }
            boolean words = Boolean.TRUE.equals(active.argument("words"));
            if (!choose(active.argument("voice"), Boolean.TRUE.equals(active.argument("local")), words)) {
                finish(name(turn), false);
                return;
            }
            Number rate = active.argument("rate");
            engine.setSpeechRate(rate.floatValue());
            String text = active.argument("text");
            if (engine.speak(text, TextToSpeech.QUEUE_FLUSH, new Bundle(), name(turn)) != TextToSpeech.SUCCESS) {
                if (words && !retried) {
                    retried = true;
                    started = false;
                    restart();
                    prepare();
                } else {
                    finish(name(turn), false);
                }
                return;
            }
            warmed = active.argument("voice");
            used = SystemClock.elapsedRealtime();
            queue(active);
        } catch (RuntimeException ex) { finish(name(turn), false); }
    }

    private void queue(MethodCall call) {
        Map<String, Object> next = call.argument("next");
        if (next == null || !ready) return;
        int turn = (Integer) next.get("turn");
        turns.add(turn);
        if (engine.speak((String) next.get("text"), TextToSpeech.QUEUE_ADD, new Bundle(), name(turn))
            != TextToSpeech.SUCCESS) turns.remove(turn);
    }

    private boolean follow(MethodCall call) {
        int turn = call.argument("turn");
        if (!turns.contains(turn)) return false;
        active = call;
        started = true;
        used = SystemClock.elapsedRealtime();
        try { queue(call); } catch (RuntimeException ignored) { }
        return true;
    }

    private void warm() {
        warms = false;
        if (!ready || !turns.isEmpty()) return;
        boolean same = used > 0 && Objects.equals(warmed, warming);
        if (same && SystemClock.elapsedRealtime() - used < STAYS_WARM) return;
        try {
            choose(warming, false, true);
            File silent = new File(context.getCacheDir(), "voice-warm.wav");
            if (engine.synthesizeToFile("1", new Bundle(), silent, WARM) != TextToSpeech.SUCCESS) return;
            warmed = warming;
            used = SystemClock.elapsedRealtime();
        } catch (RuntimeException ignored) { }
    }

    private boolean started;
    private static final String WARM = "wp-warm", NAMED = "wp-turn-";
    private static String name(int turn) { return NAMED + turn; }

    private void tell(String id, String event, boolean last, Map<String, Object> info) {
        if (id == null || !id.startsWith(NAMED)) return;
        int turn = Integer.parseInt(id.substring(NAMED.length()));
        main.post(() -> {
            if (closed || !turns.contains(turn)) return;
            if (last) {
                turns.remove(turn);
                if (active != null && turn == (Integer) active.argument("turn")) {
                    active = null;
                    started = false;
                }
            }
            info.put("turn", turn);
            events.invokeMethod(event, info);
        });
    }

    @Override public void onStart(String id) {
        main.post(() -> {
            if (active != null && Boolean.TRUE.equals(active.argument("words")))
                tell(id, "begin", false, new HashMap<>());
        });
    }
    @Override public void onRangeStart(String id, int from, int to, int frame) {
        Map<String, Object> range = new HashMap<>();
        range.put("start", from);
        range.put("end", to);
        tell(id, "word", false, range);
    }
    private void finish(String id, boolean ok) {
        if (WARM.equals(id)) {
            boolean ignored = new File(context.getCacheDir(), "voice-warm.wav").delete();
            return;
        }
        Map<String, Object> status = new HashMap<>();
        status.put("ok", ok);
        tell(id, "done", true, status);
    }
    @Override public void onDone(String id) { finish(id, true); }
    @Override public void onStop(String id, boolean interrupted) { finish(id, false); }
    @SuppressWarnings("deprecation")
    @Override public void onError(String id) { finish(id, false); }
    @Override public void onError(String id, int code) { finish(id, false); }

    private void stop() {
        active = null;
        started = false;
        turns.clear();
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
