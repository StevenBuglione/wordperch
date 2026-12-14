package wordperch.plugins.helloassistant

import kotlinx.coroutines.awaitCancellation
import java.io.IOException
import java.util.concurrent.atomic.AtomicBoolean

/** A stand-in for the model: [HelloAssistantModel.FirstSentence], which can also go offline or stall. Synthetic text only. */
class StandInModel : HelloAssistantModel {
    private val inner = HelloAssistantModel.FirstSentence()
    private val stall = AtomicBoolean()
    @Volatile var offline = false

    fun stallNext() = stall.set(true)

    override val name = inner.name
    override suspend fun ready() = !offline

    override suspend fun complete(instructions: String, passage: String): String {
        if (offline) throw IOException("stand-in offline")
        if (stall.compareAndSet(true, false)) awaitCancellation()
        return inner.complete(instructions, passage)
    }
}
