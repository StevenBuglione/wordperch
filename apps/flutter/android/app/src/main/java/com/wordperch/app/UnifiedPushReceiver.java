package com.wordperch.app;

import android.app.BroadcastOptions;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ResolveInfo;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import io.flutter.plugin.common.MethodChannel;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.util.HashMap;
import java.util.Map;
import java.util.TreeSet;
import java.util.UUID;
import org.json.JSONObject;

/** UnifiedPush AND_3. The distributor carries only an encrypted message.
 * All registration callbacks share the main looper with the method channel. */
public final class UnifiedPushReceiver extends BroadcastReceiver {
    private static final String DISTRIBUTOR = "org.unifiedpush.android.distributor.";
    private static final String CONNECTOR = "org.unifiedpush.android.connector.";
    private static MethodChannel.Result pending;
    private static String waiting;

    private static SharedPreferences store(Context context) {
        return context.getSharedPreferences("wordperch.push", Context.MODE_PRIVATE);
    }

    private static String distributor(Context context) {
        TreeSet<String> targets = new TreeSet<>();
        Intent query = new Intent(DISTRIBUTOR + "REGISTER");
        for (ResolveInfo match : context.getPackageManager().queryBroadcastReceivers(query, 0)) {
            String name = match.activityInfo.packageName;
            if (!name.equals(context.getPackageName())) targets.add(name);
        }
        if (targets.isEmpty()) return null;
        String saved = store(context).getString("distributor", "");
        if (targets.contains(saved)) return saved;
        Intent link = new Intent(Intent.ACTION_VIEW, Uri.parse("unifiedpush://link"));
        ResolveInfo preferred = context.getPackageManager().resolveActivity(link, 0);
        if (preferred != null && targets.contains(preferred.activityInfo.packageName)) {
            return preferred.activityInfo.packageName;
        }
        return targets.first();
    }

    private static void send(Context context, String target, Intent intent) {
        intent.setPackage(target);
        Intent identity = new Intent("com.wordperch.app.PUSH_IDENTITY").setPackage(context.getPackageName());
        intent.putExtra("pi", PendingIntent.getBroadcast(context, 0, identity, PendingIntent.FLAG_IMMUTABLE));
        if (Build.VERSION.SDK_INT >= 34) {
            context.sendBroadcast(intent, null, BroadcastOptions.makeBasic().setShareIdentityEnabled(true).toBundle());
        } else context.sendBroadcast(intent);
    }

    static void subscribe(Context context, String key, MethodChannel.Result result) throws GeneralSecurityException {
        String target = distributor(context);
        if (target == null || pending != null) { result.success(null); return; }
        SharedPreferences prefs = store(context);
        if (!prefs.contains("p256dh") || !prefs.contains("private") || !prefs.contains("auth")) {
            PushKeys made = PushKeys.create();
            if (!prefs.edit().putString("p256dh", PushKeys.encode(made.publicBytes()))
                    .putString("private", PushKeys.encode(made.scalar()))
                    .putString("auth", PushKeys.encode(made.auth)).commit()) {
                result.success(null);
                return;
            }
        }
        String token = UUID.randomUUID().toString();
        prefs.edit().putString("distributor", target).putString("token", token)
                .putString("vapid", key).remove("endpoint").apply();
        waiting = token;
        pending = result;
        try {
            send(context, target, new Intent(DISTRIBUTOR + "REGISTER").putExtra("token", token)
                    .putExtra("application", context.getPackageName()).putExtra("vapid", key)
                    .putExtra("message", "News from your server"));
            new Handler(Looper.getMainLooper()).postDelayed(() -> finish(token, prefs), 20_000);
        } catch (RuntimeException failed) { finish(token, prefs); }
    }

    private static void finish(String token, SharedPreferences prefs) {
        if (pending == null || !token.equals(waiting)) return;
        MethodChannel.Result result = pending;
        pending = null;
        waiting = null;
        result.success(endpoint(prefs));
    }

    static Map<String, String> endpoint(SharedPreferences prefs) {
        String endpoint = prefs.getString("endpoint", null);
        if (endpoint == null || !prefs.contains("p256dh") || !prefs.contains("auth")) return null;
        Map<String, String> route = new HashMap<>();
        route.put("transport", "unifiedpush");
        route.put("endpoint", endpoint);
        route.put("p256dh", prefs.getString("p256dh", null));
        route.put("auth", prefs.getString("auth", null));
        return route;
    }

    static void unsubscribe(Context context) {
        SharedPreferences prefs = store(context);
        String target = prefs.getString("distributor", null);
        String token = prefs.getString("token", null);
        prefs.edit().remove("token").remove("endpoint").apply();
        if (target == null || token == null) return;
        finish(token, prefs);
        send(context, target, new Intent(DISTRIBUTOR + "UNREGISTER").putExtra("token", token));
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        if (AlertBridge.isTv(context)) return;
        SharedPreferences prefs = store(context);
        String token = intent.getStringExtra("token");
        if (token == null || !token.equals(prefs.getString("token", null)) || intent.getAction() == null) return;
        if (Build.VERSION.SDK_INT >= 34 && getSentFromPackage() != null
                && !getSentFromPackage().equals(prefs.getString("distributor", null))) return;
        switch (intent.getAction()) {
            case CONNECTOR + "NEW_ENDPOINT":
                String address = intent.getStringExtra("endpoint");
                if (address == null || !(address.startsWith("https://") || address.startsWith("http://"))) return;
                String old = prefs.getString("endpoint", null);
                prefs.edit().putString("endpoint", address).apply();
                if (token.equals(waiting)) finish(token, prefs);
                else if (old != null && !old.equals(address)) InboxCheckJob.refresh(context);
                break;
            case CONNECTOR + "UNREGISTERED":
            case CONNECTOR + "REGISTRATION_FAILED":
                prefs.edit().remove("endpoint").apply();
                finish(token, prefs);
                break;
            case CONNECTOR + "MESSAGE":
                message(context, prefs, token, intent);
                break;
        }
    }

    private void message(Context context, SharedPreferences prefs, String token, Intent intent) {
        byte[] bytes = intent.getByteArrayExtra("bytesMessage");
        if (bytes == null) return;
        String id = intent.getStringExtra("id"), target = prefs.getString("distributor", null);
        if (id != null && target != null) {
            try {
                send(context, target, new Intent(DISTRIBUTOR + "MESSAGE_ACK")
                        .putExtra("token", token).putExtra("id", id));
            } catch (RuntimeException ignored) { }
        }
        SharedPreferences settings = context.getSharedPreferences("wordperch", Context.MODE_PRIVATE);
        if (!"on".equals(settings.getString("alerts.device", null))) return;
        try {
            PushKeys keys = PushKeys.restore(prefs.getString("p256dh", ""), prefs.getString("private", ""),
                    prefs.getString("auth", ""));
            JSONObject news = new JSONObject(new String(keys.open(bytes), StandardCharsets.UTF_8));
            long at = news.getLong("at");
            String kind = news.getString("kind");
            AlertBridge.notify(context, news.getString("id"), news.getString("title"), news.getString("body"), false);
            if (!kind.equals("test") && at > Long.parseLong(settings.getString("alerts.seen", "0"))) {
                settings.edit().putString("alerts.seen", Long.toString(at)).apply();
            }
        } catch (Exception invalid) { /* Only authenticated WordPerch messages can be displayed. */ }
    }
}
