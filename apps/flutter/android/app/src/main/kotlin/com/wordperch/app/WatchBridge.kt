package com.wordperch.app

import android.app.Activity
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.view.SurfaceView
import android.view.ViewGroup
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.TrackSelectionOverride
import androidx.media3.common.Tracks
import androidx.media3.common.VideoSize
import androidx.media3.common.text.CueGroup
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.SeekParameters
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

@OptIn(UnstableApi::class)
class WatchBridge(
    private val activity: Activity,
    messenger: BinaryMessenger,
    private val window: FilmBridge,
) : Player.Listener {
    private val channel = MethodChannel(messenger, "wordperch/watch")
    private val main = Handler(Looper.getMainLooper())
    private val beat = object : Runnable {
        override fun run() {
            tell()
            main.postDelayed(this, BEAT)
        }
    }
    private var player: ExoPlayer? = null
    private var screen: SurfaceView? = null
    private var turn = 0
    private var failed = false
    private var silent = false

    init {
        channel.setMethodCallHandler(::handle)
    }

    private fun handle(call: MethodCall, reply: MethodChannel.Result) {
        val asked = call.argument<Int>("turn") ?: 0
        if (call.method == "open") {
            val film = call.argument<Map<String, Any>>("value").orEmpty()
            val beside = (film["subtitles"] as? List<*>).orEmpty().mapNotNull { spoken(it as? Map<*, *>) }
            val item = MediaItem.Builder().setUri(film["address"] as? String ?: "").setSubtitleConfigurations(beside).build()
            open(asked, item, (film["start"] as? Number)?.toLong() ?: 0)
            return reply.success(null)
        }
        val film = player.takeIf { asked == turn } ?: return reply.success(null)
        when (call.method) {
            "play" -> film.play()
            "pause" -> film.pause()
            "seek" -> film.seekTo(call.argument<Number>("value")?.toLong() ?: 0)
            "sound" -> choose(film, C.TRACK_TYPE_AUDIO, call.argument<String>("value"))
            "subtitles" -> choose(film, C.TRACK_TYPE_TEXT, call.argument<String>("value"))
            "close" -> close()
            else -> return reply.notImplemented()
        }
        reply.success(null)
    }

    private fun spoken(file: Map<*, *>?): MediaItem.SubtitleConfiguration? {
        val address = file?.get("address") as? String ?: return null
        return MediaItem.SubtitleConfiguration.Builder(Uri.parse(address))
            .setMimeType(MimeTypes.TEXT_VTT)
            .setId(file["id"] as? String)
            .setLabel(file["name"] as? String)
            .setLanguage(file["language"] as? String)
            .setSelectionFlags(if (file["forced"] == true) C.SELECTION_FLAG_FORCED else 0)
            .setRoleFlags(if (file["sounds"] == true) C.ROLE_FLAG_DESCRIBES_MUSIC_AND_SOUND else 0)
            .build()
    }

    private fun open(turn: Int, film: MediaItem, start: Long) {
        close()
        this.turn = turn
        failed = false
        silent = false
        window.lend(true)
        val shown = SurfaceView(activity).apply { keepScreenOn = true }
        activity.findViewById<ViewGroup>(android.R.id.content).addView(shown, 0, ViewGroup.LayoutParams(-1, -1))
        screen = shown
        val sound = AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MOVIE).build()
        player = ExoPlayer.Builder(activity).setAudioAttributes(sound, true).setHandleAudioBecomingNoisy(true).build().also {
            it.setSeekParameters(SeekParameters.CLOSEST_SYNC)
            it.trackSelectionParameters = it.trackSelectionParameters.buildUpon()
                .setTrackTypeDisabled(C.TRACK_TYPE_TEXT, true)
                .build()
            it.addListener(this)
            it.setVideoSurfaceView(shown)
            it.setMediaItem(film, start)
            it.prepare()
            it.play()
        }
        main.postDelayed(beat, BEAT)
    }

    private fun groups(film: ExoPlayer, type: Int): List<Tracks.Group> =
        film.currentTracks.groups.filter { it.type == type && it.isSupported }

    private fun choose(film: ExoPlayer, type: Int, id: String?) {
        val group = id?.toIntOrNull()?.let { groups(film, type).getOrNull(it) }
        val wish = film.trackSelectionParameters.buildUpon()
            .clearOverridesOfType(type)
            .setTrackTypeDisabled(type, type == C.TRACK_TYPE_TEXT && group == null)
        if (group != null) wish.addOverride(TrackSelectionOverride(group.mediaTrackGroup, 0))
        film.trackSelectionParameters = wish.build()
    }

    override fun onEvents(player: Player, events: Player.Events) = tell()

    override fun onTracksChanged(tracks: Tracks) {
        silent = nothingPlays(tracks, C.TRACK_TYPE_AUDIO)
        if (!nothingPlays(tracks, C.TRACK_TYPE_VIDEO)) return
        failed = true
        player?.stop()
    }

    private fun nothingPlays(tracks: Tracks, type: Int) =
        tracks.containsType(type) && !tracks.isTypeSupported(type, true)

    override fun onPlayerError(error: PlaybackException) {
        failed = true
        tell()
    }

    override fun onVideoSizeChanged(size: VideoSize) {
        val shown = screen ?: return
        val room = shown.parent as? ViewGroup ?: return
        if (size.width <= 0 || size.height <= 0 || room.width == 0) return
        val width = size.width * size.pixelWidthHeightRatio
        val scale = minOf(room.width / width, room.height.toFloat() / size.height)
        val wide = (width * scale).toInt()
        val high = (size.height * scale).toInt()
        shown.layoutParams = shown.layoutParams.apply {
            this.width = wide
            this.height = high
        }
        shown.translationX = (room.width - wide) / 2f
        shown.translationY = (room.height - high) / 2f
    }

    override fun onCues(cues: CueGroup) {
        val said = cues.cues.mapNotNull { it.text?.toString()?.trim() }.filter { it.isNotEmpty() }
        channel.invokeMethod("line", mapOf("turn" to turn, "text" to said.joinToString("\n").ifEmpty { null }))
    }

    private fun tracks(film: ExoPlayer, type: Int) = groups(film, type).mapIndexed { index, group ->
        val format = group.getTrackFormat(0)
        mapOf(
            "id" to "$index",
            "name" to format.label,
            "language" to format.language,
            "forced" to (format.selectionFlags and C.SELECTION_FLAG_FORCED != 0),
            "sounds" to (format.roleFlags and C.ROLE_FLAG_DESCRIBES_MUSIC_AND_SOUND != 0),
        )
    }

    private fun chosen(film: ExoPlayer, type: Int) =
        groups(film, type).indexOfFirst { it.isSelected }.takeIf { it >= 0 }?.toString()

    private fun tell() {
        val film = player ?: return
        val state = when {
            failed -> "failed"
            film.playbackState == Player.STATE_ENDED -> "ended"
            film.playbackState == Player.STATE_IDLE -> "opening"
            film.playbackState == Player.STATE_BUFFERING -> if (film.playWhenReady) "waiting" else "paused"
            film.playWhenReady -> "playing"
            else -> "paused"
        }
        channel.invokeMethod(
            "state",
            mapOf(
                "turn" to turn,
                "state" to state,
                "at" to film.currentPosition.toInt(),
                "length" to film.duration.takeIf { it != C.TIME_UNSET }?.toInt(),
                "sounds" to tracks(film, C.TRACK_TYPE_AUDIO),
                "subtitles" to tracks(film, C.TRACK_TYPE_TEXT),
                "silent" to silent,
                "sound" to chosen(film, C.TRACK_TYPE_AUDIO),
                "subtitle" to chosen(film, C.TRACK_TYPE_TEXT),
            ),
        )
    }

    private fun close() {
        main.removeCallbacks(beat)
        player?.run {
            removeListener(this@WatchBridge)
            release()
        }
        player = null
        val shown = screen ?: return
        screen = null
        (shown.parent as? ViewGroup)?.removeView(shown)
        window.lend(false)
    }

    fun stopped() {
        player?.pause()
    }

    fun dispose() {
        channel.setMethodCallHandler(null)
        close()
    }

    companion object {
        private const val BEAT = 5_000L
    }
}
