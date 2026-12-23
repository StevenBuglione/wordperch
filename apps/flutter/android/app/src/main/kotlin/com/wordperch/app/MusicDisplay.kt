package com.wordperch.app

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.drawable.Icon
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import io.flutter.plugin.common.MethodCall

class MusicDisplay(private val context: Context, private val tell: (String) -> Unit) {
    private val notices = context.getSystemService(NotificationManager::class.java)
    private var session: MediaSession? = null
    private var shownBy: Int? = null
    private var cover: Bitmap? = null

    fun show(id: Int, call: MethodCall) {
        val title = call.argument<String>("title") ?: return
        val playing = call.argument<Boolean>("playing") == true
        val more = call.argument<Boolean>("more") == true
        val artist = call.argument<String>("artist")
        call.argument<ByteArray>("cover")?.let {
            cover = if (it.isEmpty()) null else BitmapFactory.decodeByteArray(it, 0, it.size)
        }
        shownBy = id
        val current = session ?: MediaSession(context, "music").also {
            it.setCallback(Buttons())
            it.setSessionActivity(open())
            it.isActive = true
            session = it
        }
        val length = call.argument<Number>("length")?.toDouble() ?: 0.0
        val seconds = call.argument<Number>("seconds")?.toDouble() ?: 0.0
        current.setMetadata(
            MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
                .putLong(MediaMetadata.METADATA_KEY_DURATION, if (length > 0) (length * 1000).toLong() else -1)
                .putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, cover)
                .build(),
        )
        val next = if (more) PlaybackState.ACTION_SKIP_TO_NEXT else 0L
        current.setPlaybackState(
            PlaybackState.Builder()
                .setActions(
                    PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE or next,
                )
                .setState(
                    if (playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED,
                    (seconds * 1000).toLong(),
                    if (playing) 1f else 0f,
                )
                .build(),
        )
        notices.createNotificationChannel(
            NotificationChannel(CHANNEL, call.argument<String>("heading") ?: title, NotificationManager.IMPORTANCE_LOW),
        )
        val notice = notice(current, title, artist, playing)
        if (playing) {
            notice.addAction(action(R.drawable.ic_music_pause, call.argument("pauseLabel"), "pause"))
        } else {
            notice.addAction(action(R.drawable.ic_music_play, call.argument("playLabel"), "play"))
        }
        if (more) notice.addAction(action(R.drawable.ic_music_next, call.argument("nextLabel"), "next"))
        val all = if (more) intArrayOf(0, 1) else intArrayOf(0)
        notice.setStyle(
            Notification.MediaStyle().setMediaSession(current.sessionToken).setShowActionsInCompactView(*all),
        )
        MusicService.show(context, notice.build(), playing, ::press)
    }

    private fun notice(session: MediaSession, title: String, artist: String?, playing: Boolean) =
        Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_alert)
            .setContentTitle(title)
            .setContentText(artist)
            .setLargeIcon(cover)
            .setContentIntent(session.controller.sessionActivity)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setCategory(Notification.CATEGORY_TRANSPORT)
            .setShowWhen(false)
            .setOngoing(playing)

    private fun action(icon: Int, label: String?, name: String) = Notification.Action.Builder(
        Icon.createWithResource(context, icon),
        label,
        PendingIntent.getService(
            context,
            0,
            Intent(context, MusicService::class.java).setAction(name),
            PendingIntent.FLAG_IMMUTABLE,
        ),
    ).build()

    private fun open(): PendingIntent = PendingIntent.getActivity(
        context,
        2,
        Intent(context, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_NEW_TASK),
        PendingIntent.FLAG_IMMUTABLE,
    )

    private fun press(name: String) {
        if (shownBy != null) tell(name)
    }

    fun hide(id: Int) {
        if (shownBy == id) close()
    }

    fun close() {
        if (shownBy == null) return
        shownBy = null
        MusicService.hide(context)
        session?.release()
        session = null
        cover = null
    }

    private inner class Buttons : MediaSession.Callback() {
        override fun onPlay() = press("play")
        override fun onPause() = press("pause")
        override fun onStop() = press("pause")
        override fun onSkipToNext() = press("next")
    }

    private companion object {
        const val CHANNEL = "music"
    }
}
