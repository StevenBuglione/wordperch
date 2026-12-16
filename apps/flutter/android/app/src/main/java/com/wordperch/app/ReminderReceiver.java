package com.wordperch.app;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import java.time.LocalDate;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.List;

/** Keep the installed client's pending intent identities, including after
 * package replacement. The broadcast can run without a Flutter engine. */
public final class ReminderReceiver extends BroadcastReceiver {
    private static final String ACTION = "com.wordperch.app.READING_REMINDER";
    private static final long WINDOW = 600_000L;

    static void schedule(Context context, List<Number> times, String title, String body) {
        AlarmManager alarms = context.getSystemService(AlarmManager.class);
        if (alarms == null || AlertBridge.isTv(context)) return;
        for (int i = 0; i < 8; i++) {
            Intent intent = new Intent(context, ReminderReceiver.class).setAction(ACTION)
                    .putExtra("title", title).putExtra("body", body);
            PendingIntent pending = PendingIntent.getBroadcast(context, 4800 + i, intent,
                    PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
            alarms.cancel(pending);
            if (i < times.size()) {
                alarms.setWindow(AlarmManager.RTC_WAKEUP, times.get(i).longValue() * 1000L, WINDOW, pending);
            }
        }
    }

    @Override
    public void onReceive(Context context, Intent intent) {
        if (AlertBridge.isTv(context)) return;
        SharedPreferences prefs = context.getSharedPreferences("wordperch", Context.MODE_PRIVATE);
        String time = prefs.getString("alerts.pref.notify.reminder", "off");
        if (!"on".equals(prefs.getString("alerts.device", "off"))
                || !time.matches("(19|20|21|22):00")) return;
        LocalDate today = LocalDate.now();
        String day = Long.toString(today.toEpochDay());
        boolean skip = day.equals(prefs.getString("alerts.readDay", null))
                || day.equals(prefs.getString("alerts.remindedDay", null));
        if (ACTION.equals(intent.getAction())) {
            String title = intent.getStringExtra("title");
            if (skip || title == null || title.isEmpty()) return;
            prefs.edit().putString("alerts.remindedDay", day).apply();
            AlertBridge.notify(context, "reminder", title, intent.getStringExtra("body"), true);
            return;
        }
        // Alarms vanish on reboot. Recompute on time, zone and package changes.
        long now = System.currentTimeMillis() / 1000;
        int hour = Integer.parseInt(time.substring(0, 2));
        List<Number> times = new ArrayList<>();
        for (int i = skip ? 1 : 0; i <= 7 && times.size() < 7; i++) {
            long at = today.plusDays(i).atTime(hour, 0).atZone(ZoneId.systemDefault()).toEpochSecond();
            if (at > now - WINDOW / 1000) times.add(Math.max(now + 5, at));
        }
        String book = prefs.getString("alerts.book", null);
        schedule(context, times, "Time to read", book == null ? "Your library is waiting."
                : "Pick up " + book + " where you left off.");
    }
}
