package com.wordperch.app

import android.app.Notification
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder

class MusicService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        running = this
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val name = intent?.action
        if (name == null) {
            raise()
            if (!playing) lower()
        } else {
            press?.invoke(name)
        }
        if (notice == null) stopSelf()
        return START_NOT_STICKY
    }

    override fun onTaskRemoved(rootIntent: Intent?) = stopSelf()

    override fun onDestroy() {
        running = null
        raised = false
        super.onDestroy()
    }

    private fun raise() {
        val shown = notice ?: Notification.Builder(this, CHANNEL).setSmallIcon(R.drawable.ic_alert).build()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(ID, shown, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
        } else {
            startForeground(ID, shown)
        }
        raised = true
        starting = false
    }

    private fun lower() {
        stopForeground(STOP_FOREGROUND_DETACH)
        raised = false
    }

    companion object {
        private const val ID = 113
        private const val CHANNEL = "music"
        private var running: MusicService? = null
        private var notice: Notification? = null
        private var press: ((String) -> Unit)? = null
        private var playing = false
        private var raised = false
        private var starting = false

        fun show(context: Context, notice: Notification, playing: Boolean, waits: Boolean, press: (String) -> Unit) {
            this.notice = notice
            this.playing = playing
            this.press = press
            if (playing && !raised && !starting) {
                starting = true
                try {
                    context.startForegroundService(Intent(context, MusicService::class.java))
                    return
                } catch (refused: IllegalStateException) {
                    starting = false
                }
            }
            if (starting) return
            if (!playing && !waits) rest()
            context.getSystemService(NotificationManager::class.java).notify(ID, notice)
        }

        fun rest() {
            if (!playing && raised) running?.lower()
        }

        fun hide(context: Context) {
            notice = null
            press = null
            playing = false
            if (!starting) running?.stopSelf()
            raised = false
            context.getSystemService(NotificationManager::class.java).cancel(ID)
        }
    }
}
