package wordperch.server.intelligence

import java.sql.Connection
import java.sql.ResultSet
import java.time.Clock
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import wordperch.server.install.Store
import wordperch.server.library.ReaderFailure
import wordperch.study.AiMessage
import wordperch.study.AiPart
import wordperch.study.AiRole
import wordperch.study.AiScope
import wordperch.study.AiSent
import wordperch.study.AiTaskEvent
import wordperch.study.AiTaskProvider
import wordperch.study.AiThread
import wordperch.study.AiThreadChange
import wordperch.study.AiThreads
import wordperch.study.AiContext
import wordperch.study.AiModelChoice
import wordperch.study.AiThreadPage
import wordperch.study.AiSend
import wordperch.study.AiSendResult
import wordperch.study.NewAiThread

/** What a mode's feature answered: the message's parts, how far the reader had read, and one line for the thread list. */
internal class AiAnswer(val parts: List<AiPart>, val scope: AiScope? = null, val line: String? = null)

/**
 * Writes the answer to [question], the reader's message with what they attached, in [thread]; [earlier] is the thread's
 * messages before it, oldest first.
 */
internal typealias AiAnswerer = suspend (thread: AiThread, question: AiMessage, earlier: List<AiMessage>, choice: AiModelChoice?, operation: String) -> AiAnswer

/**
 * Saved AI conversations (#211): each reader's titled threads, one mode each, and their messages in order.
 *
 * A reader's message is saved at once and answered in the background, so leaving the screen doesn't stop it. Its answer
 * runs as the AI task named by the message's operation id: Activity shows it, Stop reaches it, and the answer is saved
 * as the next message when it ends, written or not. Both arrive on the reader's task stream as `message` and `thread`
 * events. One answer is written at a time in each thread.
 */
internal class AiThreadStore(
    private val store: Store,
    private val tasks: AiTaskStore,
    private val clock: Clock = Clock.systemUTC(),
    private val scope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.IO),
) {
    private val json = Json { encodeDefaults = false; ignoreUnknownKeys = true; classDiscriminator = "type" }
    private val partsSerializer = ListSerializer(AiPart.serializer())
    private val contexts = ListSerializer(AiContext.serializer())
    private fun encode(choice: AiModelChoice) = json.encodeToString(AiModelChoice.serializer(), choice)

    /** A reader's own AI accounts by choice id, and their default model in Settings. */
    class ReaderAccounts(val ids: List<String>, val settingsDefault: String? = null)

    /** Where a reader's accounts come from: the library, once the routes are up. None until then. */
    @Volatile var accounts: (reader: String) -> ReaderAccounts = { ReaderAccounts(emptyList()) }

    /**
     * Threads as the reader sees them: one whose saved model is not one of their accounts now, such as a model this
     * server runs or an account they removed, shows and answers with their default account for its mode instead.
     */
    private fun resolved(reader: String, threads: List<AiThread>): List<AiThread> {
        if (threads.isEmpty()) return threads
        val mine = accounts(reader)
        val known = mine.ids.toSet()
        if (threads.all { it.choice?.account in known }) return threads
        val picked = chosen(reader)
        fun default(mode: String) = picked[mode]?.takeIf { it.account in known }
            ?: (mine.settingsDefault?.takeIf { it in known } ?: mine.ids.firstOrNull())?.let { AiModelChoice(it) }
        return threads.map { t -> if (t.choice?.account in known) t else t.copy(choice = default(t.mode)) }
    }

    /** A thread's model: null for the reader's default, or one of their own accounts. A model this server runs is refused. */
    private fun usable(choice: AiModelChoice?): AiModelChoice? {
        if (choice == null || choice.account.isBlank()) return null
        if (!AiModelCatalog.offered(choice.account) || choice.account.length > 200 || (choice.model?.length ?: 0) > 200)
            throw ReaderFailure("invalid_ai_thread")
        return choice
    }

    /** The answer being written in each thread: its task id and the work, which Stop cancels. */
    private class Writing(val task: String, val job: Job)
    private val writing = ConcurrentHashMap<String, Writing>()

    companion object {
        /** The modes a thread can answer in now. The others are kept as threads and answered in their own screens. */
        val ANSWERED = setOf("ask", "explain", "words")
        val MODES = setOf("ask", "explain", "words", "xray", "recap", "study", "notes", "talk")
        private val uuid = Regex("^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$")

        fun modeLabel(mode: String) = when (mode) {
            "xray" -> "X-Ray"
            else -> mode.replaceFirstChar { it.uppercase() }
        }

        /** Plain words for a reason code, for the message that says why no answer came. */
        fun problem(code: String): String = AiProblems.words(code)

        private val RETRYABLE = setOf("local_provider_busy", "local_provider_unavailable", "provider_unavailable",
            "upstream_unavailable", "openrouter_free_busy", "server_restarted", "server_error", "provider_outcome_unknown", "ai_answer_empty")
    }

    private fun now() = clock.millis()

    fun create(reader: String, input: NewAiThread, bookTitle: String?): AiThread {
        if (input.mode !in MODES) throw ReaderFailure("invalid_ai_thread")
        if (input.book?.length?.let { it !in 1..128 } == true) throw ReaderFailure("invalid_ai_thread")
        val title = input.title?.let(::cleanTitle) ?: "New conversation"
        val at = now()
        val id = UUID.randomUUID().toString()
        store.transaction { db ->
            db.prepareStatement("""INSERT INTO ai_thread(id,principal_id,title,mode,book_id,book_title,choice,created_at,updated_at)
                VALUES(?,?,?,?,?,?,?,?,?)""").use {
                it.setString(1, id); it.setString(2, reader); it.setString(3, title); it.setString(4, input.mode)
                it.setString(5, input.book); it.setString(6, bookTitle?.take(200)); it.setString(7, usable(input.choice)?.let(::encode))
                it.setLong(8, at); it.setLong(9, at)
                it.executeUpdate()
            }
        }
        return thread(reader, id).also { tasks.announce(reader, AiTaskEvent.Thread(it)) }
    }

    /** The reader's threads, pinned first, then the most recently used. [q] matches titles and message text. */
    /** The model the reader last picked in a thread of each mode: the composer's default for a new one. */
    /** The models the reader's latest chats answered with, newest first (#241). */
    fun recent(reader: String): List<AiModelChoice> = store.transaction { db ->
        db.prepareStatement("SELECT choice FROM ai_thread WHERE principal_id=? AND choice IS NOT NULL ORDER BY updated_at DESC LIMIT 40").use {
            it.setString(1, reader)
            it.executeQuery().use { r ->
                buildList { while (r.next()) runCatching { json.decodeFromString(AiModelChoice.serializer(), r.getString(1)) }.getOrNull()?.let(::add) }
            }
        }
    }.distinct()

    /**
     * Stars [favorites] in the chat's model menu (#241): at most 24 of the reader's own accounts' models, each once.
     */
    fun favor(reader: String, favorites: List<AiModelChoice>) {
        if (favorites.size > 24 || favorites.distinct() != favorites || favorites.any { usable(it) != it })
            throw ReaderFailure("invalid_preferences")
        store.transaction { db -> wordperch.server.providers.Intelligence.favorChatModels(db, reader, favorites) }
    }

    fun chosen(reader: String): Map<String, AiModelChoice> = store.transaction { db ->
        db.prepareStatement("SELECT mode, choice FROM ai_thread WHERE principal_id=? AND choice IS NOT NULL ORDER BY updated_at DESC").use {
            it.setString(1, reader)
            it.executeQuery().use { r ->
                buildMap {
                    while (r.next()) {
                        val mode = r.getString(1)
                        if (mode !in this) runCatching { json.decodeFromString(AiModelChoice.serializer(), r.getString(2)) }
                            .getOrNull()?.let { put(mode, it) }
                    }
                }
            }
        }
    }

    fun list(reader: String, book: String? = null, mode: String? = null, q: String? = null, archived: Boolean = false): AiThreads {
        val where = StringBuilder("t.principal_id=? AND t.archived=?")
        val args = mutableListOf<Any>(reader, if (archived) 1 else 0)
        if (book != null) { where.append(" AND t.book_id=?"); args += book }
        if (mode != null) { where.append(" AND t.mode=?"); args += mode }
        val search = q?.trim()?.takeIf { it.isNotEmpty() }?.take(100)
        if (search != null) {
            val like = "%" + search.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_") + "%"
            where.append(""" AND (t.title LIKE ? ESCAPE '\' OR EXISTS (SELECT 1 FROM ai_message m WHERE m.thread_id=t.id
                AND m.text LIKE ? ESCAPE '\'))""")
            args += like; args += like
        }
        return AiThreads(resolved(reader, read("$where ORDER BY t.pinned DESC, t.updated_at DESC LIMIT 200", args)))
    }

    fun page(reader: String, id: String): AiThreadPage = AiThreadPage(thread(reader, id), messages(id))

    fun change(reader: String, id: String, change: AiThreadChange): AiThread {
        thread(reader, id)
        store.transaction { db ->
            fun set(column: String, value: Any?) = db.prepareStatement("UPDATE ai_thread SET $column=? WHERE id=?").use {
                it.setObject(1, value); it.setString(2, id); it.executeUpdate()
            }
            change.title?.let { set("title", cleanTitle(it)) }
            change.pinned?.let { set("pinned", if (it) 1 else 0) }
            change.archived?.let { set("archived", if (it) 1 else 0) }
            change.choice?.let { set("choice", usable(it)?.let(::encode)) }
        }
        return thread(reader, id).also { tasks.announce(reader, AiTaskEvent.Thread(it)) }
    }

    /** Deletes a thread and its messages; an answer being written is stopped first. */
    fun delete(reader: String, id: String) {
        thread(reader, id)
        writing.remove(id)?.job?.cancel(CancellationException(AiTaskStore.STOPPED))
        store.transaction { db ->
            db.prepareStatement("DELETE FROM ai_thread WHERE id=? AND principal_id=?").use {
                it.setString(1, id); it.setString(2, reader); it.executeUpdate()
            }
        }
    }

    /**
     * Saves the reader's message and starts its answer. A retry with the same operation id returns the first send
     * rather than asking twice.
     */
    fun send(reader: String, id: String, input: AiSend, answer: AiAnswerer): AiSendResult {
        val text = input.text.trim()
        if (text.isEmpty() || text.length > 2000 || text.any { it.isISOControl() && it != '\n' }) throw ReaderFailure("invalid_question")
        if (!uuid.matches(input.operationId)) throw ReaderFailure("invalid_question")
        val before = thread(reader, id)
        val earlier = messages(id)
        earlier.firstOrNull { it.id == input.operationId }?.let { return AiSendResult(it, before, input.operationId) }
        if (before.mode !in ANSWERED) throw ReaderFailure("ai_thread_mode_unsupported")
        if (input.context.size > 8) throw ReaderFailure("invalid_question")
        val message = AiMessage(input.operationId, id, AiRole.READER, listOf(AiPart.Text(text)), context = input.context, createdAt = now())
        // A conversation is answered by the reader's own account, never a model this server runs (#211): the pick, else
        // the thread's, which falls back to their default account; with no account at all nothing is sent.
        val choice = usable(input.choice) ?: before.choice ?: throw ReaderFailure("ai_model_required")
        val started = System.nanoTime()
        val job = scope.launch(AiTaskStore.Link(id, message.id), start = kotlinx.coroutines.CoroutineStart.LAZY) {
            val reply = try {
                answer(before.copy(choice = choice), message, earlier, choice, input.operationId)
            } catch (stopped: CancellationException) {
                AiAnswer(listOf(AiPart.Problem(AiTaskStore.STOPPED, problem(AiTaskStore.STOPPED))))
            } catch (failure: ReaderFailure) {
                AiAnswer(listOf(AiPart.Problem(failure.reason, problem(failure.reason), failure.reason in RETRYABLE)))
            } catch (other: Exception) {
                AiAnswer(listOf(AiPart.Problem("server_error", problem("server_error"), true)))
            }
            withContext(NonCancellable) { finish(reader, id, input.operationId, reply, (System.nanoTime() - started) / 1_000_000) }
        }
        // One answer at a time in a thread: a second send waits for the first to end or be stopped.
        if (writing.putIfAbsent(id, Writing(input.operationId, job)) != null) {
            job.cancel()
            throw ReaderFailure("ai_thread_busy")
        }
        try { store.transaction { db ->
            insert(db, reader, message)
            db.prepareStatement("""UPDATE ai_thread SET updated_at=?, choice=?,
                title=CASE WHEN ? THEN ? ELSE title END WHERE id=?""").use {
                it.setLong(1, message.createdAt); it.setString(2, encode(choice))
                it.setBoolean(3, earlier.isEmpty() && before.title == "New conversation"); it.setString(4, cleanTitle(text))
                it.setString(5, id)
                it.executeUpdate()
            }
        } } catch (failed: Throwable) {
            writing.remove(id)
            job.cancel()
            throw failed
        }
        val thread = thread(reader, id)
        tasks.announce(reader, AiTaskEvent.Message(message))
        tasks.announce(reader, AiTaskEvent.Thread(thread))
        job.start()
        return AiSendResult(message, thread, input.operationId)
    }

    /** Stops the answer being written in a thread, wherever it has got to. */
    fun stop(reader: String, id: String): AiThread {
        val thread = thread(reader, id)
        val current = writing[id] ?: return thread
        tasks.running(current.task)?.takeIf { it.reader == reader }?.cancel()
        current.job.cancel(CancellationException(AiTaskStore.STOPPED))
        return thread
    }

    /**
     * Stops the thread answer that runs as task [task], if [reader] has one: a Stop on the task before its model has
     * started still stops the answer, which is saved as stopped.
     */
    fun stopTask(reader: String, task: String): Boolean {
        val id = writing.entries.firstOrNull { it.value.task == task }?.key ?: return false
        if (runCatching { thread(reader, id) }.isFailure) return false
        stop(reader, id)
        return true
    }

    /** Waits for the answer being written in [id], for tests. */
    suspend fun settled(id: String) {
        writing[id]?.job?.join()
    }

    private fun finish(reader: String, id: String, operation: String, reply: AiAnswer, elapsed: Long) {
        // The task says who answered and what was sent, when a model ran; an answer from the book alone has no task.
        val task = tasks.get(reader, operation)
        val answer = AiMessage(
            // What the model did before it answered comes first (#215): its reasoning, then its tool calls.
            id = UUID.randomUUID().toString(), thread = id, role = AiRole.ASSISTANT, parts = tasks.trail(operation) + reply.parts,
            task = task?.id, provider = task?.provider, sent = task?.sent, elapsedMs = elapsed, scope = reply.scope,
            createdAt = now(),
        )
        val line = reply.line ?: reply.parts.firstNotNullOfOrNull { (it as? AiPart.Text)?.text ?: (it as? AiPart.Problem)?.message }
        val saved = runCatching {
            store.transaction { db ->
                // The thread may have been deleted meanwhile: then there is nothing to save the answer in.
                val exists = db.prepareStatement("SELECT 1 FROM ai_thread WHERE id=?").use {
                    it.setString(1, id); it.executeQuery().use { r -> r.next() }
                }
                if (exists) {
                    insert(db, reader, answer)
                    db.prepareStatement("UPDATE ai_thread SET updated_at=?, last_line=? WHERE id=?").use {
                        it.setLong(1, answer.createdAt); it.setString(2, line?.lineSequence()?.firstOrNull()?.take(160))
                        it.setString(3, id); it.executeUpdate()
                    }
                }
                exists
            }
        }.getOrDefault(false)
        writing.remove(id)
        if (!saved) return
        tasks.announce(reader, AiTaskEvent.Message(answer))
        runCatching { thread(reader, id) }.getOrNull()?.let { tasks.announce(reader, AiTaskEvent.Thread(it)) }
    }

    private fun cleanTitle(text: String): String {
        val line = text.trim().lineSequence().first().filterNot(Char::isISOControl).trim()
        if (line.isEmpty()) throw ReaderFailure("invalid_ai_thread")
        return if (line.length <= 80) line else line.take(79).trimEnd() + "…"
    }

    private fun insert(db: Connection, reader: String, message: AiMessage) {
        db.prepareStatement("""INSERT INTO ai_message(id,thread_id,principal_id,role,parts,text,task_id,provider,sent,elapsed_ms,
            scope,created_at,seq,context) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,(SELECT coalesce(max(seq),0)+1 FROM ai_message WHERE thread_id=?),?)""").use {
            it.setString(1, message.id); it.setString(2, message.thread); it.setString(3, reader); it.setString(4, message.role.wire())
            it.setString(5, json.encodeToString(partsSerializer, message.parts))
            it.setString(6, message.parts.joinToString("\n") { part ->
                when (part) {
                    is AiPart.Text -> part.text
                    is AiPart.Citation -> part.quote ?: part.label
                    is AiPart.Problem -> part.message
                    is AiPart.FollowUps -> part.items.joinToString("\n")
                    else -> ""
                }
            }.take(20_000))
            it.setString(7, message.task)
            it.setString(8, message.provider?.let { p -> json.encodeToString(AiTaskProvider.serializer(), p) })
            it.setString(9, message.sent?.let { s -> json.encodeToString(AiSent.serializer(), s) })
            it.setObject(10, message.elapsedMs)
            it.setString(11, message.scope?.let { s -> json.encodeToString(AiScope.serializer(), s) })
            it.setLong(12, message.createdAt)
            it.setString(13, message.thread)
            it.setString(14, message.context.takeIf { c -> c.isNotEmpty() }?.let { c -> json.encodeToString(contexts, c) })
            it.executeUpdate()
        }
    }

    private fun thread(reader: String, id: String): AiThread =
        read("t.principal_id=? AND t.id=?", listOf(reader, id)).firstOrNull()?.let { resolved(reader, listOf(it)).single() }
            ?: throw ReaderFailure("ai_thread_not_found")

    private fun read(where: String, args: List<Any>): List<AiThread> = store.dataSource.connection.use { db ->
        db.prepareStatement("""SELECT t.id,t.title,t.mode,t.book_id,t.book_title,t.pinned,t.archived,t.choice,t.created_at,
            t.updated_at,t.last_line,(SELECT count(*) FROM ai_message m WHERE m.thread_id=t.id) FROM ai_thread t WHERE $where""").use { s ->
            args.forEachIndexed { i, arg -> s.setObject(i + 1, arg) }
            s.executeQuery().use { r -> buildList { while (r.next()) add(thread(r)) } }
        }
    }

    private fun thread(r: ResultSet): AiThread {
        val id = r.getString(1)
        val mode = r.getString(3)
        val live = writing[id]?.task
        val line = r.getString(11)
        return AiThread(
            id = id, title = r.getString(2), mode = mode, book = r.getString(4), bookTitle = r.getString(5),
            pinned = r.getBoolean(6), archived = r.getBoolean(7), choice = r.getString(8)?.let { json.decodeFromString(AiModelChoice.serializer(), it) },
            createdAt = r.getLong(9), updatedAt = r.getLong(10),
            preview = modeLabel(mode) + when {
                live != null -> " · writing"
                line != null -> " · $line"
                else -> ""
            },
            liveTask = live, messages = r.getInt(12),
        )
    }

    private fun messages(thread: String): List<AiMessage> = store.dataSource.connection.use { db ->
        db.prepareStatement("""SELECT id,role,parts,task_id,provider,sent,elapsed_ms,scope,created_at,context FROM ai_message
            WHERE thread_id=? ORDER BY seq LIMIT 500""").use { s ->
            s.setString(1, thread)
            s.executeQuery().use { r ->
                buildList {
                    while (r.next()) add(AiMessage(
                        id = r.getString(1), thread = thread,
                        role = if (r.getString(2) == "reader") AiRole.READER else AiRole.ASSISTANT,
                        parts = json.decodeFromString(partsSerializer, r.getString(3)),
                        task = r.getString(4),
                        provider = r.getString(5)?.let { json.decodeFromString(AiTaskProvider.serializer(), it) },
                        sent = r.getString(6)?.let { json.decodeFromString(AiSent.serializer(), it) },
                        elapsedMs = r.getObject(7)?.let { r.getLong(7) },
                        scope = r.getString(8)?.let { json.decodeFromString(AiScope.serializer(), it) },
                        createdAt = r.getLong(9),
                        context = r.getString(10)?.let { json.decodeFromString(contexts, it) }.orEmpty(),
                    ))
                }
            }
        }
    }
}
