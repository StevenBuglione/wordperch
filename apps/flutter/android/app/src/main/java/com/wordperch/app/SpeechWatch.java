package com.wordperch.app;

import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import io.flutter.plugin.common.BinaryMessenger;
import io.flutter.plugin.common.MethodCall;
import io.flutter.plugin.common.MethodChannel;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

final class SpeechWatch {
    private static final long LOOKS = 1_000;
    private static final int NOBODY = 0;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final Runnable look = this::look;
    private final Context context;
    private final MethodChannel channel;
    private final List<Asked> waiting = new ArrayList<>();
    private VoicePulse pulse;
    private SpeechBridge bridge;
    private int turn = NOBODY;
    private boolean away, closed;

    SpeechWatch(Context context, BinaryMessenger messenger) {
        this.context = context;
        channel = new MethodChannel(messenger, "wordperch/speech");
        open();
        channel.setMethodCallHandler(this::handle);
    }

    private void open() {
        pulse = new VoicePulse();
        bridge = new SpeechBridge(context, this::tell);
        bridge.away(away);
    }

    private void handle(MethodCall call, MethodChannel.Result result) {
        if (pulse.stuck(SystemClock.uptimeMillis())) giveUp();
        Asked asked = new Asked(call, result);
        waiting.add(asked);
        if (call.method.equals("speak") || call.method.equals("follow")) turn = call.argument("turn");
        if (call.method.equals("stop")) turn = NOBODY;
        bridge.take(call, asked);
        look();
    }

    private void tell(String event, Map<String, Object> info) {
        if (event.equals("done") && info.get("turn").equals(turn)) turn = NOBODY;
        channel.invokeMethod(event, info);
    }

    private void look() {
        main.removeCallbacks(look);
        if (closed || turn == NOBODY && waiting.isEmpty()) return;
        long now = SystemClock.uptimeMillis();
        if (pulse.stuck(now)) {
            giveUp();
            return;
        }
        if (pulse.asks(now)) {
            VoicePulse mine = pulse;
            bridge.ping(() -> main.post(mine::answered));
        }
        main.postDelayed(look, LOOKS);
    }

    private void giveUp() {
        bridge.dispose();
        open();
        if (turn != NOBODY) {
            Map<String, Object> info = new HashMap<>();
            info.put("turn", turn);
            info.put("ok", false);
            tell("done", info);
        }
        List<Asked> left = new ArrayList<>(waiting);
        waiting.clear();
        for (Asked asked : left) asked.nothing();
    }

    void away(boolean now) {
        away = now;
        bridge.away(now);
    }

    void dispose() {
        closed = true;
        channel.setMethodCallHandler(null);
        bridge.dispose();
    }

    private final class Asked implements MethodChannel.Result {
        private final MethodCall call;
        private final MethodChannel.Result result;

        Asked(MethodCall call, MethodChannel.Result result) {
            this.call = call;
            this.result = result;
        }

        void nothing() {
            switch (call.method) {
                case "voices": result.success(new ArrayList<>()); return;
                case "follow": result.success(false); return;
                default: result.success(null);
            }
        }

        private void once(Runnable reply) {
            main.post(() -> { if (waiting.remove(this)) reply.run(); });
        }

        @Override public void success(Object value) { once(() -> result.success(value)); }
        @Override public void error(String code, String message, Object details) {
            once(() -> result.error(code, message, details));
        }
        @Override public void notImplemented() { once(result::notImplemented); }
    }
}
