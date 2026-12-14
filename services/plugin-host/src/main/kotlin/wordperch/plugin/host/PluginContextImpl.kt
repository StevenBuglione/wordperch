package wordperch.plugin.host

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.Hook
import wordperch.plugin.api.HttpResult
import wordperch.plugin.api.Permission
import wordperch.plugin.api.PermissionDenied
import wordperch.plugin.api.ReaderEvents
import wordperch.plugin.api.PluginContext
import wordperch.plugin.api.PluginEndpoint
import wordperch.plugin.api.PluginView
import wordperch.plugin.api.PluginHttp
import wordperch.plugin.api.PluginLog
import wordperch.plugin.api.PluginManifest
import wordperch.plugin.api.PluginSettings
import wordperch.plugin.api.PluginStorage
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.time.Duration
import kotlin.time.Duration as KotlinDuration

/** The [PluginContext] one loaded plugin sees. Every service checks the owner's grant. */
internal class PluginContextImpl(
    private val loaded: LoadedPlugin,
    private val host: PluginHost,
) : PluginContext {
    override val manifest: PluginManifest get() = loaded.archive.manifest
    private val id get() = manifest.id
    private fun granted(permission: String) = permission in loaded.granted

    private fun require(permission: String) {
        if (!granted(permission)) throw PermissionDenied(permission)
    }

    override val log: PluginLog = object : PluginLog {
        override fun info(message: String) = host.log("plugin $id: ${message.take(2000)}")
        override fun warn(message: String, error: Throwable?) =
            host.log("plugin $id warning: ${message.take(2000)}${error?.let { " (${it.javaClass.simpleName}: ${it.message})" } ?: ""}")
    }

    override val settings: PluginSettings = object : PluginSettings {
        override fun get(key: String): String? = host.state.record(id)?.settings?.get(key)
    }

    override val storage: PluginStorage = object : PluginStorage {
        private fun checkKey(key: String) = kotlin.require(key.length in 1..200) { "Keys are 1 to 200 characters." }
        override fun get(key: String): String? { require(Permission.STORAGE); checkKey(key); return host.state.get(id, key) }
        override fun put(key: String, value: String) {
            require(Permission.STORAGE)
            checkKey(key)
            kotlin.require(value.length <= 1_000_000) { "Values are limited to one million characters." }
            host.state.put(id, key, value)
        }
        override fun delete(key: String) { require(Permission.STORAGE); host.state.remove(id, key) }
        override fun keys(prefix: String): List<String> { require(Permission.STORAGE); return host.state.keys(id, prefix) }
    }

    override val http: PluginHttp = object : PluginHttp {
        override suspend fun get(url: String, headers: Map<String, String>): HttpResult =
            send(url, headers) { it.GET() }

        override suspend fun post(url: String, body: String, contentType: String, headers: Map<String, String>): HttpResult {
            kotlin.require(body.length <= MAX_SENT) { "Requests are limited to 1 MiB." }
            return send(url, headers + ("Content-Type" to contentType)) { it.POST(HttpRequest.BodyPublishers.ofString(body)) }
        }

        private suspend fun send(url: String, headers: Map<String, String>, method: (HttpRequest.Builder) -> HttpRequest.Builder): HttpResult {
            val uri = URI(url)
            val host = uri.host?.lowercase() ?: throw IllegalArgumentException("The address has no host.")
            val loopbackTest = this@PluginContextImpl.host.options.allowLoopbackHttp && uri.scheme == "http" && host in setOf("127.0.0.1", "localhost")
            kotlin.require(uri.scheme == "https" || loopbackTest) { "Plugins may only use https." }
            kotlin.require(uri.userInfo == null) { "Addresses may not carry credentials." }
            val allowed = loaded.granted.filter { it.startsWith(Permission.NETWORK_PREFIX) }
                .map { it.removePrefix(Permission.NETWORK_PREFIX) }
                .any { pattern -> if (pattern.startsWith("*.")) host.endsWith(pattern.substring(1)) else host == pattern }
            if (!allowed) throw PermissionDenied(Permission.network(host))
            val request = method(HttpRequest.newBuilder(uri)).timeout(Duration.ofSeconds(30))
                .header("User-Agent", "WordPerch-plugin/${manifest.id}")
            for ((name, value) in headers) request.header(name, value)
            return withContext(Dispatchers.IO) {
                val response = this@PluginContextImpl.host.httpClient.send(request.build(), HttpResponse.BodyHandlers.ofInputStream())
                val body = response.body().use { it.readNBytes(MAX_BODY + 1) }
                if (body.size > MAX_BODY) throw IllegalStateException("The response is larger than 4 MiB.")
                HttpResult(response.statusCode(), body.decodeToString(), response.headers().map())
            }
        }
    }

    override fun <T : Any> contribute(point: ExtensionPoint<T>, extension: T) {
        for (permission in point.requires) require(permission)
        if (extension is Hook) {
            kotlin.require(Regex("[a-z0-9-]{1,40}").matches(extension.id)) { "A hook's id is 1 to 40 lowercase letters, digits and dashes." }
            kotlin.require(extension.events.isNotEmpty() && extension.events.all { it in ReaderEvents.KINDS }) { "A hook takes known events only." }
            for (kind in extension.events) require(ReaderEvents.permission(kind))
            val clash = loaded.contributions.any { (p, e) -> p == ExtensionPoint.Hooks && e is Hook && e.id == extension.id }
            kotlin.require(!clash) { "The hook ${extension.id} is already registered." }
        }
        if (extension is PluginView) {
            // A view's id and actions name the call that runs them (#107), so they are plain words, and ids don't repeat.
            kotlin.require(Regex("[a-z0-9-]{1,40}").matches(extension.id)) { "A view's id is 1 to 40 lowercase letters, digits and dashes." }
            kotlin.require(extension.actions.size <= 50 && extension.actions.all { Regex("[a-z0-9-]{1,40}").matches(it) }) {
                "A view declares at most 50 actions, each 1 to 40 lowercase letters, digits and dashes."
            }
            val clash = loaded.contributions.any { (p, e) -> p == ExtensionPoint.Views && e is PluginView && e.id == extension.id }
            kotlin.require(!clash) { "The view ${extension.id} is already registered." }
        }
        if (extension is PluginEndpoint) {
            val clash = loaded.contributions.any { (p, e) -> p == ExtensionPoint.Endpoints && e is PluginEndpoint && e.method == extension.method && e.path == extension.path }
            kotlin.require(!clash) { "The endpoint ${extension.method} ${extension.path} is already registered." }
        }
        check(!loaded.closing) { "The plugin is stopping." }
        loaded.contributions += point to extension
    }

    override fun schedule(name: String, every: KotlinDuration, task: suspend () -> Unit) {
        kotlin.require(every.inWholeSeconds >= 1) { "Scheduled tasks run at most once a second." }
        loaded.scope.launch {
            while (isActive) {
                delay(every)
                if (!loaded.tryAcquire()) return@launch
                try {
                    task()
                } catch (cancelled: CancellationException) {
                    throw cancelled
                } catch (error: Throwable) {
                    log.warn("scheduled task '$name' failed", error)
                } finally {
                    loaded.release()
                }
            }
        }
    }

    override fun onStop(action: () -> Unit) {
        loaded.stops += action
    }

    companion object {
        const val MAX_BODY = 4 * 1024 * 1024
        const val MAX_SENT = 1024 * 1024

        fun defaultClient(): HttpClient = HttpClient.newBuilder()
            .followRedirects(HttpClient.Redirect.NEVER)
            .connectTimeout(Duration.ofSeconds(10))
            .build()
    }
}
