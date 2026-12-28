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
import android.os.Bundle
import android.view.KeyEvent
import io.flutter.plugin.common.MethodCall

class MusicDisplay(private val context: Context, private val tell: (String, Map<String, Any>) -> Unit) {
    private val notices = context.getSystemService(NotificationManager::class.java)
    private var session: MediaSession? = null
    private var shownBy: Int? = null
    private var cover: Bitmap? = null
    var film = false
        private set

    fun show(id: Int, call: MethodCall, waits: Boolean) {
        val title = call.argument<String>("title") ?: return
        val playing = call.argument<Boolean>("playing") == true
        val more = call.argument<Boolean>("more") == true
        val artist = call.argument<String>("artist")
        call.argument<ByteArray>("cover")?.let {
            cover = if (it.isEmpty()) null else BitmapFactory.decodeByteArray(it, 0, it.size)
        }
        shownBy = id
        film = call.argument<Boolean>("film") == true
        val backIcon = if (film) R.drawable.ic_watch_back_10 else R.drawable.ic_listen_back_15
        val aheadIcon = when {
            film -> R.drawable.ic_watch_ahead_10
            call.argument<Boolean>("aloud") == true -> R.drawable.ic_listen_ahead_15
            else -> R.drawable.ic_listen_ahead_30
        }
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
        val back = call.argument<String>("backLabel")
        val ahead = call.argument<String>("aheadLabel")
        val state = PlaybackState.Builder()
        back?.let { state.addCustomAction("back", it, backIcon) }
        ahead?.let { state.addCustomAction("ahead", it, aheadIcon) }
        val next = if (more) PlaybackState.ACTION_SKIP_TO_NEXT else 0L
        val skips = if (back != null && ahead != null) SKIPS else 0L
        current.setPlaybackState(
            state
                .setActions(
                    PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or PlaybackState.ACTION_PLAY_PAUSE or
                        next or skips,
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
        back?.let { notice.addAction(action(backIcon, it, "back")) }
        if (playing) {
            notice.addAction(action(R.drawable.ic_music_pause, call.argument("pauseLabel"), "pause"))
        } else {
            notice.addAction(action(R.drawable.ic_music_play, call.argument("playLabel"), "play"))
        }
        if (more) notice.addAction(action(R.drawable.ic_music_next, call.argument("nextLabel"), "next"))
        ahead?.let { notice.addAction(action(aheadIcon, it, "ahead")) }
        val all = IntArray(1 + listOfNotNull(back, ahead).size + if (more) 1 else 0) { it }
        notice.setStyle(
            Notification.MediaStyle().setMediaSession(current.sessionToken).setShowActionsInCompactView(*all),
        )
        MusicService.show(context, notice.build(), playing, waits, ::press)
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

    private fun press(name: String) = press(name, emptyMap())

    private fun press(name: String, values: Map<String, Any>) {
        if (shownBy != null) tell(name, values)
    }

    fun hide(id: Int) {
        if (shownBy == id) close()
    }

    fun close() {
        if (shownBy == null) return
        shownBy = null
        film = false
        MusicService.hide(context)
        session?.release()
        session = null
        cover = null
    }

    private inner class Buttons : MediaSession.Callback() {
        override fun onMediaButtonEvent(asked: Intent): Boolean {
            val key = asked.getParcelableExtra<KeyEvent>(Intent.EXTRA_KEY_EVENT)
            val name = when (key?.keyCode) {
                KeyEvent.KEYCODE_MEDIA_NEXT -> "ahead"
                KeyEvent.KEYCODE_MEDIA_PREVIOUS -> "back"
                else -> null
            }
            if (!film || name == null) return super.onMediaButtonEvent(asked)
            if (key?.action == KeyEvent.ACTION_DOWN) press(name)
            return true
        }

        override fun onPlay() = press("play")
        override fun onPause() = press("pause")
        override fun onStop() = press("pause")
        override fun onSkipToNext() = press("next")
        override fun onRewind() = press("back")
        override fun onFastForward() = press("ahead")
        override fun onSeekTo(place: Long) = press("seek", mapOf("seek" to place / 1000.0))
        override fun onCustomAction(name: String, extras: Bundle?) = press(name)
    }

    private companion object {
        const val CHANNEL = "music"
        const val SKIPS =
            PlaybackState.ACTION_SEEK_TO or PlaybackState.ACTION_REWIND or PlaybackState.ACTION_FAST_FORWARD
    }
}
