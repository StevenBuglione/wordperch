package com.wordperch.app;

import android.content.Context;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.SystemClock;
import android.speech.tts.TextToSpeech;
import android.speech.tts.UtteranceProgressListener;
import android.speech.tts.Voice;
import io.flutter.plugin.common.BinaryMessenger;
import io.flutter.plugin.common.MethodCall;
import io.flutter.plugin.common.MethodChannel;
import java.io.File;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import java.util.Set;

final class SpeechBridge extends UtteranceProgressListener {
    private final Handler main = new Handler(Looper.getMainLooper());
    private final HandlerThread thread = new HandlerThread("voice");
    private final Handler work;
    private final MethodChannel events;
    private final Context context;
    private final List<MethodChannel.Result> requests = new ArrayList<>();
    private TextToSpeech engine;
    private int openings;
    private MethodCall active;
    private boolean ready, failed, closed, retried, warms;
    private String warming, warmed;
    private Object chosen;
    private MethodCall wanted;
    private final Deque<SpokenClip> clips = new ArrayDeque<>();
    private SpokenClip playing, awaited;
    private boolean streams, away;
    private static final long LETS_GO = 3_000;
    private final Runnable letGo = this::letGo;
    private static final long ANSWERS = 6_000;
    private final Runnable unanswered = this::unanswered;
    private int sounding;
    private int made;
    private static final int KEPT = 4;
    private long used;
    private final Set<Integer> turns = new HashSet<>();
    private static final long STAYS_WARM = 5 * 60_000;

    SpeechBridge(Context context, BinaryMessenger messenger) {
        this.context = context.getApplicationContext();
        events = new MethodChannel(messenger, "wordperch/speech");
        thread.start();
        work = new Handler(thread.getLooper());
        events.setMethodCallHandler((call, result) -> work.post(() -> handle(call, reply(result))));
        work.post(this::forget);
    }

    private MethodChannel.Result reply(MethodChannel.Result result) {
        return new MethodChannel.Result() {
            @Override public void success(Object value) { main.post(() -> result.success(value)); }
            @Override public void error(String code, String message, Object details) {
                main.post(() -> result.error(code, message, details));
            }
            @Override public void notImplemented() { main.post(result::notImplemented); }
        };
    }

    private void handle(MethodCall call, MethodChannel.Result result) {
        if (closed) return;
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
                expect();
                renew();
                if (!recall()) prepare();
                return;
            case "follow":
                result.success(follow(call));
                return;
            case "warm":
                result.success(null);
                if (away) return;
                warming = call.argument("voice");
                warms = true;
                renew();
                prepare();
                return;
            case "ready":
                result.success(null);
                if (away) return;
                wanted = call;
                renew();
                prepare();
                return;
            default: result.notImplemented();
        }
    }

    void away(boolean now) {
        work.post(() -> {
            away = now;
            leave();
        });
    }

    private void leave() {
        work.removeCallbacks(letGo);
        if (away) work.postDelayed(letGo, LETS_GO);
    }

    private void letGo() {
        if (closed || !away || active != null || !requests.isEmpty()) return;
        openings++;
        warms = false;
        wanted = null;
        restart();
        for (SpokenClip clip : clips) discard(clip);
        clips.clear();
    }

    private void expect() {
        work.removeCallbacks(unanswered);
        if (active != null && sounding != (Integer) active.argument("turn")) work.postDelayed(unanswered, ANSWERS);
    }

    private void unanswered() {
        if (closed || active == null || sounding == (Integer) active.argument("turn")) return;
        int turn = active.argument("turn");
        openings++;
        restart();
        failed = true;
        awaited = null;
        streams = false;
        started = true;
        turns.clear();
        turns.add(turn);
        finish(name(turn), false);
        flush();
    }

    private void renew() {
        if (!failed) return;
        failed = false;
        restart();
    }

    private void restart() {
        ready = false;
        warmed = null;
        chosen = null;
        drop();
        TextToSpeech old = engine;
        engine = null;
        if (old != null) old.shutdown();
    }

    private void prepare() {
        if (engine == null && !failed) {
            try {
                int opening = ++openings;
                engine = new TextToSpeech(context, status -> work.post(() -> {
                    if (closed || opening != openings) return;
                    ready = status == TextToSpeech.SUCCESS;
                    failed = !ready;
                    expect();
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
        String language = Locale.getDefault().getLanguage();
        List<Voice> list = installed();
        list.removeIf(v -> !v.getLocale().getLanguage().equals(language));
        return list;
    }

    private List<Voice> installed() {
        List<Voice> list = new ArrayList<>();
        if (!ready) return list;
        Locale locale = Locale.getDefault();
        Set<Voice> all = engine.getVoices();
        if (all != null) for (Voice v : all) if (onDevice(v)) list.add(v);
        list.sort(Comparator.<Voice>comparingInt(v -> distance(v.getLocale(), locale))
            .thenComparingInt(v -> -v.getQuality()).thenComparing(Voice::getName));
        return list;
    }

    private static boolean onDevice(Voice v) {
        return !v.isNetworkConnectionRequired()
            && (v.getFeatures() == null || !v.getFeatures().contains(TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED));
    }

    private static int distance(Locale voice, Locale reader) {
        if (voice.equals(reader)) return 0;
        if (voice.getLanguage().equals(reader.getLanguage())) return 1;
        return voice.getLanguage().equals("en") ? 2 : 3;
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
        } else if (warms && wanted == null) {
            warm();
        }
        if (wanted != null && ready) {
            MethodCall call = wanted;
            wanted = null;
            warms = false;
            make(call.argument("text"), call.argument("rate"), call.argument("voice"));
        }
    }

    private boolean choose(String name, boolean local, boolean words) {
        Object asked = Arrays.asList(name, local, words, Locale.getDefault());
        if (words && asked.equals(chosen)) return true;
        chosen = null;
        if (!settle(name, local)) return false;
        chosen = asked;
        return true;
    }

    private boolean settle(String name, boolean local) {
        if (name != null || local) {
            for (Voice v : available()) {
                if (name != null && !name.equals(v.getName())) continue;
                if (engine.setVoice(v) == TextToSpeech.SUCCESS && v.equals(engine.getVoice())) return true;
                break;
            }
            if (local) return false;
        }
        engine.setLanguage(Locale.getDefault());
        Voice usual = engine.getVoice();
        if (usual != null && onDevice(usual)) return true;
        List<Voice> own = installed();
        return !own.isEmpty() && engine.setVoice(own.get(0)) == TextToSpeech.SUCCESS;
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
            streams = true;
            warmed = active.argument("voice");
            used = SystemClock.elapsedRealtime();
            queue(active);
        } catch (RuntimeException ex) { finish(name(turn), false); }
    }

    private void queue(MethodCall call) {
        Map<String, Object> next = call.argument("next");
        if (next == null || !ready) return;
        int turn = (Integer) next.get("turn");
        String text = (String) next.get("text");
        if (!streams) {
            if (make(text, call.argument("rate"), call.argument("voice"))) turns.add(turn);
            return;
        }
        turns.add(turn);
        if (engine.speak(text, TextToSpeech.QUEUE_ADD, new Bundle(), name(turn))
            != TextToSpeech.SUCCESS) turns.remove(turn);
    }

    private boolean follow(MethodCall call) {
        int turn = call.argument("turn");
        if (!turns.contains(turn)) return false;
        active = call;
        started = true;
        used = SystemClock.elapsedRealtime();
        expect();
        if (!streams) return recall();
        try { queue(call); } catch (RuntimeException ignored) { }
        return true;
    }

    private boolean recall() {
        if (!Boolean.TRUE.equals(active.argument("words"))) return false;
        SpokenClip clip = clip(active.argument("text"), active.argument("rate"), active.argument("voice"));
        if (clip == null) return false;
        started = true;
        turns.add(active.argument("turn"));
        if (clip.made) play(clip); else awaited = clip;
        return true;
    }

    private SpokenClip clip(String text, Number rate, String voice) {
        for (SpokenClip clip : clips) if (clip.says(text, rate.floatValue(), voice)) return clip;
        return null;
    }

    private boolean make(String text, Number rate, String voice) {
        if (!ready || streams) return false;
        if (clip(text, rate, voice) != null) return true;
        String id = MADE + ++made;
        SpokenClip clip = new SpokenClip(text, rate.floatValue(), voice, new File(context.getCacheDir(), id + ".wav"));
        try {
            if (!choose(voice, false, true)) return false;
            engine.setSpeechRate(clip.rate);
            if (engine.synthesizeToFile(text, new Bundle(), clip.file, id) != TextToSpeech.SUCCESS) return false;
        } catch (RuntimeException ex) { return false; }
        warmed = voice;
        used = SystemClock.elapsedRealtime();
        clips.addFirst(clip);
        while (clips.size() > KEPT) {
            SpokenClip old = clips.removeLast();
            if (old != playing) discard(old);
        }
        return true;
    }

    private void play(SpokenClip clip) {
        MethodCall call = active;
        int turn = call.argument("turn");
        awaited = null;
        sounding = turn;
        playing = clip;
        clip.play(call.argument("text"), work, new SpokenClip.Listener() {
            @Override public void begun() { tell(name(turn), "begin", false, new HashMap<>()); }
            @Override public void word(int start, int end) { onWord(name(turn), start, end); }
            @Override public void done(boolean ok) { finish(name(turn), ok); }
        });
        try { queue(call); } catch (RuntimeException ignored) { }
    }

    private SpokenClip named(String id) {
        for (SpokenClip clip : clips) if (clip.file.getName().equals(id + ".wav")) return clip;
        return null;
    }

    private void complete(String id, boolean ok) {
        SpokenClip clip = named(id);
        if (clip == null) return;
        boolean good = ok && clip.finish();
        if (!good) {
            clips.remove(clip);
            discard(clip);
        }
        if (clip != awaited) return;
        awaited = null;
        if (good) play(clip); else begin();
    }

    private void discard(SpokenClip clip) {
        clip.stop();
        boolean ignored = clip.file.delete();
    }

    private void drop() {
        for (SpokenClip clip : clips) if (!clip.made) discard(clip);
        clips.removeIf(clip -> !clip.made);
    }

    private void forget() {
        File[] old = context.getCacheDir().listFiles((dir, name) -> name.startsWith(MADE));
        if (old != null) for (File file : old) { boolean ignored = file.delete(); }
    }

    private void warm() {
        warms = false;
        if (!ready || !turns.isEmpty()) return;
        boolean same = used > 0 && Objects.equals(warmed, warming);
        if (same && SystemClock.elapsedRealtime() - used < STAYS_WARM) return;
        try {
            if (!choose(warming, false, true)) return;
            File silent = new File(context.getCacheDir(), "voice-warm.wav");
            if (engine.synthesizeToFile("1", new Bundle(), silent, WARM) != TextToSpeech.SUCCESS) return;
            warmed = warming;
            used = SystemClock.elapsedRealtime();
        } catch (RuntimeException ignored) { }
    }

    private boolean started;
    private static final String WARM = "wp-warm", NAMED = "wp-turn-", MADE = "wp-voice-";
    private static String name(int turn) { return NAMED + turn; }

    private void tell(String id, String event, boolean last, Map<String, Object> info) {
        if (id == null || !id.startsWith(NAMED)) return;
        int turn = Integer.parseInt(id.substring(NAMED.length()));
        work.post(() -> {
            if (closed || !turns.contains(turn)) return;
            if (last) {
                turns.remove(turn);
                if (turns.isEmpty()) streams = false;
                if (active != null && turn == (Integer) active.argument("turn")) {
                    active = null;
                    started = false;
                }
            }
            info.put("turn", turn);
            main.post(() -> events.invokeMethod(event, info));
            if (active == null) leave();
        });
    }

    @Override public void onStart(String id) {
        work.post(() -> {
            if (id != null && id.startsWith(NAMED)) sounding = Integer.parseInt(id.substring(NAMED.length()));
            expect();
            if (active != null && Boolean.TRUE.equals(active.argument("words")))
                tell(id, "begin", false, new HashMap<>());
        });
    }
    @Override public void onBeginSynthesis(String id, int hertz, int encoding, int channels) {
        work.post(() -> {
            SpokenClip clip = named(id);
            if (clip != null) clip.format(hertz, encoding, channels);
            expect();
        });
    }
    @Override public void onAudioAvailable(String id, byte[] audio) { work.post(this::expect); }
    @Override public void onRangeStart(String id, int from, int to, int frame) {
        if (id != null && id.startsWith(MADE)) {
            work.post(() -> {
                SpokenClip clip = named(id);
                if (clip != null) clip.range(from, to, frame);
            });
            return;
        }
        onWord(id, from, to);
    }
    private void onWord(String id, int from, int to) {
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
        if (id != null && id.startsWith(MADE)) {
            work.post(() -> {
                complete(id, ok);
                expect();
            });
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
        awaited = null;
        if (playing != null) playing.stop();
        playing = null;
        turns.clear();
        leave();
        if (!streams) return;
        streams = false;
        drop();
        if (ready) engine.stop();
    }
    void dispose() {
        events.setMethodCallHandler(null);
        work.post(() -> {
            closed = true;
            stop();
            for (MethodChannel.Result request : requests) request.success(new ArrayList<>());
            requests.clear();
            for (SpokenClip clip : clips) discard(clip);
            clips.clear();
            if (engine != null) engine.shutdown();
        });
        thread.quitSafely();
    }
}
