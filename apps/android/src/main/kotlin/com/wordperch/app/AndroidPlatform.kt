package com.wordperch.app

import android.app.UiModeManager
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.speech.RecognizerIntent
import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.pm.PackageManager
import java.io.File
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.isSpecified
import wordperch.client.KeyValueStore
import wordperch.ui.screens.FileStore
import wordperch.ui.screens.Platform
import wordperch.ui.tokens.Device

/** Preserve the remote layout and the short landscape phone controls. */
internal fun readerLayout(current: Device, window: DpSize): Device = when {
    current == Device.TV || !window.isSpecified || window.width <= 0.dp || window.height <= 0.dp -> current
    minOf(window.width, window.height) >= 600.dp -> Device.TABLET
    else -> Device.PHONE
}

class AndroidPlatform(private val context: Context) : Platform {
    override val systemReduceMotion: Boolean get() = !android.animation.ValueAnimator.areAnimatorsEnabled()
    override fun watchMotion(changed: () -> Unit): () -> Unit {
        val resolver = context.contentResolver
        val observer = object : android.database.ContentObserver(android.os.Handler(android.os.Looper.getMainLooper())) {
            override fun onChange(selfChange: Boolean) = changed()
        }
        val key = android.provider.Settings.Global.ANIMATOR_DURATION_SCALE
        resolver.registerContentObserver(android.provider.Settings.Global.getUriFor(key), false, observer)
        return { resolver.unregisterContentObserver(observer) }
    }

    override var device: Device by mutableStateOf(run {
        val ui = context.getSystemService(UiModeManager::class.java)
        val config = context.resources.configuration
        when {
            ui?.currentModeType == Configuration.UI_MODE_TYPE_TELEVISION -> Device.TV
            context.packageManager.hasSystemFeature("android.software.leanback_only") -> Device.TV
            config.smallestScreenWidthDp >= 600 -> Device.TABLET
            else -> Device.PHONE
        }
    })
        private set

    fun resize(window: DpSize) {
        device = readerLayout(device, window)
    }

    override val store: KeyValueStore = object : KeyValueStore {
        private val prefs = context.getSharedPreferences("wordperch", Context.MODE_PRIVATE)
        override fun get(key: String) = prefs.getString(key, null)
        override fun put(key: String, value: String) = prefs.edit().putString(key, value).apply()
        override fun remove(key: String) = prefs.edit().remove(key).apply()
    }

    override fun accounts(server: String, reader: String): wordperch.study.providers.PersonalAccounts? =
        if (!BuildConfig.DEBUG || device == Device.TV) null else runCatching {
            wordperch.connector.AndroidAccounts(context.applicationContext, server, reader)
        }.getOrNull()

    override val timeZone: String get() = java.util.TimeZone.getDefault().id
    // Android draws a font from a file, so each of the reader's fonts is written to the app's cache once (#144).
    override fun font(id: String, data: ByteArray, weight: Int, italic: Boolean): androidx.compose.ui.text.font.Font? = runCatching {
        val dir = java.io.File(context.cacheDir, "reader-fonts").apply { mkdirs() }
        val file = java.io.File(dir, id.filter { it.isLetterOrDigit() || it == '-' || it == '_' } + ".font")
        if (!file.exists() || file.length() != data.size.toLong()) file.writeBytes(data)
        androidx.compose.ui.text.font.Font(file, androidx.compose.ui.text.font.FontWeight(weight),
            if (italic) androidx.compose.ui.text.font.FontStyle.Italic else androidx.compose.ui.text.font.FontStyle.Normal)
    }.getOrNull()
    override val hyphenation: Boolean get() = true
    override val deviceName: String =
        Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME)?.takeIf { it.isNotBlank() }?.take(64)
            ?: "${Build.MANUFACTURER} ${Build.MODEL}".trim().take(64)

    /** Set by the activity while it shows: opens the system's speech prompt and returns what it heard. */
    var speech: (suspend () -> String?)? = null

    /** Set by the activity while it shows: its window's brightness, whether it stays upright, and whether it stays on. */
    var window: android.app.Activity? = null
        set(value) {
            field = value
            if (value != null) keepOn(value)
        }
    private var awake = false
    override fun keepScreenOn(on: Boolean) {
        awake = on
        window?.let(::keepOn)
    }
    private fun keepOn(a: android.app.Activity) = a.runOnUiThread {
        if (awake) a.window.addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        else a.window.clearFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    }
    private val tv = context.packageManager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_LEANBACK)
    private val phone = context.resources.configuration.smallestScreenWidthDp < 600
    override val canSetBrightness: Boolean get() = !tv
    override fun systemBarContrast(lightBackground: Boolean) {
        val activity = window ?: return
        val window = activity.window
        androidx.core.view.WindowCompat.getInsetsController(window, window.decorView).apply {
            isAppearanceLightStatusBars = lightBackground
            isAppearanceLightNavigationBars = lightBackground
        }
    }
    override fun screenBrightness(level: Float?) {
        val a = window ?: return
        a.runOnUiThread {
            a.window.attributes = a.window.attributes.apply {
                screenBrightness = level?.coerceIn(0.05f, 1f) ?: android.view.WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
            }
        }
    }
    override val canLockPortrait: Boolean get() = !tv && phone
    override fun lockPortrait(on: Boolean) {
        val a = window ?: return
        a.runOnUiThread {
            a.requestedOrientation = if (on) android.content.pm.ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
                else android.content.pm.ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
    }

    /**
     * Development builds only: words to "hear" in place of the system's speech prompt, for emulators that have none
     * (`--es wp.heard "…"`). Each listen hears them once more.
     */
    var heard: String? = null

    override val screenReaderOn: Boolean
        get() = context.getSystemService(android.view.accessibility.AccessibilityManager::class.java)?.isTouchExplorationEnabled == true
    override val canListen: Boolean
        get() = heard != null || speech != null &&
            context.packageManager.queryIntentActivities(Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH), 0).isNotEmpty()

    override suspend fun listen(): String? = heard ?: speech?.invoke()

    override val speaker: wordperch.ui.screens.Speaker by lazy { AndroidSpeaker(context) }

    override fun share(text: String): wordperch.ui.screens.Shared = if (runCatching {
        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)
        context.startActivity(Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }.isSuccess) wordperch.ui.screens.Shared.SHARED else wordperch.ui.screens.Shared.NONE

    override val canShareImages: Boolean get() = device != Device.TV

    override fun encodePng(image: androidx.compose.ui.graphics.ImageBitmap): ByteArray? = runCatching {
        java.io.ByteArrayOutputStream().use { out ->
            image.asAndroidBitmap().compress(android.graphics.Bitmap.CompressFormat.PNG, 100, out)
            out.toByteArray()
        }
    }.getOrNull()

    override fun shareImage(png: ByteArray, text: String): wordperch.ui.screens.Shared = if (runCatching {
        File(context.cacheDir, "quotes").apply { mkdirs() }.resolve(QuotePictures.NAME).writeBytes(png)
        val uri = QuotePictures.uri(context.packageName)
        val send = Intent(Intent.ACTION_SEND).setType("image/png").putExtra(Intent.EXTRA_STREAM, uri).putExtra(Intent.EXTRA_TEXT, text)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        send.clipData = android.content.ClipData.newRawUri(null, uri)
        context.startActivity(Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_GRANT_READ_URI_PERMISSION))
    }.isSuccess) wordperch.ui.screens.Shared.SHARED else wordperch.ui.screens.Shared.NONE

    override fun openUrl(url: String) {
        if (!url.startsWith("https://")) return
        runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
    }

    // A Custom Tab (#155): the Custom Tabs protocol is only these intent extras, so no library is needed. A browser
    // without Custom Tabs opens the page as a normal view.
    override fun openSignIn(url: String) {
        if (!url.startsWith("https://")) return
        val tab = Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            .putExtras(android.os.Bundle().apply { putBinder("android.support.customtabs.extra.SESSION", null) })
            .putExtra("android.support.customtabs.extra.SHARE_STATE", 2)
        runCatching { context.startActivity(tab) }.onFailure { openUrl(url) }
    }

    // Saved books live in the app's own folder, one file each; a half-written file never replaces a whole one.
    override val files: FileStore = object : FileStore {
        private val dir = File(context.filesDir, "saved").apply { mkdirs() }
        override fun read(name: String) = File(dir, name).takeIf { it.isFile }?.readText()
        override fun write(name: String, text: String) = runCatching {
            val part = File(dir, "$name.part")
            part.writeText(text)
            part.renameTo(File(dir, name))
        }.getOrDefault(false)
        override fun delete(name: String) { File(dir, name).delete() }
    }

    /** Set by the activity while it shows: asks for the alert permission and returns whether it was given. */
    var askAlerts: (suspend () -> Boolean)? = null

    /** Set by the activity while it shows: asks for the microphone, for Talk through the server (#170). */
    var askMicrophone: (suspend () -> Boolean)? = null

    override fun voiceAudio() = if (device == Device.TV) null else AndroidVoiceAudio(context) { askMicrophone }

    override val canAlert: Boolean get() = device != Device.TV

    override suspend fun allowAlerts(): Boolean {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return false
        if (Build.VERSION.SDK_INT >= 33 &&
            context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) return askAlerts?.invoke() == true && manager.areNotificationsEnabled()
        return manager.areNotificationsEnabled()
    }

    override fun alert(id: String, title: String, body: String) {
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        if (manager.getNotificationChannel("news") == null) {
            manager.createNotificationChannel(NotificationChannel("news", "News from your server", NotificationManager.IMPORTANCE_DEFAULT).apply {
                description = "New books, X-Ray guides and replies from your server's admin."
            })
        }
        val open = PendingIntent.getActivity(context, 0,
            Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_NEW_TASK)
                .putExtra("wp.open", "inbox"), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val alert = Notification.Builder(context, "news").setSmallIcon(R.drawable.ic_alert).setContentTitle(title).setContentText(body)
            .setContentIntent(open).setAutoCancel(true).build()
        runCatching { manager.notify(id.hashCode(), alert) }
    }

    override fun utcOffsetMinutes(): Int = java.util.TimeZone.getDefault().getOffset(System.currentTimeMillis()) / 60_000

    // While WordPerch is closed: pushed through a UnifiedPush distributor if the reader has one, else checked now and then.
    override val push: wordperch.ui.screens.PushChannel? by lazy { if (device == Device.TV) null else UnifiedPushChannel(context) }
    override val checksInBackground: Boolean get() = device != Device.TV
    override fun backgroundChecks(on: Boolean) = InboxCheckJob.schedule(context, on && device != Device.TV)
    override val remindsLocally: Boolean get() = device == Device.PHONE || device == Device.TABLET
    override val reminderSlackSeconds: Long get() = ReadingReminder.WINDOW_MS / 1000
    override fun scheduleReminders(at: List<Long>, title: String, body: String) = ReadingReminder.schedule(context, at, title, body)
}
