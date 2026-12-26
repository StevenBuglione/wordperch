package com.wordperch.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.drawable.Icon
import android.os.Build
import android.os.IBinder
import android.os.PowerManager

class DownloadService : Service() {
    private var awake: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        running = this
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == PAUSE) {
            intent.getStringExtra(PAUSE)?.let { tell?.invoke("pause", it) }
            if (said == null) stopSelf()
        } else if (!raise() || said == null) {
            end()
        }
        return START_NOT_STICKY
    }

    override fun onTimeout(startId: Int, type: Int) {
        val telling = tell
        end()
        telling?.invoke("ended", null)
    }

    override fun onTaskRemoved(rootIntent: Intent?) = end()

    override fun onDestroy() {
        awake?.release()
        awake = null
        if (running === this) running = null
        super.onDestroy()
    }

    private fun raise(): Boolean {
        starting = false
        val shown = notice(this, said)
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                startForeground(ID, shown, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)
            } else {
                startForeground(ID, shown)
            }
        } catch (refused: IllegalStateException) {
            tell?.invoke("ended", null)
            return false
        }
        if (awake == null) {
            awake = getSystemService(PowerManager::class.java)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "wordperch:download")
                .apply { acquire(LONGEST) }
        }
        return true
    }

    private fun end() {
        said = null
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    data class Said(
        val id: String,
        val title: String,
        val text: String,
        val percent: Int,
        val heading: String,
        val pause: String,
    )

    companion object {
        private const val ID = 114
        private const val CHANNEL = "downloads"
        private const val PAUSE = "pause"
        private const val LONGEST = 6 * 60 * 60 * 1000L
        private var running: DownloadService? = null
        private var said: Said? = null
        private var tell: ((String, String?) -> Unit)? = null
        private var starting = false

        fun show(context: Context, said: Said, tell: (String, String?) -> Unit): Boolean {
            this.said = said
            this.tell = tell
            val notices = context.getSystemService(NotificationManager::class.java)
            notices.createNotificationChannel(
                NotificationChannel(CHANNEL, said.heading, NotificationManager.IMPORTANCE_LOW),
            )
            if (starting) return true
            if (running != null) {
                notices.notify(ID, notice(context, said))
                return true
            }
            starting = true
            try {
                context.startForegroundService(Intent(context, DownloadService::class.java))
            } catch (refused: IllegalStateException) {
                starting = false
                this.said = null
                return false
            }
            return true
        }

        fun hide(context: Context) {
            said = null
            tell = null
            if (!starting) running?.end()
            context.getSystemService(NotificationManager::class.java).cancel(ID)
        }

        private fun notice(context: Context, said: Said?): Notification {
            val notice = Notification.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_alert)
                .setCategory(Notification.CATEGORY_PROGRESS)
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setOngoing(true)
            if (said == null) return notice.build()
            return notice
                .setContentTitle(said.title)
                .setContentText(said.text)
                .setProgress(100, said.percent, false)
                .setContentIntent(
                    PendingIntent.getActivity(
                        context,
                        3,
                        Intent(context, MainActivity::class.java)
                            .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_NEW_TASK),
                        PendingIntent.FLAG_IMMUTABLE,
                    ),
                )
                .addAction(
                    Notification.Action.Builder(
                        Icon.createWithResource(context, R.drawable.ic_alert),
                        said.pause,
                        PendingIntent.getService(
                            context,
                            0,
                            Intent(context, DownloadService::class.java).setAction(PAUSE).putExtra(PAUSE, said.id),
                            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                        ),
                    ).build(),
                )
                .build()
        }
    }
}
