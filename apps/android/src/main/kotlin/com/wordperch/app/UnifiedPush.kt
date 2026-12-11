package com.wordperch.app

import android.app.BroadcastOptions
import android.app.PendingIntent
import android.app.Service
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Binder
import android.os.Build
import android.os.IBinder
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.Json
import wordperch.client.PushConfig
import wordperch.client.PushMessage
import wordperch.ui.screens.DeviceAlerts
import wordperch.ui.screens.PushChannel
import wordperch.ui.screens.PushEndpoint
import java.security.interfaces.ECPrivateKey
import java.security.interfaces.ECPublicKey
import java.util.UUID

/**
 * UnifiedPush (connector spec AND_3), spoken in plain intents. The reader installs a distributor, such as ntfy, and
 * WordPerch registers with it; the server then posts encrypted messages to the endpoint the distributor hands back.
 * No Google service is involved, and without a distributor the device checks in the background instead.
 */
class UnifiedPushChannel(private val context: Context) : PushChannel {
    private val prefs = context.getSharedPreferences("wordperch.push", Context.MODE_PRIVATE)

    override val route: String get() = "${distributorLabel() ?: "your UnifiedPush app"}, from your server"
    override val unavailableHint = "Install a UnifiedPush app, such as ntfy, to get news while WordPerch is closed. Until then it checks now and then."

    /** The distributor apps installed: those that take a REGISTER broadcast. */
    private fun distributors(): List<String> =
        context.packageManager.queryBroadcastReceivers(Intent(REGISTER), 0).map { it.activityInfo.packageName }.distinct().filter { it != context.packageName }

    /** The one to use: the one already chosen if it's still here, else the system's default for unifiedpush:// links. */
    private fun distributor(): String? {
        val installed = distributors()
        prefs.getString("distributor", null)?.takeIf { it in installed }?.let { return it }
        val preferred = context.packageManager.resolveActivity(Intent(Intent.ACTION_VIEW, Uri.parse("unifiedpush://link")), 0)?.activityInfo?.packageName
        return (preferred?.takeIf { it in installed } ?: installed.sorted().firstOrNull())?.also { prefs.edit().putString("distributor", it).apply() }
    }

    private fun distributorLabel(): String? = prefs.getString("distributor", null)?.let { pkg ->
        runCatching { context.packageManager.getApplicationLabel(context.packageManager.getApplicationInfo(pkg, 0)).toString() }.getOrNull()
    }

    override suspend fun subscribe(config: PushConfig): PushEndpoint? {
        val target = distributor() ?: return null
        val keys = keys()
        val token = UUID.randomUUID().toString()
        val waiting = CompletableDeferred<String?>()
        pending = token to waiting
        prefs.edit().putString("token", token).putString("vapid", config.webPushKey).remove("endpoint").apply()
        send(target, Intent(REGISTER).putExtra("token", token).putExtra("vapid", config.webPushKey)
            .putExtra("application", context.packageName).putExtra("message", "News from your server"))
        val endpoint = withTimeoutOrNull(20_000) { waiting.await() } ?: prefs.getString("endpoint", null)
        pending = null
        return endpoint?.let {
            PushEndpoint("unifiedpush", it, PushKeys.b64(PushKeys.raw(keys.first.public as ECPublicKey)), PushKeys.b64(keys.second))
        }
    }

    override suspend fun unsubscribe() {
        val target = prefs.getString("distributor", null)
        val token = prefs.getString("token", null)
        if (target != null && token != null) runCatching { send(target, Intent(UNREGISTER).putExtra("token", token)) }
        prefs.edit().remove("token").remove("endpoint").apply()
    }

    /** This device's keys, made once: the server encrypts to the public key; only this app holds the private one. */
    internal fun keys(): Pair<java.security.KeyPair, ByteArray> {
        val pub = prefs.getString("p256dh", null); val priv = prefs.getString("private", null); val auth = prefs.getString("auth", null)
        if (pub != null && priv != null && auth != null) return PushKeys.keys(PushKeys.unb64(pub), PushKeys.unb64(priv)) to PushKeys.unb64(auth)
        val made = PushKeys.newKeys(); val secret = PushKeys.newAuth()
        prefs.edit().putString("p256dh", PushKeys.b64(PushKeys.raw(made.public as ECPublicKey)))
            .putString("private", PushKeys.b64(PushKeys.raw(made.private as ECPrivateKey))).putString("auth", PushKeys.b64(secret)).commit()
        return made to secret
    }

    /** Sends to the distributor, saying who we are: a PendingIntent before Android 14, the sender's identity after. */
    internal fun send(target: String, intent: Intent) {
        intent.setPackage(target)
        intent.putExtra("pi", PendingIntent.getBroadcast(context, 0, Intent("com.wordperch.app.PUSH_IDENTITY").setPackage(context.packageName), PendingIntent.FLAG_IMMUTABLE))
        if (Build.VERSION.SDK_INT >= 34) context.sendBroadcast(intent, null, BroadcastOptions.makeBasic().setShareIdentityEnabled(true).toBundle())
        else context.sendBroadcast(intent)
    }

    companion object {
        const val REGISTER = "org.unifiedpush.android.distributor.REGISTER"
        const val UNREGISTER = "org.unifiedpush.android.distributor.UNREGISTER"
        const val ACK = "org.unifiedpush.android.distributor.MESSAGE_ACK"
        /** The registration being waited on, if any: its token, and where the endpoint goes when it arrives. */
        @Volatile internal var pending: Pair<String, CompletableDeferred<String?>>? = null
    }
}

/** What distributors send back: endpoints, messages, and the end of a registration. */
class UnifiedPushReceiver : BroadcastReceiver() {
    private val json = Json { ignoreUnknownKeys = true }

    override fun onReceive(context: Context, intent: Intent) {
        val prefs = context.getSharedPreferences("wordperch.push", Context.MODE_PRIVATE)
        val token = intent.getStringExtra("token")
        // Only the registration this app made: anything else is ignored. Messages are also sealed for this device.
        if (token == null || token != prefs.getString("token", null)) return
        when (intent.action) {
            "org.unifiedpush.android.connector.NEW_ENDPOINT" -> {
                val endpoint = intent.getStringExtra("endpoint")?.takeIf { it.startsWith("https://") || it.startsWith("http://") } ?: return
                val previous = prefs.getString("endpoint", null)
                prefs.edit().putString("endpoint", endpoint).apply()
                val waiting = UnifiedPushChannel.pending
                if (waiting != null && waiting.first == token) waiting.second.complete(endpoint)
                // The distributor moved us while nobody was waiting: tell the server the new address.
                else if (previous != null && previous != endpoint) background(context) { platform ->
                    val server = platform.store.get("server") ?: return@background
                    val client = platform.client(server, wordperch.client.StoredCookies(platform.store))
                    try { DeviceAlerts(platform).sync(client) } finally { client.close() }
                }
            }
            "org.unifiedpush.android.connector.MESSAGE" -> {
                val body = intent.getByteArrayExtra("bytesMessage") ?: return
                intent.getStringExtra("id")?.let { id ->
                    prefs.getString("distributor", null)?.let { target ->
                        runCatching { UnifiedPushChannel(context).send(target, Intent(UnifiedPushChannel.ACK).putExtra("token", token).putExtra("id", id)) }
                    }
                }
                val (keys, auth) = UnifiedPushChannel(context).keys()
                val message = runCatching { json.decodeFromString(PushMessage.serializer(), PushKeys.decrypt(body, keys, auth).decodeToString()) }.getOrNull() ?: return
                DeviceAlerts(AndroidPlatform(context.applicationContext)).pushed(message)
            }
            "org.unifiedpush.android.connector.UNREGISTERED", "org.unifiedpush.android.connector.REGISTRATION_FAILED" -> {
                prefs.edit().remove("endpoint").apply()
                UnifiedPushChannel.pending?.takeIf { it.first == token }?.second?.complete(null)
            }
        }
    }

    private fun background(context: Context, work: suspend (AndroidPlatform) -> Unit) {
        val done = goAsync()
        CoroutineScope(SupervisorJob() + Dispatchers.IO).launch {
            try { work(AndroidPlatform(context.applicationContext)) } catch (_: Exception) {} finally { done.finish() }
        }
    }
}

/** A distributor binds here for a few seconds to let the app run while it handles a message (AND_3). */
class RaiseToForegroundService : Service() {
    private val binder = Binder()
    override fun onBind(intent: Intent?): IBinder = binder
}

/**
 * The background check: where nothing can push to this device, the system runs this now and then (every 15 minutes
 * at best, with a network) to read the Inbox and alert for what this device allows.
 */
class InboxCheckJob : JobService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onStartJob(params: JobParameters): Boolean {
        scope.launch {
            val ok = runCatching { DeviceAlerts.checkInBackground(AndroidPlatform(applicationContext)) }.getOrDefault(false)
            jobFinished(params, !ok)
        }
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean = true

    companion object {
        private const val ID = 4701

        /** Starts or stops the periodic check. A scheduler that refuses leaves alerts working while the app is open. */
        fun schedule(context: Context, on: Boolean) = runCatching {
            val jobs = context.getSystemService(JobScheduler::class.java) ?: return@runCatching
            if (!on) { jobs.cancel(ID); return@runCatching }
            if (jobs.getPendingJob(ID) != null) return@runCatching
            jobs.schedule(JobInfo.Builder(ID, ComponentName(context, InboxCheckJob::class.java))
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setPeriodic(15 * 60_000L)
                .setPersisted(true)
                .build())
        }.let { }
    }
}
