package com.wordperch.app;

import android.content.SharedPreferences;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Bundle;
import android.util.Log;
import android.view.View;
import androidx.annotation.NonNull;
import io.flutter.embedding.android.FlutterActivity;
import io.flutter.embedding.engine.FlutterEngine;
import io.flutter.plugin.common.MethodChannel;
import java.io.IOException;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;

public class MainActivity extends FlutterActivity {
    private DictationBridge dictation;
    private SpeechBridge speech;
    private AudioBridge audio;
    private MusicBridge music;
    private ParagraphBridge paragraphs;
    private FilmBridge film;
    private WatchBridge watch;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        View reader = findViewById(FLUTTER_VIEW_ID);
        reader.setDefaultFocusHighlightEnabled(false);
        reader.requestFocus();
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (dictation != null && dictation.handle(request, result, data)) return;
        super.onActivityResult(request, result, data);
    }
    private BiometricsBridge biometrics;
    private DiagnosticsBridge diagnostics;
    private LockBridge lock;
    private NetworkBridge network;
    private DownloadBridge downloads;
    private ReachBridge reach;
    private ScreenBridge screen;
    private VoiceBridge voice;
    private AlertBridge alerts;
    private MethodChannel inbox;

    @Override
    protected void onNewIntent(@NonNull Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        if (inbox != null && "inbox".equals(intent.getStringExtra("wp.open"))) {
            inbox.invokeMethod("open", null);
        }
    }

    @Override
    public void onRequestPermissionsResult(int code, @NonNull String[] permissions, @NonNull int[] results) {
        super.onRequestPermissionsResult(code, permissions, results);
        if (code == AlertBridge.PERMISSION && alerts != null) {
            alerts.permission(results.length == 1 && results[0] == PackageManager.PERMISSION_GRANTED);
        }
        if (code == VoiceBridge.PERMISSION && voice != null) {
            voice.permission(results.length == 1 && results[0] == PackageManager.PERMISSION_GRANTED);
        }
    }

    @Override
    protected void onStart() {
        super.onStart();
        if (speech != null) speech.away(false);
    }

    @Override
    protected void onStop() {
        if (speech != null) speech.away(true);
        if (voice != null) voice.stop();
        if (lock != null) lock.stopped();
        if (film != null) film.stopped();
        if (watch != null) watch.stopped();
        super.onStop();
    }

    private boolean prompting() {
        return biometrics != null && biometrics.getPrompting();
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (lock != null) lock.focusChanged(focused, prompting());
    }

    @Override
    public void cleanUpFlutterEngine(@NonNull FlutterEngine engine) {
        if (dictation != null) dictation.dispose();
        dictation = null;
        if (speech != null) speech.dispose();
        speech = null;
        if (audio != null) audio.dispose();
        audio = null;
        if (music != null) music.dispose();
        music = null;
        if (watch != null) watch.dispose();
        watch = null;
        if (film != null) film.dispose();
        film = null;
        if (paragraphs != null) paragraphs.dispose();
        paragraphs = null;
        if (lock != null) lock.dispose();
        lock = null;
        if (network != null) network.dispose();
        network = null;
        if (downloads != null) downloads.dispose();
        downloads = null;
        if (reach != null) reach.dispose();
        reach = null;
        if (screen != null) screen.dispose();
        screen = null;
        if (diagnostics != null) diagnostics.dispose();
        diagnostics = null;
        if (biometrics != null) biometrics.dispose();
        biometrics = null;
        if (voice != null) voice.dispose();
        voice = null;
        if (alerts != null) alerts.dispose();
        alerts = null;
        if (inbox != null) inbox.setMethodCallHandler(null);
        inbox = null;
        super.cleanUpFlutterEngine(engine);
    }

    private void renewSecrets() {
        for (String name : new String[] {
            "FlutterSecureStorage",
            "FlutterSecureKeyStorage",
            "FlutterSecureStorageConfiguration:FlutterSecureStorage",
        }) {
            getSharedPreferences(name, MODE_PRIVATE).edit().clear().commit();
        }
        try {
            KeyStore keys = KeyStore.getInstance("AndroidKeyStore");
            keys.load(null);
            for (String alias : Collections.list(keys.aliases())) {
                if (alias.startsWith(getPackageName() + ".FlutterSecureStoragePluginKey")) keys.deleteEntry(alias);
            }
        } catch (GeneralSecurityException | IOException unavailable) {
            Log.w("WordPerch", "The old key could not be removed", unavailable);
        }
    }

    private static boolean displayKey(Object key) {
        return key instanceof String && ((String) key).matches("^(adding[.]shown[.]https?://.{1,1024}[.]reader[.].{1,512}|alerts[.](device|language|reader|seen|readDay|remindedDay|book|pref[.]notify[.](newBooks|xray|admin|helpers|quiet|whileReading|reminder))|push[.](state|device|registered)|ui[.]language|films[.]aside|menu[.]beside|signIn[.]openings|welcomed|ai[.]seen|live[.]met|serverName|search[.](recent|found)|chat[.](drafts|place|unread)([.]https?://.{1,1024}[.](reader|display)[.].{1,512})?|notebook[.](hint|unsent|page|steps)[.]https?://.{1,1024}[.](reader|display)[.].{1,512}|notebook[.]pins[.]https?://.{1,1024}[.](reader|display)[.].{1,512}|mode|ask[.]pane|ask[.]pins[.]https?://.{1,1024}[.]reader[.].{1,512}[.].{1,512}|home[.](rows|shape)|appearance[.]v1|fonts[.]kept[.][a-zA-Z0-9_-]{1,186}|saved[.](books|recordings|placesListed|reader|dropped)|a11y[.](motion|solid|bold|detail|ring|follow)|notes[.]waiting|notes[.]lastReader|((cards|notes)[.]waiting|notes[.](drafts|words))[.]https?://.{1,1024}[.](reader|display)[.].{1,512}|places[.]left[.]((heard|finished)[.])?https?://.{1,1024}[.]reader[.].{1,512}|reader[.]waiting[.]https?://.{1,1024}[.]display[.].{1,512}|reader[.]way|reader[.]focusVoice|reader[.]holdHints|reader[.]tvMenu|reader[.]focusStyle[.][0-9a-f]{64}|reader[.]wpm|reader[.](mode|offered)[.].{1,512}[.].{1,512}|listen[.](voice|rate|recordedRate)|music[.]volume|reader[.]themes|reader[.](theme|shade|bold|textScale|font|spacing|paragraphs|indent|hyphens|letters|words|margins|layout|turn|pages|columns|justify|dropCaps|focusWpm|focusTop|focusWords|focusPause|focusFont|focusTried)(@.{1,512})?|reader[.]translateTo|reader[.]pdfView[.].{1,512}|comic[.](direction|layout)@(book|series):.{1,512})$");
    }

    @Override
    public void configureFlutterEngine(@NonNull FlutterEngine engine) {
        super.configureFlutterEngine(engine);
        DiagnosticsBridge.watch(getApplicationContext());
        diagnostics = new DiagnosticsBridge(getApplicationContext(), engine.getDartExecutor().getBinaryMessenger());
        dictation = new DictationBridge(this, engine.getDartExecutor().getBinaryMessenger());
        alerts = new AlertBridge(this, engine.getDartExecutor().getBinaryMessenger());
        inbox = new MethodChannel(engine.getDartExecutor().getBinaryMessenger(), "wordperch/inbox");
        inbox.setMethodCallHandler((call, result) -> {
            if (!call.method.equals("take")) { result.notImplemented(); return; }
            Intent intent = getIntent();
            boolean requested = intent != null && "inbox".equals(intent.getStringExtra("wp.open"));
            if (requested) intent.removeExtra("wp.open");
            result.success(requested);
        });
        biometrics = new BiometricsBridge(this, engine.getDartExecutor().getBinaryMessenger());
        lock = new LockBridge(this, engine.getDartExecutor().getBinaryMessenger());
        network = new NetworkBridge(this, engine.getDartExecutor().getBinaryMessenger());
        downloads = new DownloadBridge(this, engine.getDartExecutor().getBinaryMessenger());
        reach = new ReachBridge(this, engine.getDartExecutor().getBinaryMessenger());
        screen = new ScreenBridge(this, engine.getDartExecutor().getBinaryMessenger());
        voice = new VoiceBridge(this, engine.getDartExecutor().getBinaryMessenger());
        paragraphs = new ParagraphBridge(getAssets(), engine.getDartExecutor().getBinaryMessenger());
        speech = new SpeechBridge(this, engine.getDartExecutor().getBinaryMessenger());
        audio = new AudioBridge(engine.getDartExecutor().getBinaryMessenger());
        music = new MusicBridge(this, engine.getDartExecutor().getBinaryMessenger());
        film = new FilmBridge(this, engine.getDartExecutor().getBinaryMessenger());
        watch = new WatchBridge(this, engine.getDartExecutor().getBinaryMessenger(), film);
        SharedPreferences prefs = getSharedPreferences("wordperch", MODE_PRIVATE);
        new MethodChannel(engine.getDartExecutor().getBinaryMessenger(), "wordperch/installation")
            .setMethodCallHandler((call, result) -> {
                switch (call.method) {
                    case "shareText":
                        if (!(call.arguments instanceof String)) {
                            result.success(false);
                            return;
                        }
                        Intent share = new Intent(Intent.ACTION_SEND)
                            .setType("text/plain")
                            .putExtra(Intent.EXTRA_TEXT, (String) call.arguments);
                        try {
                            startActivity(Intent.createChooser(share, null));
                            result.success(true);
                        } catch (RuntimeException unavailable) {
                            result.success(false);
                        }
                        return;
                    case "readDisplay":
                        Map<String, String> values = new HashMap<>();
                        for (Object key : (java.util.List<?>) call.arguments) {
                            if (!displayKey(key)) {
                                result.error("invalid_key", null, null);
                                return;
                            }
                            String value = prefs.getString((String) key, null);
                            if (value != null) values.put((String) key, value);
                        }
                        result.success(values);
                        break;
                    case "writeDisplay":
                        SharedPreferences.Editor editor = prefs.edit();
                        boolean queue = false;
                        for (Map.Entry<?, ?> change : ((Map<?, ?>) call.arguments).entrySet()) {
                            if (!displayKey(change.getKey())) {
                                result.error("invalid_key", null, null);
                                return;
                            }
                            String key = (String) change.getKey();
                            queue |= key.startsWith("notes.waiting") || key.startsWith("cards.waiting.")
                                || key.startsWith("places.left.")
                                || key.startsWith("reader.waiting.");
                            editor.putString(key, (String) change.getValue());
                        }
                        if (queue) {
                            if (!editor.commit()) {
                                result.error("queue_write_failed", null, null);
                                return;
                            }
                        } else {
                            editor.apply();
                        }
                        result.success(null);
                        break;
                    case "installation":
                        Map<String, Object> state = new HashMap<>();
                        state.put("server", prefs.getString("server", null));
                        state.put("cookies", prefs.getString("session.cookies", null));
                        state.put("transferred", prefs.getBoolean("wordperch.transferred", false));
                        state.put("kept", prefs.getString("tv.server", null));
                        state.put("tv", getPackageManager().hasSystemFeature(PackageManager.FEATURE_LEANBACK));
                        result.success(state);
                        break;
                    case "keepServer":
                        prefs.edit().putString("tv.server", (String) call.arguments).apply();
                        result.success(null);
                        break;
                    case "renewSecrets":
                        renewSecrets();
                        result.success(null);
                        break;
                    case "finishImport":
                        if (!Objects.equals(prefs.getString("server", null), call.argument("server"))
                            || !Objects.equals(prefs.getString("session.cookies", null), call.argument("cookies"))) {
                            result.success(false);
                            return;
                        }
                        result.success(prefs.edit().putString("session.cookies", "[]")
                            .putBoolean("wordperch.transferred", true).commit());
                        break;
                    default:
                        result.notImplemented();
                }
            });
    }
}
