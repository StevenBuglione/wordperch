package wordperch.ui.screens.ai

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import wordperch.client.AiConversations
import wordperch.study.AiContext
import wordperch.study.AiMessage
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.study.AiThread
import wordperch.study.AiThreadChange

/**
 * The reader's conversations kept on their server (#212): the chat's [AiChats] on the thread routes. Answers and thread
 * changes arrive on the task stream the conversations follow, so a thread's messages grow as the server saves them.
 */
class ServerAiChats(private val conversations: AiConversations, private val scope: CoroutineScope) : AiChats {
    override val threads: StateFlow<List<AiThread>> = conversations.threads
    override val models: StateFlow<AiModels> = conversations.models
    private val turns = mutableMapOf<String, MutableStateFlow<List<AiMessage>>>()

    /** Reads the thread list and the model sheet; a failure leaves them empty until the next start. */
    fun load() {
        scope.launch { runCatching { conversations.refresh() } }
        scope.launch { runCatching { conversations.refreshModels() } }
    }

    /** A thread's turns, read once and then kept current from the stream. */
    override fun messages(thread: String): StateFlow<List<AiMessage>> = turns.getOrPut(thread) {
        MutableStateFlow<List<AiMessage>>(emptyList()).also { box ->
            scope.launch { conversations.page(thread).collect { page -> if (page != null) box.value = page.messages } }
            scope.launch { runCatching { conversations.open(thread) } }
        }
    }

    override suspend fun create(mode: String, book: String?, bookTitle: String?, choice: AiModelChoice?): AiThread =
        conversations.create(mode, book, choice = choice ?: models.value.defaults[mode]).also { messages(it.id) }

    override suspend fun send(thread: String, text: String, context: List<AiContext>, choice: AiModelChoice?): AiMessage {
        messages(thread)
        return conversations.send(thread, text, context, choice).message
    }

    override suspend fun choose(thread: String, choice: AiModelChoice) {
        conversations.choose(thread, choice)
    }

    override suspend fun favor(favorites: List<AiModelChoice>) = conversations.favor(favorites)

    override suspend fun rename(thread: String, title: String) {
        title.trim().takeIf(String::isNotEmpty)?.let { conversations.change(thread, AiThreadChange(title = it)) }
    }

    override suspend fun pin(thread: String, pinned: Boolean) {
        conversations.change(thread, AiThreadChange(pinned = pinned))
    }

    override suspend fun delete(thread: String) {
        conversations.delete(thread)
        turns.remove(thread)
    }

    /** Stops following the stream's thread and message events. */
    fun stop() = conversations.stop()
}
