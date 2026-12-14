package wordperch.ui.screens.settings

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.client.KeyValueStore
import org.jetbrains.compose.resources.StringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.options_note_order_book
import wordperch.ui.screens.resources.options_note_order_chapter
import wordperch.ui.screens.resources.options_note_order_recent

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

internal enum class NoteOrder(private val text: StringResource) {
    RECENT(Res.string.options_note_order_recent), BOOK(Res.string.options_note_order_book), CHAPTER(Res.string.options_note_order_chapter);

    /** The order's name in the interface's language. */
    val label: String get() = tr(text)
}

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
