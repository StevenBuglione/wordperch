package wordperch.client

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import wordperch.study.AiPart
import wordperch.study.AiReasoningSource
import wordperch.study.AiReasoningState
import wordperch.study.AiStep
import wordperch.study.AiTask
import wordperch.study.AiTaskEvent
import wordperch.study.AiTaskStatus

/**
 * The reader's AI activity (#211, #212), as the activity indicator, the Activity view and the chat read it: every task
 * the server is running or ran recently, each one's steps and streamed answer, and Stop.
 *
 * One stream per reader carries everything. [start] follows it, reconnecting with backoff and reading the list again
 * after each reconnect, so nothing that ended while offline is missed. A server older than the task store has no such
 * routes: [supported] turns false, the lists stay empty, and nothing is retried.
 */
class AiActivity(
    private val client: WordPerchClient,
    private val scope: CoroutineScope,
    /** A paired TV follows its reader's tasks. */
    private val display: Boolean = false,
    /** How long to wait before reconnecting after the [attempt]th failure in a row. */
    private val backoff: (attempt: Int) -> Long = { attempt -> minOf(30_000L, 1_000L shl minOf(attempt, 5)) },
    /** Epoch milliseconds now: when this app saw reasoning start and end. */
    private val now: () -> Long = { kotlin.time.Clock.System.now().toEpochMilliseconds() },
) {
    private val all = MutableStateFlow<Map<String, AiTask>>(emptyMap())
    private val texts = MutableStateFlow<Map<String, String>>(emptyMap())
    private val reasonings = MutableStateFlow<Map<String, AiPart.Reasoning>>(emptyMap())
    private val calls = MutableStateFlow<Map<String, List<AiPart.ToolCall>>>(emptyMap())
    private val _tasks = MutableStateFlow<List<AiTask>>(emptyList())
    private val _running = MutableStateFlow(0)
    private val _supported = MutableStateFlow(true)
    private val _connected = MutableStateFlow(false)
    private var job: Job? = null
    private val _conversation = MutableSharedFlow<AiTaskEvent>(extraBufferCapacity = 64)

    /** Threads and messages as the server saves them (#211): what [AiConversations] folds into its lists. */
    val conversation: SharedFlow<AiTaskEvent> = _conversation.asSharedFlow()

    /** Running tasks first, then the ones that ended, newest first in each. */
    val tasks: StateFlow<List<AiTask>> = _tasks.asStateFlow()
    /** How many tasks are queued or running: the indicator's number. */
    val running: StateFlow<Int> = _running.asStateFlow()
    /** False once the server turns out to have no task routes. */
    val supported: StateFlow<Boolean> = _supported.asStateFlow()
    /** Whether the stream is open now. */
    val connected: StateFlow<Boolean> = _connected.asStateFlow()

    /** One task as it changes; null until it is known, or once it has left the list. */
    fun task(id: String): Flow<AiTask?> = all.map { it[id] }.distinctUntilChanged()

    /** The answer's text so far, as the provider streams it. Empty for a task that streams none. */
    fun answer(id: String): Flow<String> = texts.map { it[id].orEmpty() }.distinctUntilChanged()

    /**
     * The model's own reasoning so far, streaming until the answer's text begins (#215); null when the provider returns
     * none. [AiPart.Reasoning.startedAt] is when this app saw it start; the saved answer carries the server's times.
     */
    fun reasoning(id: String): Flow<AiPart.Reasoning?> = reasonings.map { it[id] }.distinctUntilChanged()

    /** The tool calls so far, in call order, each as it last changed (#215). */
    fun toolCalls(id: String): Flow<List<AiPart.ToolCall>> = calls.map { it[id].orEmpty() }.distinctUntilChanged()

    /** Starts following the stream. Calling it again while it runs does nothing. */
    fun start() {
        if (job?.isActive == true || !_supported.value) return
        job = scope.launch {
            var failures = 0
            while (isActive) {
                try {
                    refresh()
                    client.aiTaskEvents(display) { event ->
                        failures = 0
                        _connected.value = true
                        apply(event)
                    }
                } catch (e: CancellationException) {
                    throw e
                } catch (e: ApiException) {
                    if (e.status == 404 || e.status == 405) { _supported.value = false; clear(); return@launch }
                    // Signed out: the app signs in again and starts a new activity.
                    if (e.status == 401) { clear(); return@launch }
                } catch (_: Exception) {
                    // The network or the server went away: try again below.
                }
                _connected.value = false
                delay(backoff(failures++))
            }
        }
    }

    fun stop() {
        job?.cancel()
        job = null
        _connected.value = false
    }

    /** Reads the whole list again: what is running and the last seven days. */
    suspend fun refresh() {
        val listed = client.aiTasks(display)
        all.value = (listed.running + listed.recent).associateBy { it.id }
        publish()
    }

    /** Stops [id] on the server, and shows what the server says at once. */
    suspend fun cancel(id: String): AiTask = client.cancelAiTask(id, display).also { apply(AiTaskEvent.Changed(it)) }

    /** Folds one event from the stream into the state. */
    fun apply(event: AiTaskEvent) {
        when (event) {
            is AiTaskEvent.Snapshot -> all.update { current ->
                // What the server says is running now; a task this app still thought running has ended meanwhile,
                // and the next refresh brings how.
                current.filterValues { !it.running } + event.tasks.associateBy { it.id }
            }
            is AiTaskEvent.Changed -> all.update { it + (event.task.id to event.task) }
            is AiTaskEvent.Step -> all.update { current ->
                val task = current[event.id] ?: return@update current
                current + (event.id to task.copy(steps = appended(task.steps, event.step)))
            }
            is AiTaskEvent.Text -> {
                texts.update { it + (event.id to (it[event.id].orEmpty() + event.delta)) }
                // The answer began: the reasoning before it is done.
                reasonings.update { current ->
                    val r = current[event.id]?.takeIf { it.state == AiReasoningState.STREAMING } ?: return@update current
                    current + (event.id to r.copy(state = AiReasoningState.DONE,
                        seconds = r.startedAt?.let { (((now() - it) + 500) / 1000).toInt().coerceAtLeast(1) }))
                }
            }
            is AiTaskEvent.Reasoning -> reasonings.update { current ->
                val r = current[event.id] ?: AiPart.Reasoning("", state = AiReasoningState.STREAMING, source = event.source, startedAt = now())
                current + (event.id to r.copy(text = r.text + event.delta,
                    source = if (event.source == AiReasoningSource.SUMMARY) event.source else r.source))
            }
            is AiTaskEvent.Tool -> calls.update { current ->
                val list = current[event.id].orEmpty()
                val at = list.indexOfFirst { it.callId == event.call.callId }
                current + (event.id to if (at < 0) list + event.call else list.toMutableList().also { it[at] = event.call })
            }
            is AiTaskEvent.Thread, is AiTaskEvent.Message -> { _conversation.tryEmit(event); return }
            AiTaskEvent.Ping -> return
        }
        publish()
    }

    private fun appended(steps: List<AiStep>, step: AiStep): List<AiStep> {
        val last = steps.lastOrNull()
        if (last != null && last.kind == step.kind && last.label == step.label && last.endedAt == null) return steps
        return steps.map { if (it.endedAt == null) it.copy(endedAt = step.at) else it } + step
    }

    private fun publish() {
        val (running, ended) = all.value.values.partition { it.running }
        val shown = running.sortedByDescending { it.startedAt } + ended.sortedByDescending { it.startedAt }.take(MAX_ENDED)
        val kept = shown.mapTo(mutableSetOf()) { it.id }
        if (kept.size != all.value.size) all.update { it.filterKeys(kept::contains) }
        texts.update { it.filterKeys(kept::contains) }
        reasonings.update { it.filterKeys(kept::contains) }
        calls.update { it.filterKeys(kept::contains) }
        _tasks.value = shown
        _running.value = running.size
    }

    private fun clear() {
        all.value = emptyMap()
        texts.value = emptyMap()
        reasonings.value = emptyMap()
        calls.value = emptyMap()
        publish()
    }

    private companion object { const val MAX_ENDED = 50 }
}

/** Whether a task can still be stopped from here. */
val AiTask.stoppable get() = cancellable && !status.ended

/** Seconds since it started, or how long it ran once it ended. */
fun AiTask.elapsedSeconds(now: Long): Long = ((finishedAt ?: now) - startedAt).coerceAtLeast(0) / 1000

/** Whether it ended without its answer: stopped, failed or refused. */
val AiTask.unanswered get() = status == AiTaskStatus.STOPPED || status == AiTaskStatus.FAILED || status == AiTaskStatus.REFUSED
