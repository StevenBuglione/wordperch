package wordperch.ui.screens.ai

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import wordperch.study.AiContext
import wordperch.study.AiMessage
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.study.AiPart
import wordperch.study.AiRole
import wordperch.study.AiThread
import wordperch.client.picked
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.ai_new_chat

/**
 * The reader's conversations (#211): every AI feature is a thread on this one store, the way ChatGPT and Claude keep
 * chats. The server's thread routes provide it once they exist (#212); [MemoryAiChats] keeps threads in memory until
 * then, and in the Playground and tests.
 */
interface AiChats {
    /** Newest first, pinned on top. */
    val threads: StateFlow<List<AiThread>>

    /** A thread's turns, oldest first. */
    fun messages(thread: String): StateFlow<List<AiMessage>>

    /** The accounts and models the composer's chip offers, and the reader's default per mode. */
    val models: StateFlow<AiModels>

    suspend fun create(mode: String, book: String?, bookTitle: String?, choice: AiModelChoice? = null): AiThread

    /** Sends the reader's turn. The answer arrives as the thread's next message, written by the returned task. */
    suspend fun send(thread: String, text: String, context: List<AiContext> = emptyList(), choice: AiModelChoice? = null): AiMessage

    /** The model for this thread from now on; it also becomes the default for new threads in its mode. */
    suspend fun choose(thread: String, choice: AiModelChoice)

    /** The models the reader starred in the model menu (#241), listed first on every device. */
    suspend fun favor(favorites: List<AiModelChoice>)

    suspend fun rename(thread: String, title: String)
    suspend fun pin(thread: String, pinned: Boolean)
    suspend fun delete(thread: String)
}

/** What [MemoryAiChats] asks to answer a turn: the thread, its turns so far, and the task id to run it under. */
fun interface AiResponder {
    suspend fun answer(thread: AiThread, history: List<AiMessage>, question: AiMessage, task: String): List<AiPart>
}

/**
 * Threads kept in memory, answered by [responder]. Nothing is saved: a restart starts with no chats. The app uses it
 * until the server keeps threads; the Playground and tests seed it with [seed].
 */
class MemoryAiChats(
    models: AiModels,
    private val responder: AiResponder,
    seed: Map<AiThread, List<AiMessage>> = emptyMap(),
    private val now: () -> Long = ::epochMillis,
    private val newId: () -> String = { "local-" + kotlin.random.Random.nextLong().toULong().toString(36) },
) : AiChats {
    private val list = MutableStateFlow(seed.keys.toList())
    private val turns = seed.entries.associate { it.key.id to MutableStateFlow(it.value) }.toMutableMap()
    private val catalog = MutableStateFlow(models)
    override val threads: StateFlow<List<AiThread>> = list.asStateFlow()
    override val models: StateFlow<AiModels> = catalog.asStateFlow()

    override fun messages(thread: String): StateFlow<List<AiMessage>> = turns.getOrPut(thread) { MutableStateFlow(emptyList()) }

    override suspend fun create(mode: String, book: String?, bookTitle: String?, choice: AiModelChoice?): AiThread {
        val at = now()
        val t = AiThread(newId(), tr(Res.string.ai_new_chat), mode, book, bookTitle, choice = choice ?: catalog.value.defaults[mode],
            createdAt = at, updatedAt = at)
        list.update { listOf(t) + it }
        return t
    }

    override suspend fun send(thread: String, text: String, context: List<AiContext>, choice: AiModelChoice?): AiMessage {
        val t = list.value.first { it.id == thread }
        choice?.let { choose(thread, it) }
        val task = newId()
        val question = AiMessage(newId(), thread, AiRole.READER, listOf(AiPart.Text(text)), context, createdAt = now())
        val history = messages(thread).value
        val box = turns.getValue(thread)
        box.update { it + question }
        edit(thread) { it.copy(title = if (history.isEmpty()) titleFrom(text) else it.title, updatedAt = now(), liveTask = task) }
        // A stopped or failed run still leaves its turn, so the chat can say how it ended from the task.
        val parts = try { responder.answer(list.value.first { it.id == thread }, history, question, task) }
        catch (e: kotlinx.coroutines.CancellationException) { throw e }
        catch (_: Exception) { emptyList() }
        finally { edit(thread) { it.copy(liveTask = null, updatedAt = now()) } }
        val answer = AiMessage(newId(), thread, AiRole.ASSISTANT, parts, task = task, createdAt = now())
        box.update { it + answer }
        // As the server words it: the feature, then the answer's first line.
        edit(thread) { t -> t.copy(messages = t.messages + 2,
            preview = parts.filterIsInstance<AiPart.Text>().firstOrNull()?.text?.let { "${modeLabel(t.mode)} · ${firstSentence(it)}" }) }
        return answer
    }

    override suspend fun choose(thread: String, choice: AiModelChoice) {
        val mode = list.value.firstOrNull { it.id == thread }?.mode ?: return
        edit(thread) { it.copy(choice = choice) }
        catalog.update { it.picked(mode, choice) }
    }

    override suspend fun favor(favorites: List<AiModelChoice>) = catalog.update { it.copy(favorites = favorites) }

    override suspend fun rename(thread: String, title: String) = edit(thread) { it.copy(title = title.trim().ifBlank { it.title }) }
    override suspend fun pin(thread: String, pinned: Boolean) = edit(thread) { it.copy(pinned = pinned) }
    override suspend fun delete(thread: String) {
        list.update { all -> all.filterNot { it.id == thread } }
        turns.remove(thread)
    }

    private fun edit(thread: String, change: (AiThread) -> AiThread) =
        list.update { all -> all.map { if (it.id == thread) change(it) else it } }
}

/** Newest first, pinned threads on top, as the Chats list shows them. */
internal fun List<AiThread>.ordered(): List<AiThread> =
    filterNot { it.archived }.sortedWith(compareByDescending<AiThread> { it.pinned }.thenByDescending { it.updatedAt })

/** A thread's first title, from its first question: short enough for one line of the list. */
internal fun titleFrom(question: String): String {
    val words = question.trim().trimEnd('?', '.', '!').split(Regex("\\s+"))
    val title = words.take(6).joinToString(" ")
    return (if (words.size > 6) "$title…" else title).replaceFirstChar { it.uppercase() }.ifBlank { tr(Res.string.ai_new_chat) }
}

internal fun firstSentence(text: String): String {
    val end = Regex("[.!?](\\s|$)").find(text)?.range?.first
    return (if (end != null) text.substring(0, end + 1) else text).take(140)
}
