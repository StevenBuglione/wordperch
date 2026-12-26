package com.wordperch.app

import android.app.Activity
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.PixelFormat
import android.media.MediaPlayer
import android.net.ConnectivityManager
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.ViewGroup
import io.flutter.embedding.android.FlutterSurfaceView
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.io.IOException
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

class FilmBridge(private val activity: Activity, messenger: BinaryMessenger) {
    private val channel = MethodChannel(messenger, "wordperch/film")
    private val main = Handler(Looper.getMainLooper())
    private val thread = HandlerThread("film").apply { start() }
    private val work = Handler(thread.looper)
    private var seesThrough = wanted(activity)
    private var player: MediaPlayer? = null
    private var screen: SurfaceView? = null
    private var turn = 0
    private var lent = false

    init {
        channel.setMethodCallHandler(::handle)
    }

    private fun handle(call: MethodCall, reply: MethodChannel.Result) {
        when (call.method) {
            "want" -> {
                settings(activity).edit().putBoolean(WANTED, call.arguments == true).apply()
                matchWindow()
                reply.success(null)
            }
            "ready" -> reply.success(seesThrough && !metered())
            "open" -> {
                close()
                turn = call.argument<Int>("turn") ?: 0
                show(turn, call.argument<String>("address").orEmpty())
                reply.success(null)
            }
            "close" -> {
                close()
                reply.success(null)
            }
            else -> reply.notImplemented()
        }
    }

    fun lend(watching: Boolean) {
        lent = watching
        if (watching) close()
        matchWindow()
    }

    private fun matchWindow() {
        val through = lent || wanted(activity)
        if (through == seesThrough) return
        val drawn = drawing(activity.findViewById(android.R.id.content)) ?: return
        if (!through) close()
        seesThrough = through
        drawn.holder.setFormat(if (through) PixelFormat.TRANSPARENT else PixelFormat.OPAQUE)
        drawn.setZOrderOnTop(through)
    }

    private fun drawing(view: View?): FlutterSurfaceView? = when (view) {
        is FlutterSurfaceView -> view
        is ViewGroup -> (0 until view.childCount).firstNotNullOfOrNull { drawing(view.getChildAt(it)) }
        else -> null
    }

    private fun metered() =
        activity.getSystemService(ConnectivityManager::class.java)?.isActiveNetworkMetered ?: true

    private fun show(turn: Int, address: String) {
        val made = SurfaceView(activity)
        made.holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(holder: SurfaceHolder) {
                work.post { play(turn, address, holder) }
            }
            override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) = Unit
            override fun surfaceDestroyed(holder: SurfaceHolder) = release(wait = true)
        })
        screen = made
        activity.findViewById<ViewGroup>(android.R.id.content).addView(made, 0, ViewGroup.LayoutParams(-1, -1))
    }

    private fun play(turn: Int, address: String, holder: SurfaceHolder) {
        val next = MediaPlayer()
        player = next
        try {
            next.setDataSource(address)
            next.setDisplay(holder)
            next.setVolume(0f, 0f)
            next.setOnInfoListener { _, what, _ ->
                if (what == MediaPlayer.MEDIA_INFO_VIDEO_RENDERING_START) tell(turn, "shown")
                false
            }
            next.setOnVideoSizeChangedListener { _, width, height -> main.post { fit(turn, width, height) } }
            next.setOnCompletionListener { tell(turn, "ended") }
            next.setOnErrorListener { _, _, _ ->
                tell(turn, "failed")
                true
            }
            next.setOnPreparedListener { it.start() }
            next.prepareAsync()
        } catch (failure: IOException) {
            tell(turn, "failed")
        } catch (failure: IllegalStateException) {
            tell(turn, "failed")
        } catch (failure: IllegalArgumentException) {
            tell(turn, "failed")
        }
    }

    private fun fit(turn: Int, width: Int, height: Int) {
        val shown = screen ?: return
        val room = shown.parent as? ViewGroup ?: return
        if (turn != this.turn || width <= 0 || height <= 0) return
        val scale = maxOf(room.width.toFloat() / width, room.height.toFloat() / height)
        val wide = (width * scale).toInt()
        val high = (height * scale).toInt()
        shown.layoutParams = shown.layoutParams.apply {
            this.width = wide
            this.height = high
        }
        shown.translationX = (room.width - wide) / 2f
        shown.translationY = (room.height - high) / 2f
    }

    private fun tell(turn: Int, moment: String) = main.post {
        if (turn == this.turn && screen != null) channel.invokeMethod(moment, turn)
    }

    private fun release(wait: Boolean) {
        val done = CountDownLatch(1)
        work.post {
            player?.release()
            player = null
            done.countDown()
        }
        if (wait) done.await(PATIENCE, TimeUnit.MILLISECONDS)
    }

    private fun close() {
        val shown = screen ?: return
        screen = null
        turn = 0
        release(wait = false)
        work.post { main.post { (shown.parent as? ViewGroup)?.removeView(shown) } }
    }

    fun stopped() {
        val left = turn
        if (screen == null) return
        channel.invokeMethod("ended", left)
        close()
    }

    fun dispose() {
        channel.setMethodCallHandler(null)
        close()
        thread.quitSafely()
    }

    companion object {
        private const val WANTED = "film.window"
        private const val PATIENCE = 500L

        private fun settings(context: Context) = context.getSharedPreferences("wordperch", Context.MODE_PRIVATE)

        fun wanted(context: Context) =
            context.packageManager.hasSystemFeature(PackageManager.FEATURE_LEANBACK) &&
                settings(context).getBoolean(WANTED, false)
    }
}
