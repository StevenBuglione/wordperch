package wordperch.plugin.host

import kotlinx.coroutines.CoroutineName
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.ThreadContextElement
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.SettingSpec
import wordperch.plugin.api.SettingType
import wordperch.plugin.api.WordPerchPlugin
import java.lang.ref.WeakReference
import java.net.http.HttpClient
import java.nio.file.FileSystems
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption
import java.nio.file.StandardWatchEventKinds
import java.time.Instant
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.thread
import kotlin.concurrent.withLock
import kotlin.coroutines.CoroutineContext
import kotlin.io.path.deleteIfExists
import kotlin.io.path.getLastModifiedTime
import kotlin.io.path.listDirectoryEntries
import kotlin.io.path.name
import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds

/**
 * Installs, loads, upgrades and unloads plugins while the server runs.
 *
 * The plugins directory is the source of truth for what is installed: a JAR dropped in is
 * picked up, a JAR replaced is upgraded, a JAR removed is unloaded. The admin API writes the same
 * directory. [reconcile] brings the running set in line with the directory and the owner's
 * decisions in [state]; the watcher calls it whenever the directory changes.
 */
class PluginHost(
    val directory: Path,
    internal val state: PluginStateStore,
    internal val options: Options = Options(),
    private val hostLoader: ClassLoader = PluginHost::class.java.classLoader,
    internal val httpClient: HttpClient = PluginContextImpl.defaultClient(),
    val log: (String) -> Unit = { System.err.println(it) },
) : AutoCloseable {

    data class Options(
        /** How long an unload waits for calls already in progress. */
        val drainTimeout: Duration = 10.seconds,
        /** Lets tests reach a plugin's fake upstream over loopback http. Never set in production. */
        val allowLoopbackHttp: Boolean = false,
        /**
         * Lets [wasmLibrary] run a WebAssembly library guest: the #94 spike, off by default. The server never sets it,
         * and nothing loads a Wasm plugin from the plugins folder; see docs/v2.0/platform/wasm-runtime.md.
         */
        val wasmPlugins: Boolean = false,
    )

    private val lock = ReentrantLock()
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default + CoroutineName("plugin-host"))
    private val runtime = directory.resolve(".runtime")
    private val incoming = directory.resolve(".incoming")
    private val loaded = linkedMapOf<String, LoadedPlugin>()
    private val known = linkedMapOf<String, Entry>()
    private val failures = mutableMapOf<String, Pair<String, String>>()
    private val retired = CopyOnWriteArrayList<Retired>()
    private val listeners = CopyOnWriteArrayList<() -> Unit>()
    @Volatile private var watcher: Thread? = null
    @Volatile private var unsettled = false

    private sealed interface Entry {
        val file: Path
        data class Valid(val archive: PluginArchive) : Entry { override val file get() = archive.file }
        data class Invalid(override val file: Path, val problem: String) : Entry
    }

    private class Retired(val id: String, val version: String, val loader: WeakReference<ClassLoader>, val at: Instant)

    init {
        Files.createDirectories(directory)
        Files.createDirectories(incoming)
        if (Files.isDirectory(runtime)) runtime.toFile().deleteRecursively()
        Files.createDirectories(runtime)
    }

    /**
     * A library provider whose logic runs in the WebAssembly [module], reaching nothing but [upstream] (#94). Refused
     * unless [Options.wasmPlugins] is set.
     */
    fun wasmLibrary(module: ByteArray, upstream: wordperch.plugin.host.wasm.WasmUpstream): wordperch.plugin.api.library.LibraryProvider {
        check(options.wasmPlugins) { "WebAssembly plugins are off." }
        return wordperch.plugin.host.wasm.WasmLibraryProvider(module, upstream)
    }

    /** Whether tests may reach plugin upstreams and stand-in registries over loopback http. Never in production. */
    val allowsLoopbackHttp: Boolean get() = options.allowLoopbackHttp

    /** Called after every change to the running set, for example to refresh provider lists. */
    fun onChange(listener: () -> Unit) {
        listeners += listener
    }

    /** Brings the running plugins in line with the directory and the owner's decisions. */
    fun reconcile(): List<PluginInfo> = lock.withLock {
        val seen = mutableSetOf<String>()
        known.clear()
        val now = System.currentTimeMillis()
        val files = directory.listDirectoryEntries("*.jar").sortedBy { it.name }
        unsettled = false
        for (file in files) {
            // A file still being copied in is picked up on the next pass.
            if (now - file.getLastModifiedTime().toMillis() < SETTLE.inWholeMilliseconds) {
                unsettled = true
                loaded.values.firstOrNull { it.archive.file == file }?.let { seen += it.archive.manifest.id }
                continue
            }
            val archive = try {
                PluginArchive.read(file)
            } catch (invalid: InvalidPlugin) {
                known["file:${file.name}"] = Entry.Invalid(file, invalid.message ?: "invalid plugin")
                continue
            }
            val id = archive.manifest.id
            if (!seen.add(id)) {
                known["file:${file.name}"] = Entry.Invalid(file, "Another file already provides '$id'.")
                continue
            }
            known[id] = Entry.Valid(archive)
            val current = loaded[id]
            val wanted = blocker(archive) == null
            if (current != null && (!wanted || current.archive.sha256 != archive.sha256)) unload(current)
            if (wanted && loaded[id] == null && failures[id]?.first != archive.sha256) load(archive)
        }
        for (id in loaded.keys.toList()) if (id !in seen) loaded[id]?.let(::unload)
        failures.keys.retainAll(seen)
        notifyListeners()
        list()
    }

    /** Every plugin in the directory, running or not, with what it needs before it can run. */
    fun list(): List<PluginInfo> = lock.withLock {
        known.values.map { entry ->
            when (entry) {
                is Entry.Invalid -> PluginInfo(
                    id = entry.file.name, name = entry.file.name, version = "", description = "", author = "",
                    status = PluginStatus.INVALID, problem = entry.problem, file = entry.file.name,
                )
                is Entry.Valid -> info(entry.archive)
            }
        }
    }

    fun info(id: String): PluginInfo? = list().firstOrNull { it.id == id }

    private fun info(archive: PluginArchive): PluginInfo {
        val manifest = archive.manifest
        val record = state.record(manifest.id)
        val failure = failures[manifest.id]?.takeIf { it.first == archive.sha256 }?.second
        val blocker = blocker(archive)
        val status = when {
            loaded[manifest.id]?.archive?.sha256 == archive.sha256 -> PluginStatus.ACTIVE
            failure != null -> PluginStatus.FAILED
            else -> blocker ?: PluginStatus.FAILED
        }
        return PluginInfo(
            id = manifest.id, name = manifest.name, version = manifest.version,
            description = manifest.description, author = manifest.author, status = status,
            problem = failure ?: missingSettings(archive, record).takeIf { it.isNotEmpty() }?.let { "Set ${it.joinToString()} first." },
            file = archive.file.name, sha256 = archive.sha256,
            permissions = manifest.permissions, granted = record?.granted?.toList()?.sorted() ?: emptyList(),
            settings = manifest.settings.map { spec ->
                SettingInfo(spec, isSet = !record?.settings?.get(spec.key).isNullOrEmpty(),
                    value = record?.settings?.get(spec.key)?.takeIf { spec.type != SettingType.SECRET })
            },
        )
    }

    /** Why [archive] should not run now, or null when it should. */
    private fun blocker(archive: PluginArchive): PluginStatus? {
        val record = state.record(archive.manifest.id) ?: return PluginStatus.AWAITING_APPROVAL
        if (!record.granted.containsAll(archive.manifest.permissions)) return PluginStatus.AWAITING_APPROVAL
        if (!record.enabled) return PluginStatus.DISABLED
        if (missingSettings(archive, record).isNotEmpty()) return PluginStatus.NEEDS_SETTINGS
        return null
    }

    private fun missingSettings(archive: PluginArchive, record: PluginRecord?) =
        archive.manifest.settings.filter { it.required && record?.settings?.get(it.key).isNullOrEmpty() }.map { it.key }

    /** Checks [bytes] and places them in the directory, replacing an older version. */
    fun install(bytes: ByteArray): PluginInfo {
        require(bytes.size <= PluginArchive.MAX_BYTES) { "The plugin is larger than 64 MiB." }
        val temp = Files.createTempFile(incoming, "upload-", ".jar")
        try {
            Files.write(temp, bytes)
            val archive = PluginArchive.read(temp)
            val target = directory.resolve("${archive.manifest.id}.jar")
            lock.withLock {
                for (other in directory.listDirectoryEntries("*.jar")) {
                    if (other != target && runCatching { PluginArchive.read(other).manifest.id }.getOrNull() == archive.manifest.id) {
                        other.deleteIfExists()
                    }
                }
                Files.move(temp, target, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE)
                // The upload is complete, so it need not wait for the settle time.
                Files.setLastModifiedTime(target, java.nio.file.attribute.FileTime.fromMillis(System.currentTimeMillis() - SETTLE.inWholeMilliseconds))
                reconcile()
                return info(archive.manifest.id) ?: error("The plugin disappeared during installation.")
            }
        } finally {
            temp.deleteIfExists()
        }
    }

    /** Unloads and removes a plugin. Its settings and storage go too unless [keepData]. */
    fun uninstall(id: String, keepData: Boolean = false): Boolean = lock.withLock {
        val entry = known[id] as? Entry.Valid ?: return false
        entry.file.deleteIfExists()
        reconcile()
        if (!keepData) state.delete(id)
        true
    }

    /** Grants exactly the permissions the installed version asks for, and turns the plugin on. */
    fun approve(id: String, permissions: Collection<String>): PluginInfo = lock.withLock {
        val archive = (known[id] as? Entry.Valid)?.archive ?: throw NoSuchElementException(id)
        val requested = archive.manifest.permissions.toSet()
        require(permissions.toSet() == requested) { "Approve the exact permissions the plugin requests." }
        val record = state.record(id)
        state.save(PluginRecord(id, enabled = true, granted = requested, settings = record?.settings ?: emptyMap()))
        failures.remove(id)
        reconcile()
        info(archive)
    }

    fun setEnabled(id: String, enabled: Boolean): PluginInfo = lock.withLock {
        val archive = (known[id] as? Entry.Valid)?.archive ?: throw NoSuchElementException(id)
        val record = state.record(id) ?: PluginRecord(id, false, emptySet(), emptyMap())
        state.save(record.copy(enabled = enabled))
        if (enabled) failures.remove(id)
        reconcile()
        info(archive)
    }

    /** Saves setting values. An empty value clears a setting. A running plugin reads them live. */
    fun configure(id: String, values: Map<String, String>): PluginInfo = lock.withLock {
        val archive = (known[id] as? Entry.Valid)?.archive ?: throw NoSuchElementException(id)
        val specs = archive.manifest.settings.associateBy { it.key }
        for ((key, value) in values) {
            val spec = specs[key] ?: throw IllegalArgumentException("Unknown setting '$key'.")
            require(value.length <= 4000) { "Setting values are limited to 4000 characters." }
            if (spec.type == SettingType.BOOLEAN) require(value in setOf("", "true", "false")) { "'$key' is true or false." }
        }
        val record = state.record(id) ?: PluginRecord(id, false, emptySet(), emptyMap())
        val merged = (record.settings + values).filterValues { it.isNotEmpty() }
        state.save(record.copy(settings = merged))
        failures.remove(id)
        reconcile()
        info(archive)
    }

    /** The extensions running plugins contribute to [point], in plugin id order. */
    fun <T : Any> extensions(point: ExtensionPoint<T>): List<Extension<T>> {
        val running = lock.withLock { loaded.values.toList() }
        return running.filter { !it.closing }.flatMap { plugin ->
            plugin.contributions.filter { it.first == point }.map {
                @Suppress("UNCHECKED_CAST")
                Extension(plugin.archive.manifest.id, plugin.archive.manifest.name, it.second as T, plugin)
            }
        }
    }

    fun granted(id: String): Set<String> = lock.withLock { loaded[id]?.granted ?: emptySet() }

    /** Unloaded plugins whose code the JVM still holds. Stays non-empty only if a plugin leaks. */
    fun retainedLoaders(): List<String> {
        retired.removeIf { it.loader.get() == null }
        return retired.map { "${it.id} ${it.version} (unloaded ${it.at})" }
    }

    /**
     * Watches the directory so a copied, replaced or deleted JAR takes effect within seconds.
     * Polling backs up the file system's events, which some mounts do not deliver.
     */
    fun watch(poll: Duration = 2.seconds) {
        if (watcher != null) return
        val wake = java.util.concurrent.Semaphore(0)
        watcher = thread(name = "plugin-directory-watch", isDaemon = true) {
            try {
                FileSystems.getDefault().newWatchService().use { service ->
                    directory.register(service, StandardWatchEventKinds.ENTRY_CREATE,
                        StandardWatchEventKinds.ENTRY_DELETE, StandardWatchEventKinds.ENTRY_MODIFY)
                    while (!Thread.currentThread().isInterrupted) {
                        val key = service.take()
                        key.pollEvents()
                        key.reset()
                        wake.release()
                    }
                }
            } catch (_: InterruptedException) {
            } catch (_: java.nio.file.ClosedWatchServiceException) {
            }
        }
        scope.launch(Dispatchers.IO) {
            var fingerprint = ""
            while (isActive) {
                val now = fingerprint()
                if (now != fingerprint || unsettled) {
                    try {
                        reconcile()
                        fingerprint = now
                    } catch (error: Exception) {
                        log("plugin directory scan failed: ${error.message}")
                    }
                }
                // Wake on a file system event or after the poll interval, whichever comes first.
                val deadline = System.nanoTime() + poll.inWholeNanoseconds
                while (isActive && System.nanoTime() < deadline) {
                    if (wake.tryAcquire()) {
                        delay(SETTLE + 50.milliseconds)
                        wake.drainPermits()
                        break
                    }
                    delay(100.milliseconds)
                }
            }
        }
    }

    private fun fingerprint(): String = directory.listDirectoryEntries("*.jar").sortedBy { it.name }.joinToString("|") {
        "${it.name}:${Files.size(it)}:${it.getLastModifiedTime().toMillis()}"
    }

    override fun close() {
        watcher?.interrupt()
        scope.cancel()
        lock.withLock {
            for (plugin in loaded.values.toList()) unload(plugin)
        }
    }

    private fun load(archive: PluginArchive) {
        val manifest = archive.manifest
        val copy = runtime.resolve("${manifest.id}-${archive.sha256.take(12)}.jar")
        Files.copy(archive.file, copy, StandardCopyOption.REPLACE_EXISTING)
        val loader = IsolatingClassLoader(copy, hostLoader, "plugin:${manifest.id}@${manifest.version}")
        val record = state.record(manifest.id)!!
        val plugin = LoadedPlugin(archive, loader, copy, record.granted, CoroutineScope(
            scope.coroutineContext + SupervisorJob(scope.coroutineContext[kotlinx.coroutines.Job]) +
                ContextClassLoader(loader) + CoroutineName("plugin-${manifest.id}"),
        ))
        try {
            val instance = withContextLoader(loader) {
                val type = Class.forName(manifest.main, true, loader)
                require(WordPerchPlugin::class.java.isAssignableFrom(type)) { "${manifest.main} does not implement WordPerchPlugin." }
                val created = type.getDeclaredConstructor().newInstance() as WordPerchPlugin
                plugin.instance = created
                created.start(PluginContextImpl(plugin, this))
                created
            }
            plugin.instance = instance
            loaded[manifest.id] = plugin
            failures.remove(manifest.id)
            log("plugin ${manifest.id} ${manifest.version} started with ${plugin.contributions.size} extension(s)")
        } catch (error: Throwable) {
            if (error is VirtualMachineError && error !is OutOfMemoryError && error !is StackOverflowError) throw error
            val cause = (error as? java.lang.reflect.InvocationTargetException)?.targetException ?: error
            failures[manifest.id] = archive.sha256 to "Could not start: ${cause.javaClass.simpleName}: ${cause.message}".take(500)
            log("plugin ${manifest.id} ${manifest.version} failed to start: ${cause.message}")
            release(plugin)
        }
    }

    private fun unload(plugin: LoadedPlugin) {
        val id = plugin.archive.manifest.id
        plugin.closing = true
        loaded.remove(id)
        plugin.scope.cancel()
        val deadline = System.nanoTime() + options.drainTimeout.inWholeNanoseconds
        while (plugin.leases.get() > 0 && System.nanoTime() < deadline) Thread.sleep(5)
        if (plugin.leases.get() > 0) log("plugin $id still had ${plugin.leases.get()} call(s) running when it was unloaded")
        try {
            withContextLoader(plugin.loader) { plugin.instance?.stop() }
        } catch (error: Throwable) {
            log("plugin $id failed while stopping: ${error.message}")
        }
        release(plugin)
        log("plugin $id ${plugin.archive.manifest.version} unloaded")
    }

    private fun release(plugin: LoadedPlugin) {
        plugin.closing = true
        for (action in plugin.stops.reversed()) {
            try {
                withContextLoader(plugin.loader) { action() }
            } catch (error: Throwable) {
                log("plugin ${plugin.archive.manifest.id} stop action failed: ${error.message}")
            }
        }
        plugin.stops.clear()
        plugin.contributions.clear()
        plugin.instance = null
        plugin.scope.cancel()
        plugin.loader.close()
        plugin.copy.deleteIfExists()
        retired += Retired(plugin.archive.manifest.id, plugin.archive.manifest.version, WeakReference(plugin.loader), Instant.now())
    }

    private fun notifyListeners() {
        for (listener in listeners) {
            try {
                listener()
            } catch (error: Exception) {
                log("plugin change listener failed: ${error.message}")
            }
        }
    }

    private inline fun <T> withContextLoader(loader: ClassLoader, block: () -> T): T {
        val thread = Thread.currentThread()
        val previous = thread.contextClassLoader
        thread.contextClassLoader = loader
        try {
            return block()
        } finally {
            thread.contextClassLoader = previous
        }
    }

    companion object {
        /** A JAR must be unchanged this long before it is read, so a copy in progress is not. */
        val SETTLE: Duration = 750.milliseconds
    }
}

/** One contribution of one running plugin. */
class Extension<T : Any> internal constructor(
    val pluginId: String,
    val pluginName: String,
    private val value: T,
    private val owner: LoadedPlugin,
) {
    /**
     * Calls into the plugin. The plugin cannot be unloaded while [block] runs; if it is already
     * stopping, this throws [PluginUnavailable] and the caller treats the plugin as gone.
     */
    suspend fun <R> use(block: suspend (T) -> R): R {
        if (!owner.tryAcquire()) throw PluginUnavailable(pluginId)
        try {
            return withContext(ContextClassLoader(owner.loader)) { block(value) }
        } finally {
            owner.release()
        }
    }
}

class PluginUnavailable(id: String) : RuntimeException("The plugin '$id' is not running.")

internal class LoadedPlugin(
    val archive: PluginArchive,
    val loader: IsolatingClassLoader,
    val copy: Path,
    val granted: Set<String>,
    val scope: CoroutineScope,
) {
    @Volatile var instance: WordPerchPlugin? = null
    @Volatile var closing = false
    val leases = AtomicInteger()
    val contributions = CopyOnWriteArrayList<Pair<ExtensionPoint<*>, Any>>()
    val stops = CopyOnWriteArrayList<() -> Unit>()

    fun tryAcquire(): Boolean {
        leases.incrementAndGet()
        if (closing) {
            leases.decrementAndGet()
            return false
        }
        return true
    }

    fun release() {
        leases.decrementAndGet()
    }
}

/** Sets the thread's context class loader while a coroutine runs plugin code. */
internal class ContextClassLoader(private val loader: ClassLoader) : ThreadContextElement<ClassLoader?> {
    companion object Key : CoroutineContext.Key<ContextClassLoader>

    override val key: CoroutineContext.Key<*> get() = Key

    override fun updateThreadContext(context: CoroutineContext): ClassLoader? {
        val thread = Thread.currentThread()
        val previous = thread.contextClassLoader
        thread.contextClassLoader = loader
        return previous
    }

    override fun restoreThreadContext(context: CoroutineContext, oldState: ClassLoader?) {
        Thread.currentThread().contextClassLoader = oldState
    }
}

@Serializable
enum class PluginStatus { ACTIVE, AWAITING_APPROVAL, NEEDS_SETTINGS, DISABLED, FAILED, INVALID }

@Serializable
data class SettingInfo(val spec: SettingSpec, val isSet: Boolean, val value: String? = null)

@Serializable
data class PluginInfo(
    val id: String,
    val name: String,
    val version: String,
    val description: String,
    val author: String,
    val status: PluginStatus,
    val problem: String? = null,
    val file: String,
    val sha256: String? = null,
    val permissions: List<String> = emptyList(),
    val granted: List<String> = emptyList(),
    val settings: List<SettingInfo> = emptyList(),
)
