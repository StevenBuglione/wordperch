package wordperch.server.intelligence

import java.sql.Connection
import java.sql.ResultSet
import java.time.Clock
import java.util.concurrent.ConcurrentHashMap
import kotlin.coroutines.AbstractCoroutineContextElement
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onSubscription
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withContext
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import wordperch.server.install.Store
import wordperch.server.library.ReaderFailure
import wordperch.study.AdminAiTasks
import wordperch.study.AiPart
import wordperch.study.AiQueue
import wordperch.study.AiReasoningSource
import wordperch.study.AiReasoningState
import wordperch.study.AiSent
import wordperch.study.AiStep
import wordperch.study.AiStepKind
import wordperch.study.AiTask
import wordperch.study.AiTaskEvent
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskOrigin
import wordperch.study.AiTaskProvider
import wordperch.study.AiToolState
import wordperch.study.AiTaskStatus
import wordperch.study.AiTasks

/**
 * The one place that says which AI work is running (#211, #212). Every run that sends a reader's text, a book's text or
 * audio to a model registers here, whatever started it: a reader's question, a background job, Talk or a preview demo.
 *
 * - The durable record is `ai_task`. It keeps each task's kind, book, provider, steps, status and timings for 30 days, so
 *   Activity can show what ran after the page or the server restarts. A task still running when the server stopped
 *   reads as failed with `server_restarted`.
 * - The live part is in memory: each running task's [Job], so Stop really cancels the server work, and a per-reader
 *   event flow that carries steps, status changes and the answer's text as it streams.
 *
 * The receipts (`ai_operation`), the job tables and the study tickets keep their own jobs (usage and limits, scheduling,
 * sealing). Nothing reads "what is running" from them any more.
 */
internal class AiTaskStore(
    private val store: Store,
    private val clock: Clock = Clock.systemUTC(),
    /**
     * Whether this process marks every queued or running task failed when it first opens the tasks. Off when the front
     * door runs that sweep before starting this server (S20), so it doesn't fail the tasks the front door runs.
     */
    sweep: Boolean = wordperch.server.frontdoor.KotlinRunners.sweepsAiTasks(wordperch.server.frontdoor.KotlinRunners.off),
) {
    private val json = Json { encodeDefaults = false; ignoreUnknownKeys = true }
    private val steps = ListSerializer(AiStep.serializer())
    private val live = ConcurrentHashMap<String, Handle>()
    private val events = MutableSharedFlow<Pair<String?, AiTaskEvent>>(
        extraBufferCapacity = 512, onBufferOverflow = BufferOverflow.DROP_OLDEST)

    init {
        // Nothing from before this start can still be running: say so rather than leave it spinning.
        if (sweep) store.transaction { db ->
            db.prepareStatement("""UPDATE ai_task SET status='failed',problem='server_restarted',finished_at=?
                WHERE status IN ('queued','running')""").use { it.setLong(1, now()); it.executeUpdate() }
        }
    }

    private fun now() = clock.millis()

    /**
     * One registered task. Steps and status changes are written through and published at once. [cancel] stops the
     * work it runs; [end] records how it ended, once.
     */
    /**
     * What a task's model did before its answer (#215): its reasoning and tool calls, kept until the thread that asked
     * takes them for the answer with [trail]. Only the latest [MAX_TRAILS] are kept.
     */
    private val trails = object : LinkedHashMap<String, Trail>() {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, Trail>) = size > MAX_TRAILS
    }

    internal class Trail {
        private val reasoning = StringBuilder()
        private var source = AiReasoningSource.RAW
        private var startedAt: Long? = null
        private var endedAt: Long? = null
        private val calls = LinkedHashMap<String, AiPart.ToolCall>()

        @Synchronized fun thought(delta: String, from: AiReasoningSource, at: Long) {
            if (startedAt == null) startedAt = at
            if (from == AiReasoningSource.SUMMARY) source = from
            if (reasoning.length < MAX_REASONING) reasoning.append(delta.take(MAX_REASONING - reasoning.length))
        }

        /** The answer's text began: the reasoning before it is over. */
        @Synchronized fun answered(at: Long) { if (startedAt != null && endedAt == null) endedAt = at }

        @Synchronized fun call(call: AiPart.ToolCall) { if (call.callId in calls || calls.size < MAX_CALLS) calls[call.callId] = call }

        @Synchronized fun parts(at: Long): List<AiPart> = buildList {
            val started = startedAt
            if (started != null && reasoning.isNotBlank()) {
                val seconds = (((endedAt ?: at) - started + 500) / 1000).toInt().coerceAtLeast(1)
                add(AiPart.Reasoning(reasoning.toString().trim(), seconds, AiReasoningState.DONE, source, started))
            }
            // A call still running when the answer ended was cut short.
            addAll(calls.values.map { if (it.state == AiToolState.RUNNING) it.copy(state = AiToolState.FAILED) else it })
        }
    }

    /** Takes what task [id]'s model did before its answer, in a message's order: its reasoning, then its tool calls. */
    fun trail(id: String): List<AiPart> = synchronized(trails) { trails.remove(id) }?.parts(now()).orEmpty()

    inner class Handle internal constructor(val reader: String?, @Volatile var task: AiTask) :
        AbstractCoroutineContextElement(AiTaskStore.Key) {
        @Volatile internal var job: Job? = null
        @Volatile var stopped = false
            private set
        @Volatile internal var cancellable = true
        /** Who asked it to stop: `reader` or `owner`. */
        @Volatile private var stoppedBy: String? = null

        val id get() = task.id

        /**
         * Ends the step before, which then says what it did ("Read chapter 3"), and starts [kind] with [label], unless it
         * is that step already. [count] is how many the step handles, such as the passages it sends.
         */
        fun step(kind: AiStepKind, label: String, count: Int? = null) = update { current ->
            val last = current.steps.lastOrNull()
            if (last != null && last.kind == kind && last.label == label && last.endedAt == null) return@update null
            val at = now()
            val closed = current.steps.map { if (it.endedAt == null) done(it, at) else it }
            current.copy(steps = (closed + AiStep(kind, label.take(120), at, count = count)).takeLast(MAX_STEPS))
        }?.also { publish(AiTaskEvent.Step(id, it.steps.last())) }

        /** Waiting for a model that answers one request at a time, such as Home Library. */
        fun queued(label: String, queue: AiQueue = AiQueue(1, "model_busy")) {
            if (task.status.ended) return
            update { it.copy(status = AiTaskStatus.QUEUED, queue = queue) }?.let { publish(AiTaskEvent.Changed(it)) }
            step(AiStepKind.WAITING, label)
        }

        fun running(kind: AiStepKind = AiStepKind.WRITING, label: String = "Writing", count: Int? = null) {
            if (task.status != AiTaskStatus.RUNNING && !task.status.ended)
                update { it.copy(status = AiTaskStatus.RUNNING, queue = null) }?.let { publish(AiTaskEvent.Changed(it)) }
            step(kind, label, count)
        }

        /** What left the server, as it leaves: every model run says how much it sent and to whom (#211). */
        fun sent(sent: AiSent) {
            if (task.sent == sent || task.status.ended) return
            update { it.copy(sent = sent) }?.let { publish(AiTaskEvent.Changed(it)) }
        }

        /** The book's title, once the run has read it. */
        fun bookTitle(title: String) {
            if (task.bookTitle == title) return
            update { it.copy(bookTitle = title.take(200)) }?.let { publish(AiTaskEvent.Changed(it)) }
        }

        fun provider(provider: AiTaskProvider) {
            if (task.provider == provider) return
            update { it.copy(provider = provider) }?.let { publish(AiTaskEvent.Changed(it)) }
        }

        /** Part of the answer, as the provider streams it. Not stored: the finished answer lives where it always did. */
        fun text(delta: String) {
            if (delta.isEmpty() || task.status.ended) return
            trails[id]?.answered(now())
            publish(AiTaskEvent.Text(id, delta))
        }

        /**
         * Part of the model's own reasoning, as its provider returns it (#215); [summary] when it is a summary of the
         * thinking. Kept for the answer's [AiPart.Reasoning] and streamed at once.
         */
        fun reasoning(delta: String, summary: Boolean = false) {
            if (delta.isEmpty() || task.status.ended) return
            val source = if (summary) AiReasoningSource.SUMMARY else AiReasoningSource.RAW
            trail().thought(delta, source, now())
            publish(AiTaskEvent.Reasoning(id, delta, source))
        }

        /** A tool call started or ended (#215): kept, by its id, for the answer's [AiPart.ToolCall]s and streamed at once. */
        fun tool(call: AiPart.ToolCall) {
            if (task.status.ended) return
            val shown = call.copy(label = call.label.oneLine(120), input = call.input.oneLine(160), result = call.result?.oneLine(160))
            trail().call(shown)
            publish(AiTaskEvent.Tool(id, shown))
        }

        private fun trail() = synchronized(trails) { trails.getOrPut(id) { Trail() } }

        /** Stops the work, for [by]: `reader` or `owner`. Returns false when it had already ended. */
        fun cancel(by: String = "reader"): Boolean {
            if (task.status.ended || !cancellable) return false
            stoppedBy = by
            stopped = true
            job?.cancel(CancellationException(STOPPED)) ?: end(AiTaskStatus.STOPPED)
            return true
        }

        /** Records the end once; a later call changes nothing. */
        fun end(status: AiTaskStatus, problem: String? = null) {
            require(status.ended)
            val ended = update { current ->
                if (current.status.ended) return@update null
                val at = now()
                // A step cut short by a stop or a failure keeps its present-tense label: it didn't happen.
                current.copy(status = status, problem = problem?.take(80), finishedAt = at, cancellable = false, queue = null,
                    stoppedBy = if (status == AiTaskStatus.STOPPED) stoppedBy ?: "reader" else null,
                    steps = current.steps.map { if (it.endedAt != null) it else if (status == AiTaskStatus.DONE) done(it, at) else it.copy(endedAt = at) },
                    retryable = status == AiTaskStatus.FAILED && problem in RETRYABLE ||
                        status == AiTaskStatus.REFUSED && problem in BUSY,
                    summary = current.sent?.let { sent -> summary(sent) })
            } ?: return
            live.remove(id, this)
            publish(AiTaskEvent.Changed(ended))
        }

        @Synchronized private fun update(change: (AiTask) -> AiTask?): AiTask? {
            val next = change(task) ?: return null
            val shown = AiProblems.explained(next.copy(cancellable = !next.status.ended && cancellable))
            task = shown
            write(shown)
            return shown
        }

        private fun publish(event: AiTaskEvent) { events.tryEmit(reader to event) }

        override fun toString() = "AiTask(${task.kind}, $id)"
    }

    companion object Key : CoroutineContext.Key<Handle> {
        const val STOPPED = "ai_task_stopped"
        private const val MAX_STEPS = 24
        const val MAX_TRAILS = 64
        const val MAX_REASONING = 20_000
        const val MAX_CALLS = 24

        /** [this] as one line of at most [max] characters. */
        internal fun String.oneLine(max: Int) = replace(Regex("\\s+"), " ").trim().let { if (it.length <= max) it else it.take(max - 1).trimEnd() + "…" }
        private const val RETENTION = 30L * 24 * 3600 * 1000
        private const val RECENT = 7L * 24 * 3600 * 1000
        private val REFUSALS = setOf(
            "intelligence_limit_daily", "intelligence_limit_monthly", "intelligence_limit_spend",
            "intelligence_book_private", "intelligence_account_required", "intelligence_confirmation_required",
            "intelligence_comparison_used", "intelligence_comparison_limit", "provider_grant_required",
            "remote_provider_consent_required", "study_prompt_consent_required", "local_provider_busy",
            "curator_grant_required", "study_schedule_grant_required",
        )

        /** Failures that were the provider's, the network's or a restart's: trying again may work. */
        private val RETRYABLE = setOf("local_provider_unavailable", "provider_outcome_unknown", "server_restarted",
            "codex_voice_dropped", "server_error", "provider_unavailable", "upstream_unavailable", "ai_answer_empty")
        private val BUSY = setOf("local_provider_busy", "openrouter_free_busy")

        private fun count(n: Int, one: String) = if (n == 1) "1 $one" else "$n ${one}s"

        private val PAST = mapOf(
            "Listening" to "Listened", "Answering" to "Answered", "Summarizing" to "Summarized", "Writing" to "Wrote",
            "Waiting" to "Waited", "Reading" to "Read", "Finding" to "Found", "Checking" to "Checked", "Sending" to "Sent",
            "Saving" to "Saved", "Speaking" to "Spoke", "Thinking" to "Thought", "Searching" to "Searched",
            "Preparing" to "Prepared", "Describing" to "Described", "Looking" to "Looked",
        )

        /** A step's label once it is done: "Reading chapter 3" reads "Read chapter 3", and "Writing" "Wrote the answer". */
        fun past(label: String): String {
            if (label == "Writing") return "Wrote the answer"
            val first = label.substringBefore(' ')
            return PAST[first]?.let { it + label.removePrefix(first) } ?: label
        }

        private fun done(step: AiStep, at: Long) = step.copy(endedAt = at, doneLabel = step.doneLabel ?: past(step.label))

        /** The collapsed line: "Read 6 passages and 3 notes". */
        fun summary(sent: AiSent): String? {
            val parts = listOfNotNull(sent.passages.takeIf { it > 0 }?.let { count(it, "passage") },
                sent.notes.takeIf { it > 0 }?.let { count(it, "note") })
            return if (parts.isEmpty()) null else "Read " + parts.joinToString(" and ")
        }

        /** How a failure reads in Activity: refused when it never ran, stopped when stopped, failed otherwise. */
        fun outcome(reason: String) = when {
            reason == STOPPED -> AiTaskStatus.STOPPED
            // OpenRouter's own failures after the request was sent ran; the others stopped it before anything left.
            reason == "openrouter_failed" || reason == "openrouter_outcome_unknown" -> AiTaskStatus.FAILED
            reason in REFUSALS || reason.startsWith("openrouter_") -> AiTaskStatus.REFUSED
            else -> AiTaskStatus.FAILED
        }

        /** The task the calling coroutine runs for, if any. */
        suspend fun current(): Handle? = currentCoroutineContext()[Key]
    }

    /** Work done for a message in a thread (#211): a task started below it belongs to that thread and message. */
    class Link(val thread: String, val message: String) : AbstractCoroutineContextElement(Link) {
        companion object Key : CoroutineContext.Key<Link>
    }

    /** Tells [reader]'s open streams about a thread or a message, on the same stream as their tasks. */
    fun announce(reader: String, event: AiTaskEvent) {
        events.tryEmit(reader to event)
    }

    /** Registers a task and returns its handle; the caller ends it. Prefer [run], which ends it for you. */
    fun start(
        reader: String?, id: String, kind: AiTaskKind, title: String, origin: AiTaskOrigin = AiTaskOrigin.READER,
        book: String? = null, bookTitle: String? = null, provider: AiTaskProvider? = null, thread: String? = null,
        status: AiTaskStatus = AiTaskStatus.RUNNING, cancellable: Boolean = true, message: String? = null,
    ): Handle {
        require(!status.ended)
        val task = AiTask(id = id, kind = kind, status = status, origin = origin, title = title.trim().take(160),
            book = book, bookTitle = bookTitle?.take(200), thread = thread, message = message, provider = provider, startedAt = now(),
            cancellable = cancellable, mode = AiTaskProviders.mode(kind))
        val handle = Handle(reader, task).also { it.cancellable = cancellable }
        // A retried request with the same operation id is the same task: it carries on rather than starting twice.
        live.putIfAbsent(id, handle)?.let { existing ->
            if (existing.reader != reader) throw ReaderFailure("operation_reused")
            return existing
        }
        store.transaction { db ->
            db.prepareStatement("SELECT principal_id FROM ai_task WHERE id=?").use {
                it.setString(1, id)
                it.executeQuery().use { r -> if (r.next() && r.getString(1) != reader) { live.remove(id); throw ReaderFailure("operation_reused") } }
            }
            db.prepareStatement("""INSERT INTO ai_task(id,principal_id,kind,status,origin,title,book_id,book_title,thread_id,
                provider,steps,started_at,finished_at,problem,mode,message_id) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,NULL,NULL,?,?)
                ON CONFLICT(id) DO UPDATE SET status=excluded.status,steps=excluded.steps,started_at=excluded.started_at,
                    finished_at=NULL,problem=NULL,provider=excluded.provider,sent=NULL,retryable=0,summary=NULL""").use {
                it.setString(1, id); it.setString(2, reader); it.setString(3, kind.wire()); it.setString(4, status.wire())
                it.setString(5, origin.wire()); it.setString(6, task.title); it.setString(7, book); it.setString(8, task.bookTitle)
                it.setString(9, thread); it.setString(10, provider?.let { p -> json.encodeToString(AiTaskProvider.serializer(), p) })
                it.setString(11, "[]"); it.setLong(12, task.startedAt); it.setString(13, task.mode); it.setString(14, message)
                it.executeUpdate()
            }
            db.prepareStatement("DELETE FROM ai_task WHERE finished_at IS NOT NULL AND finished_at<?").use {
                it.setLong(1, task.startedAt - RETENTION); it.executeUpdate()
            }
        }
        events.tryEmit(reader to AiTaskEvent.Changed(handle.task))
        return handle
    }

    /**
     * Runs [work] as a task. Stop cancels [work] on the server; the caller's own request then ends with
     * `ai_task_stopped` rather than a dropped connection. A [ReaderFailure] ends it as refused or failed with that
     * reason, and is thrown on unchanged. The handle is in the coroutine context, so [current] finds it anywhere below.
     */
    suspend fun <T> run(
        reader: String?, id: String, kind: AiTaskKind, title: String, origin: AiTaskOrigin = AiTaskOrigin.READER,
        book: String? = null, bookTitle: String? = null, provider: AiTaskProvider? = null, thread: String? = null,
        status: AiTaskStatus = AiTaskStatus.RUNNING, work: suspend (Handle) -> T,
    ): T {
        val handle = start(reader, id, kind, title, origin, book, bookTitle, provider, thread, status)
        return run(handle, work)
    }

    /** Runs [work] for a task already started. */
    suspend fun <T> run(handle: Handle, work: suspend (Handle) -> T): T = try {
        coroutineScope {
            val running = async(handle) { work(handle) }
            handle.job = running
            try {
                running.await()
            } catch (stopped: CancellationException) {
                // Our own Stop cancelled the work while the request waits: answer the request rather than vanish.
                if (handle.stopped && isActive) throw ReaderFailure(STOPPED)
                throw stopped
            }
        }.also { handle.end(AiTaskStatus.DONE) }
    } catch (failure: ReaderFailure) {
        // A provider may report its own cancellation as unavailable: once stopped, the request is told it was stopped.
        if (handle.stopped) {
            handle.end(AiTaskStatus.STOPPED)
            throw if (failure.reason == STOPPED) failure else ReaderFailure(STOPPED)
        }
        handle.end(outcome(failure.reason), failure.reason)
        throw failure
    } catch (cancelled: CancellationException) {
        handle.end(AiTaskStatus.STOPPED)
        throw cancelled
    } catch (other: Throwable) {
        handle.end(AiTaskStatus.FAILED, "server_error")
        throw other
    } finally {
        handle.job = null
    }

    /** Runs [work] inside the current task when there is one, or as a new task otherwise. */
    suspend fun <T> within(
        reader: String?, id: String, kind: AiTaskKind, title: String, origin: AiTaskOrigin = AiTaskOrigin.READER,
        book: String? = null, provider: AiTaskProvider? = null, work: suspend (Handle) -> T,
    ): T {
        // A run inside a task someone already started, such as one chapter of a Prepare books job, belongs to it.
        val current = current()
        if (current != null) {
            provider?.let(current::provider)
            return work(current)
        }
        val link = currentCoroutineContext()[Link]
        val handle = start(reader, id, kind, title, origin, book, provider = provider, thread = link?.thread, message = link?.message)
        return run(handle, work)
    }

    fun running(id: String): Handle? = live[id]

    /** A reader's running tasks and their last seven days. */
    fun list(reader: String): AiTasks {
        val all = read("principal_id=? AND started_at>=?", reader, now() - RECENT)
        return AiTasks(running = all.filter { it.running }.map(::shown), recent = all.filterNot { it.running })
    }

    fun get(reader: String, id: String): AiTask? =
        live[id]?.takeIf { it.reader == reader }?.task ?: read("principal_id=? AND id=?", reader, id).firstOrNull()

    /** Stops one of the reader's tasks. A finished task is returned as it is. */
    fun cancel(reader: String, id: String): AiTask {
        val handle = live[id]
        if (handle != null && handle.reader == reader) {
            handle.cancel()
            return handle.task
        }
        return get(reader, id) ?: throw ReaderFailure("ai_task_not_found")
    }

    /** The owner's view: background work in full, and only a count of readers' running tasks. */
    fun admin(): AdminAiTasks {
        val background = read("origin<>'reader' AND started_at>=?", now() - RECENT)
        val readers = live.values.count { it.reader != null && it.task.origin == AiTaskOrigin.READER && !it.task.status.ended }
        return AdminAiTasks(background.filter { it.running }.map(::shown), background.filterNot { it.running }, readers)
    }

    /** Stops a background task for the owner. */
    fun cancelBackground(id: String): AiTask {
        val handle = live[id]?.takeIf { it.task.origin != AiTaskOrigin.READER } ?: throw ReaderFailure("ai_task_not_found")
        handle.cancel("owner")
        return handle.task
    }

    /** One reader's events: a snapshot of what is running, then every change as it happens. */
    fun events(reader: String): Flow<AiTaskEvent> = events
        // Subscribed before the snapshot is read, so nothing that changes between them is lost.
        .onSubscription { emit(reader to withContext(Dispatchers.IO) { snapshot(reader) }) }
        .filter { it.first == reader }
        .map { it.second }

    fun snapshot(reader: String) = AiTaskEvent.Snapshot(list(reader).running)

    /** What the stream shows of a live task: the in-memory copy, which may be ahead of the row. */
    private fun shown(task: AiTask) = live[task.id]?.task ?: task

    private fun write(task: AiTask) = store.transaction { db ->
        db.prepareStatement("""UPDATE ai_task SET status=?,steps=?,provider=?,finished_at=?,problem=?,book_title=?,sent=?,
            retryable=?,summary=?,stopped_by=? WHERE id=?""").use {
            it.setString(1, task.status.wire())
            it.setString(2, json.encodeToString(steps, task.steps))
            it.setString(3, task.provider?.let { p -> json.encodeToString(AiTaskProvider.serializer(), p) })
            it.setObject(4, task.finishedAt)
            it.setString(5, task.problem)
            it.setString(6, task.bookTitle)
            it.setString(7, task.sent?.let { s -> json.encodeToString(AiSent.serializer(), s) })
            it.setBoolean(8, task.retryable)
            it.setString(9, task.summary)
            it.setString(10, task.stoppedBy)
            it.setString(11, task.id)
            it.executeUpdate()
        }
    }

    private fun read(where: String, vararg args: Any): List<AiTask> = store.dataSource.connection.use { db: Connection ->
        db.prepareStatement("""SELECT id,kind,status,origin,title,book_id,book_title,thread_id,provider,steps,started_at,
            finished_at,problem,mode,sent,retryable,summary,message_id,stopped_by FROM ai_task WHERE $where ORDER BY started_at DESC,rowid DESC LIMIT 50""").use { statement ->
            args.forEachIndexed { i, arg -> statement.setObject(i + 1, arg) }
            statement.executeQuery().use { rows -> buildList { while (rows.next()) add(task(rows)) } }
        }
    }

    private fun task(r: ResultSet): AiTask {
        val status = AiTaskStatus.entries.first { it.wire() == r.getString(3) }
        return AiProblems.explained(AiTask(
            id = r.getString(1),
            kind = AiTaskKind.entries.firstOrNull { it.wire() == r.getString(2) } ?: AiTaskKind.OTHER,
            status = status,
            origin = AiTaskOrigin.entries.first { it.wire() == r.getString(4) },
            title = r.getString(5), book = r.getString(6), bookTitle = r.getString(7), thread = r.getString(8),
            provider = r.getString(9)?.let { json.decodeFromString(AiTaskProvider.serializer(), it) },
            steps = json.decodeFromString(steps, r.getString(10)),
            startedAt = r.getLong(11), finishedAt = r.getObject(12)?.let { r.getLong(12) }, problem = r.getString(13),
            cancellable = !status.ended && live[r.getString(1)]?.cancellable == true,
            mode = r.getString(14), sent = r.getString(15)?.let { json.decodeFromString(AiSent.serializer(), it) },
            retryable = r.getBoolean(16), summary = r.getString(17), message = r.getString(18), stoppedBy = r.getString(19),
        ))
    }
}

/** The name each value has on the wire and in `ai_task`. */
internal fun Enum<*>.wire() = name.lowercase()
