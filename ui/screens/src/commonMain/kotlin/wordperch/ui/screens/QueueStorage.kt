package wordperch.ui.screens

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import wordperch.client.KeyValueStore

/** A browser shares storage with other tabs. The section under the lock is synchronous
 * and limited to re-reading and writing the queue. Never wait for the network in it. */
internal interface SharedQueueStore : KeyValueStore {
    suspend fun <T> withQueueLock(action: () -> T): T
    suspend fun <T> sendInTurn(kind: String, send: suspend () -> T): T
    fun readQueue(key: String): String?
    fun watchQueues(changed: (String) -> Unit): () -> Unit
}

internal class QueueUnavailable : Exception()
private val processLock = Mutex()
private val codec = Json { ignoreUnknownKeys = true }

internal class QueueStorage<T>(
    private val store: KeyValueStore,
    val key: String,
    serializer: KSerializer<T>,
    private val removed: (T) -> Unit = {},
) {
    private val entries = ListSerializer(serializer)
    private val sendLock = Mutex()
    private fun read() = if (store is SharedQueueStore) store.readQueue(key) else store.get(key)

    // Order submissions across tabs separately so slow replies never block editing.
    suspend fun <R> drain(block: suspend () -> R): R = sendLock.withLock {
        if (store is SharedQueueStore) store.sendInTurn(key.substringBefore('.'), block) else block()
    }
    var items by mutableStateOf<List<T>>(emptyList())
        private set
    init { runCatching { refresh() } }

    // A damaged queue or an unavailable store must not turn into an empty, writable list.
    fun refresh() {
        val latest = try {
            read()?.let { codec.decodeFromString(entries, it) }.orEmpty()
        } catch (_: Throwable) { throw QueueUnavailable() }
        if (latest != items) {
            val kept = latest.toSet()
            items.filterNot { it in kept }.forEach(removed)
            items = latest
        }
    }

    /** Call only inside access, after reloading. Verify silently refused writes (e.g. browser quota). */
    fun save(next: List<T>) {
        if (items == next) return
        val data = if (next.isEmpty()) null else codec.encodeToString(entries, next)
        try {
            if (data == null) store.remove(key) else store.put(key, data)
            if (read() != data) throw QueueUnavailable()
        } catch (_: Throwable) { throw QueueUnavailable() }
        items = next
    }

    suspend fun <R> access(action: () -> R): R? = try {
        val transaction = { refresh(); action() }
        if (store is SharedQueueStore) store.withQueueLock(transaction)
        else processLock.withLock { transaction() }
    } catch (_: QueueUnavailable) { null }
}
