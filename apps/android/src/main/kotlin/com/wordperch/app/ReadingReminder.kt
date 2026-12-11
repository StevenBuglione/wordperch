package com.wordperch.app

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import wordperch.ui.screens.DeviceAlerts

/**
 * The reading reminder, scheduled on the phone itself so it needs no server or network when it fires. Each of the
 * next days gets its own alarm, so a day the reader already read can be dropped. Android may shift an alarm by a few
 * minutes to save battery; WordPerch asks for no exact-alarm permission.
 */
object ReadingReminder {
    private const val MOST = 8
    const val WINDOW_MS = 10 * 60_000L

    fun schedule(context: Context, at: List<Long>, title: String, body: String) {
        val alarms = context.getSystemService(AlarmManager::class.java) ?: return
        for (i in 0 until MOST) alarms.cancel(pending(context, i, "", ""))
        at.take(MOST).forEachIndexed { i, seconds ->
            alarms.setWindow(AlarmManager.RTC_WAKEUP, seconds * 1000, WINDOW_MS, pending(context, i, title, body))
        }
    }

    private fun pending(context: Context, i: Int, title: String, body: String): PendingIntent =
        PendingIntent.getBroadcast(context, 4800 + i,
            Intent(context, ReminderReceiver::class.java).setAction(ACTION).putExtra("title", title).putExtra("body", body),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)

    fun show(context: Context, title: String, body: String) {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        if (manager.getNotificationChannel("reminder") == null) {
            manager.createNotificationChannel(NotificationChannel("reminder", "Reading reminder", NotificationManager.IMPORTANCE_DEFAULT).apply {
                description = "A daily nudge to read, at the time you chose in WordPerch."
            })
        }
        val open = PendingIntent.getActivity(context, 1,
            Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_NEW_TASK),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val alert = Notification.Builder(context, "reminder").setSmallIcon(R.drawable.ic_alert).setContentTitle(title).setContentText(body)
            .setContentIntent(open).setAutoCancel(true).build()
        runCatching { manager.notify("reminder".hashCode(), alert) }
    }

    const val ACTION = "com.wordperch.app.READING_REMINDER"
}

/** Shows a reminder when its alarm fires, and schedules them again after the phone restarts or the clock changes. */
class ReminderReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            ReadingReminder.ACTION -> {
                val title = intent.getStringExtra("title").orEmpty()
                if (title.isNotEmpty()) {
                    DeviceAlerts(AndroidPlatform(context.applicationContext)).reminded()
                    ReadingReminder.show(context, title, intent.getStringExtra("body").orEmpty())
                }
            }
            // Alarms don't survive a restart, and a new time zone moves 9 PM.
            Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_TIMEZONE_CHANGED, Intent.ACTION_TIME_CHANGED, Intent.ACTION_MY_PACKAGE_REPLACED ->
                DeviceAlerts(AndroidPlatform(context.applicationContext)).scheduleReminders()
        }
    }
}
