package wordperch.client

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import wordperch.study.AiMessage
import wordperch.study.AiTaskEvent
import wordperch.study.AiThread
import wordperch.study.AiThreadChange
import wordperch.study.AiThreadPage
import wordperch.study.AiContext
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.study.AiSend
import wordperch.study.AiSendResult
import wordperch.study.NewAiThread

/**
 * The reader's saved AI conversations (#211), as the chat reads them: the thread list, each open thread's messages, and
 * sending, stopping and tidying. Answers arrive on [activity]'s stream, so a message sent here shows its answer when
 * the server saves it, and the answer's live steps and text are [activity]'s task for [AiThread.liveTask].
 */
class AiConversations(
    private val client: WordPerchClient,
    private val activity: AiActivity,
    scope: CoroutineScope,
    private val display: Boolean = false,
    /** Makes an operation id (a UUID) for each send, so a retried send is the same message. */
    private val operation: () -> String = ::randomUuid,
) {
    private val _threads = MutableStateFlow<List<AiThread>>(emptyList())
    private val pages = MutableStateFlow<Map<String, AiThreadPage>>(emptyMap())
    private val order = compareByDescending<AiThread> { it.pinned }.thenByDescending { it.updatedAt }
    private val following: Job = scope.launch { activity.conversation.collect(::apply) }

    /** The reader's threads that aren't archived, pinned first, then the most recently used. */
    val threads: StateFlow<List<AiThread>> = _threads.asStateFlow()

    private val _models = MutableStateFlow(AiModels())

    /** The composer's model sheet, once [refreshModels] has read it. */
    val models: StateFlow<AiModels> = _models.asStateFlow()

    suspend fun refreshModels(): AiModels = client.aiModels(display).also { _models.value = it }

    /** The model for thread [id] from now on; it becomes the default for new threads of its mode too. */
    suspend fun choose(id: String, choice: AiModelChoice): AiThread {
        val thread = change(id, AiThreadChange(choice = choice))
        _models.update { it.picked(thread.mode, choice) }
        return thread
    }

    /** Stars [favorites] in the model menu (#241), at once here and then on the server; a refusal puts them back. */
    suspend fun favor(favorites: List<AiModelChoice>) {
        val before = _models.value.favorites
        _models.update { it.copy(favorites = favorites) }
        try { client.favorAiModels(favorites, display) } catch (failure: Throwable) {
            _models.update { it.copy(favorites = before) }
            throw failure
        }
    }

    /** An open thread and its messages as they arrive; null until [open] has read it. */
    fun page(id: String): Flow<AiThreadPage?> = pages.map { it[id] }.distinctUntilChanged()

    /** Reads the thread list again. */
    suspend fun refresh(book: String? = null, mode: String? = null) {
        _threads.value = client.aiThreads(book, mode, display = display).threads.sortedWith(order)
    }

    /** Threads whose title or messages mention [q]. Not kept: the list stays as it is. */
    suspend fun search(q: String, book: String? = null, archived: Boolean = false): List<AiThread> =
        client.aiThreads(book, q = q, archived = archived, display = display).threads

    /**
     * Reads a thread and its messages, and keeps them current while the stream runs. Messages that arrived while it was
     * read are kept, so a send or an answer that crosses the read isn't lost.
     */
    suspend fun open(id: String): AiThreadPage {
        val read = client.aiThread(id, display)
        pages.update { open ->
            val known = open[id]?.messages.orEmpty().filter { k -> read.messages.none { it.id == k.id } }
            open + (id to read.copy(messages = (read.messages + known).sortedBy { it.createdAt }))
        }
        remember(read.thread)
        return pages.value.getValue(id)
    }

    /** Forgets an open thread's messages here; the server keeps them. */
    fun close(id: String) = pages.update { it - id }

    suspend fun create(mode: String, book: String? = null, title: String? = null, choice: AiModelChoice? = null): AiThread =
        client.createAiThread(NewAiThread(mode, book, title, choice), display).also { thread ->
            // A new thread has no messages yet: it is open at once, so its first send shows without a read.
            pages.update { it + (thread.id to AiThreadPage(thread, emptyList())) }
            remember(thread)
        }

    /** Sends [text] in thread [id] with what the reader attached, and [choice] as its model from now on if given. */
    suspend fun send(id: String, text: String, context: List<AiContext> = emptyList(), choice: AiModelChoice? = null): AiSendResult {
        val sent = client.sendAiMessage(id, AiSend(text, operation(), context, choice), display)
        remember(sent.thread)
        add(sent.message)
        return sent
    }

    suspend fun stop(id: String): AiThread = client.stopAiThread(id, display).also(::remember)

    suspend fun change(id: String, change: AiThreadChange): AiThread = client.changeAiThread(id, change, display).also(::remember)

    suspend fun delete(id: String) {
        client.deleteAiThread(id, display)
        _threads.update { list -> list.filterNot { it.id == id } }
        close(id)
    }

    /** Stops following the stream. */
    fun stop() = following.cancel()

    /** Folds a thread or message event from the stream. */
    fun apply(event: AiTaskEvent) {
        when (event) {
            is AiTaskEvent.Thread -> remember(event.thread)
            is AiTaskEvent.Message -> add(event.message)
            else -> Unit
        }
    }

    private fun remember(thread: AiThread) {
        _threads.update { list ->
            val others = list.filterNot { it.id == thread.id }
            (if (thread.archived) others else others + thread).sortedWith(order)
        }
        pages.update { open -> open[thread.id]?.let { open + (thread.id to it.copy(thread = thread)) } ?: open }
    }

    private fun add(message: AiMessage) = pages.update { open ->
        // A known thread that is still being read starts its page here; the read adds what came before.
        val page = open[message.thread] ?: _threads.value.firstOrNull { it.id == message.thread }?.let { AiThreadPage(it, emptyList()) }
            ?: return@update open
        if (page.messages.any { it.id == message.id }) open
        else open + (message.thread to page.copy(messages = page.messages + message))
    }
}

/** A random version 4 UUID, as the server expects for an operation id. */
internal fun randomUuid(): String {
    val hex = "0123456789abcdef"
    val r = kotlin.random.Random
    fun part(n: Int) = buildString { repeat(n) { append(hex[r.nextInt(16)]) } }
    return "${part(8)}-${part(4)}-4${part(3)}-${hex[8 + r.nextInt(4)]}${part(3)}-${part(12)}"
}

/** The menu after [choice] was picked in a thread of [mode] (#241): that mode's default, and the newest of its recent models. */
fun AiModels.picked(mode: String, choice: AiModelChoice): AiModels = copy(defaults = defaults + (mode to choice),
    recent = if (choice.model == null) recent else (listOf(choice) + recent.filterNot { it == choice }).take(5))
