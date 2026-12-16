package com.wordperch.app;

import android.app.Activity;
import android.content.Intent;
import android.speech.RecognizerIntent;
import io.flutter.plugin.common.BinaryMessenger;
import io.flutter.plugin.common.MethodChannel;
import java.util.List;

/** One system recognizer activity. No recording passes through the reader. */
final class DictationBridge {
    private static final int REQUEST = 0x5750;
    private final MethodChannel channel;
    private MethodChannel.Result pending;

    DictationBridge(Activity activity, BinaryMessenger messenger) {
        channel = new MethodChannel(messenger, "wordperch/dictation");
        channel.setMethodCallHandler((call, result) -> {
            Intent intent = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
            switch (call.method) {
                case "available":
                    result.success(!activity.getPackageManager().queryIntentActivities(intent, 0).isEmpty());
                    return;
                case "listen":
                    if (pending != null || activity.isFinishing()) {
                        result.success(null);
                        return;
                    }
                    pending = result;
                    intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
                    intent.putExtra(RecognizerIntent.EXTRA_PROMPT, "Search your library");
                    try {
                        activity.startActivityForResult(intent, REQUEST);
                    } catch (RuntimeException unavailable) {
                        finish(null);
                    }
                    return;
                default:
                    result.notImplemented();
            }
        });
    }

    boolean handle(int request, int result, Intent data) {
        if (request != REQUEST) return false;
        List<String> lines = result == Activity.RESULT_OK && data != null
                ? data.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS) : null;
        finish(lines == null || lines.isEmpty() ? null : lines.get(0));
        return true;
    }

    private void finish(String text) {
        MethodChannel.Result waiting = pending;
        pending = null;
        if (waiting != null) waiting.success(text);
    }

    void dispose() {
        channel.setMethodCallHandler(null);
        finish(null);
    }
}
