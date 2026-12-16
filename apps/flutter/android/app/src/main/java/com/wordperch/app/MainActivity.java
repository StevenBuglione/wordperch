package com.wordperch.app;

import android.content.SharedPreferences;
import android.content.Intent;
import android.content.pm.PackageManager;
import androidx.annotation.NonNull;
import io.flutter.embedding.android.FlutterActivity;
import io.flutter.embedding.engine.FlutterEngine;
import io.flutter.plugin.common.MethodChannel;
import java.util.HashMap;
import java.util.Map;
import java.util.Objects;

public class MainActivity extends FlutterActivity {
    private SpeechBridge speech;

    @Override
    public void cleanUpFlutterEngine(@NonNull FlutterEngine engine) {
        if (speech != null) speech.dispose();
        speech = null;
        super.cleanUpFlutterEngine(engine);
    }

    private static boolean displayKey(Object key) {
        return key instanceof String && ((String) key).matches("^(welcomed|mode|ask[.]pane|home[.]rows|fonts[.]kept[.][a-zA-Z0-9_-]{1,186}|saved[.](books|placesListed)|a11y[.](motion|solid|bold|detail|ring|follow)|notes[.]waiting|notes[.]lastReader|(cards|notes)[.]waiting[.]https?://.{1,1024}[.](reader|display)[.].{1,512}|reader[.]way|reader[.]wpm|reader[.]mode[.].{1,512}[.].{1,512}|listen[.](voice|rate)|reader[.](theme|textScale|font|spacing|letters|words|margins|justify|dropCaps|focusWpm|focusTop|focusWords|focusPause|focusFont)(@.{1,512})?|reader[.]translateTo|reader[.]pdfView[.].{1,512}|comic[.](direction|layout)@(book|series):.{1,512})$");
    }

    @Override
    public void configureFlutterEngine(@NonNull FlutterEngine engine) {
        super.configureFlutterEngine(engine);
        speech = new SpeechBridge(this, engine.getDartExecutor().getBinaryMessenger());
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
                            queue |= key.startsWith("notes.waiting") || key.startsWith("cards.waiting.");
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
                        state.put("tv", getPackageManager().hasSystemFeature(PackageManager.FEATURE_LEANBACK));
                        result.success(state);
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
