package wordperch.plugins.helloprovider

import kotlinx.coroutines.awaitCancellation
import java.io.IOException
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger

/**
 * A stand-in for the model: [HelloProviderModel.FirstSentence], which can also go offline, stall, drop a reply or answer
 * with a quote that isn't in the passage. It counts what reached it, so the contract can show a refusal sent nothing.
 * Synthetic text only.
 */
class StandInModel : HelloProviderModel {
    private val inner = HelloProviderModel.FirstSentence()
    private val stall = AtomicBoolean()
    private val unground = AtomicBoolean()
    private val drop = AtomicBoolean()
    @Volatile var offline = false
    /** Requests that reached the model. */
    val calls = AtomicInteger()

    fun stallNext() = stall.set(true)
    fun ungroundNext() = unground.set(true)
    fun dropNext() = drop.set(true)

    override val name = inner.name
    override suspend fun ready() = !offline

    override suspend fun complete(instructions: String, passage: String): String {
        if (offline) throw IOException("stand-in offline")
        calls.incrementAndGet()
        if (stall.compareAndSet(true, false)) awaitCancellation()
        if (drop.compareAndSet(true, false)) throw IOException("stand-in dropped the reply")
        if (unground.compareAndSet(true, false)) return """{"meaning":"In plain words.","evidence":"words that are not there"}"""
        return inner.complete(instructions, passage)
    }
}
