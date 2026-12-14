package wordperch.ui.screens.settings

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.client.KeyValueStore

/** Device preferences only. Never put account data, note ids or reading history here. */
@Serializable
internal data class Appearance(
    val labels: Boolean = true,
    val order: List<String> = emptyList(),
    val resume: Boolean = true,
    val ask: Boolean = true,
    val libraryTabs: Boolean = true,
    val compactPlayer: Boolean = false,
    /** The chapter's share and time left as a short label on the player bar. Off: the bar is the line alone (#73). */
    val playerProgress: Boolean = false,
    val playerArt: Boolean = false,
    val sentence: Boolean = false,
    val ambient: Boolean = true,
    val compactNotes: Boolean = false,
    val connections: Boolean = true,
    val noteOrder: NoteOrder = NoteOrder.RECENT,
    val start: String = "home",
)

internal enum class NoteOrder(val label: String) { RECENT("Recent"), BOOK("Book"), CHAPTER("Chapter") }

internal class Personalization(private val store: KeyValueStore) {
    private val json = Json { ignoreUnknownKeys = true }
    private val key = "appearance.v1"
    var value by mutableStateOf(
        store.get(key)?.let { runCatching { json.decodeFromString(Appearance.serializer(), it) }.getOrNull() } ?: Appearance()
    )
        private set
    fun apply(next: Appearance) {
        store.put(key, json.encodeToString(Appearance.serializer(), next))
        value = next
    }
}
