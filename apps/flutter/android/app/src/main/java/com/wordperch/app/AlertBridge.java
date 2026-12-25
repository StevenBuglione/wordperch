package com.wordperch.app;

import android.Manifest;
import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.UiModeManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.os.Build;
import android.provider.Settings;
import io.flutter.plugin.common.BinaryMessenger;
import io.flutter.plugin.common.MethodCall;
import io.flutter.plugin.common.MethodChannel;
import java.util.HashMap;
import java.util.Map;

/** Android notification permissions belong to the foreground activity only. */
final class AlertBridge {
    static final int PERMISSION = 7042;
    private final Context context;
    private final MethodChannel channel;
    private MethodChannel.Result permission;

    AlertBridge(Context context, BinaryMessenger messenger) {
        this.context = context;
        channel = new MethodChannel(messenger, "wordperch/alerts");
        channel.setMethodCallHandler(this::handle);
    }

    static boolean isTv(Context context) {
        UiModeManager ui = context.getSystemService(UiModeManager.class);
        return (ui != null && ui.getCurrentModeType() == Configuration.UI_MODE_TYPE_TELEVISION)
                || context.getPackageManager().hasSystemFeature(PackageManager.FEATURE_LEANBACK_ONLY);
    }

    private void handle(MethodCall call, MethodChannel.Result reply) {
        boolean tv = isTv(context);
        if (tv && !call.method.equals("device")) { reply.success(null); return; }
        try {
            switch (call.method) {
                case "device":
                    Map<String, String> info = new HashMap<>();
                    String name = Settings.Global.getString(context.getContentResolver(), "device_name");
                    if (name == null || name.trim().isEmpty()) name = Build.MANUFACTURER + " " + Build.MODEL;
                    info.put("name", name.substring(0, Math.min(name.length(), 64)));
                    info.put("form", tv ? "tv" : context.getResources().getConfiguration().smallestScreenWidthDp >= 600
                            ? "tablet" : "phone");
                    reply.success(info);
                    return;
                case "allow":
                    if (!(context instanceof Activity activity) || permission != null) {
                        reply.success(false);
                    } else if (Build.VERSION.SDK_INT >= 33 && context.checkSelfPermission(
                            Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                        permission = reply;
                        activity.requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, PERMISSION);
                    } else {
                        reply.success(enabled());
                    }
                    return;
                case "show":
                    notify(context, call.argument("id"), call.argument("title"), call.argument("body"), false);
                    break;
                case "reminders":
                    ReminderReceiver.schedule(context, call.argument("times"), call.argument("title"), call.argument("body"));
                    break;
                case "background":
                    InboxCheckJob.schedule(context, Boolean.TRUE.equals(call.arguments));
                    break;
                case "subscribe":
                    UnifiedPushReceiver.subscribe(context, call.argument("webPushKey"), reply);
                    return;
                case "unsubscribe":
                    UnifiedPushReceiver.unsubscribe(context);
                    break;
                default: reply.notImplemented(); return;
            }
            reply.success(null);
        } catch (Exception failure) {
            if (permission == reply) permission = null;
            reply.error("alerts_unavailable", null, null);
        }
    }

    private boolean enabled() {
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        return manager != null && manager.areNotificationsEnabled();
    }

    void permission(boolean allowed) {
        if (permission == null) return;
        permission.success(allowed && enabled());
        permission = null;
    }

    void dispose() {
        permission(false);
        channel.setMethodCallHandler(null);
    }

    static void notify(Context context, String tag, String title, String body, boolean reminder) {
        if (isTv(context)) return;
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        if (manager == null || !manager.areNotificationsEnabled()) return;
        String id = reminder ? "reminder" : "news";
        if (manager.getNotificationChannel(id) == null) {
            NotificationChannel channel = new NotificationChannel(id,
                    reminder ? "Reading reminder" : "News from your server", NotificationManager.IMPORTANCE_DEFAULT);
            channel.setDescription(reminder ? "A daily nudge to read, at the time you chose in WordPerch."
                    : "New books, X-Ray guides and replies from your server's admin.");
            manager.createNotificationChannel(channel);
        }
        Intent intent = new Intent(context, MainActivity.class)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_NEW_TASK);
        if (!reminder) intent.putExtra("wp.open", "inbox");
        PendingIntent open = PendingIntent.getActivity(context, reminder ? 1 : 0, intent,
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        Notification alert = new Notification.Builder(context, id).setSmallIcon(R.drawable.ic_alert)
                .setContentTitle(title).setContentText(body).setContentIntent(open).setAutoCancel(true).build();
        try { manager.notify(tag.hashCode(), alert); } catch (SecurityException ignored) { }
    }
}
