package wordperch.ui.screens.tv

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import wordperch.client.DisplayNowInput
import wordperch.client.WordPerchClient
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.TimeSource

/**
 * The TV's side of the phone remote. The reader sets [showing] as it moves; [link] tells the server
 * at once when it changes and every couple of seconds while a book is open, and passes on what the
 * reader's phone asked: "pause", "play", "next" or "previous".
 */
internal class TvNow {
    var showing by mutableStateOf(DisplayNowInput("home"))
    private val asked = MutableSharedFlow<String>(extraBufferCapacity = 16)
    val commands: SharedFlow<String> get() = asked

    suspend fun link(client: WordPerchClient) {
        var sent: DisplayNowInput? = null
        var at = TimeSource.Monotonic.markNow()
        while (true) {
            val now = showing
            val every = if (now.mode == "home") 10_000 else 2_000
            if (now != sent || at.elapsedNow() >= every.milliseconds) {
                runCatching { client.displayNow(now) }.onSuccess { reply -> reply.commands.forEach { asked.tryEmit(it.action) } }
                // Counted as sent either way: an unreachable server is asked again at the usual pace, not in a tight loop.
                sent = now
                at = TimeSource.Monotonic.markNow()
            }
            delay(250)
        }
    }
}
