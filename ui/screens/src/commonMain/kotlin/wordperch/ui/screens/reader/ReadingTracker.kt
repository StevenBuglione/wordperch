package wordperch.ui.screens.reader

import kotlinx.coroutines.CancellationException
import wordperch.client.ApiException
import wordperch.client.ReadingAck
import wordperch.client.ReadingWriter
import wordperch.client.WordPerchClient

/*
 * What the reader actually read (F-07, shared rule 1). Ask, X-Ray, Define, recaps and search in the
 * book only reach as far as text the reader read without a gap. The reader says what is on screen;
 * every couple of seconds this tells the server how far on that is. The server takes it only as fast
 * as anyone reads, so a scrub, a jump from Contents or a quick flick through pages counts for nothing
 * until the reader reads there. Failures wait for the next step; nothing here ever stops the reading.
 */

/** The server's side of reporting, so the tracker can be tested without one. */
internal interface ReadingReports {
    suspend fun start(href: String, offset: Int): ReadingWriter
    suspend fun send(epoch: String, sequence: Int, end: Int, operationId: String): ReadingAck
    suspend fun stop(epoch: String)
}

/** Reports for [edition]: a reader's own ([revision] is their place's, as last saved), or a paired TV's. */
internal fun readingReports(client: WordPerchClient, edition: String, display: Boolean, revision: () -> Int) = object : ReadingReports {
    override suspend fun start(href: String, offset: Int) = client.startReading(edition, href, offset, revision(), display)
    override suspend fun send(epoch: String, sequence: Int, end: Int, operationId: String) = client.readTo(edition, epoch, sequence, end, operationId, display)
    override suspend fun stop(epoch: String) = client.stopReading(edition, epoch, display)
}

internal class ReadingTracker(private val reports: ReadingReports, private val newId: () -> String = ::operationUuid) {
    private class Batch(val sequence: Int, val end: Int, val id: String)

    private var href: String? = null
    private var from = 0
    private var seen = 0
    private var writer: ReadingWriter? = null
    private var sequence = 0
    private var accepted = 0
    private var pending: Batch? = null
    /** An end the server refused as no text (whitespace only); nothing is sent until reading passes it. */
    private var stuckAt = -1
    /** The section reached its end, or can't be reported; nothing more is sent for it. */
    private var finished = false
    /** The writer of a section the reader left, still to be stopped once its last batch is in. */
    private var leaving: ReadingWriter? = null
    private var leavingSeen = 0

    /** Text from [start] to [end] of section [href] is on screen now. */
    fun seen(href: String, start: Int, end: Int) {
        if (end <= start) return
        if (href != this.href) {
            writer?.let { if (leaving == null) { leaving = it; leavingSeen = seen } }
            this.href = href
            from = start
            seen = end
            writer = null; pending = null; sequence = 0; accepted = start; stuckAt = -1; finished = false
            return
        }
        if (writer == null && start < from && start >= accepted) from = start
        seen = maxOf(seen, end)
    }

    /** One step of reporting; call it every couple of seconds while the book is open. */
    suspend fun step() {
        leaving?.let { old ->
            leaving = null
            attempt { reports.stop(old.epoch) }
        }
        val h = href ?: return
        if (finished) return
        val w = writer ?: run {
            val started = attempt { reports.start(h, from) }
            if (started == null) return
            writer = started; sequence = 0; accepted = started.offset; pending = null
            return
        }
        if (seen <= accepted || seen <= stuckAt) return
        val batch = pending ?: Batch(sequence + 1, minOf(seen, accepted + MAX_BATCH), newId()).also { pending = it }
        try {
            val ack = reports.send(w.epoch, batch.sequence, batch.end, batch.id)
            sequence = ack.sequence; accepted = ack.end; pending = null
        } catch (e: CancellationException) {
            throw e
        } catch (e: ApiException) {
            when (e.code) {
                "reading_batch_too_early" -> Unit
                "invalid_anchor" -> { stuckAt = batch.end; pending = null }
                // The place moved (this device saved it, or another read on) or the lease lapsed: start again from here.
                else -> { writer = null; pending = null; from = accepted }
            }
        } catch (_: Throwable) {
            // Offline or the server's away: the same batch goes again next step.
        }
    }

    /**
     * The place is about to be saved, which ends this writer's lease on the old one: what's read so
     * far goes in first, if the server will take it yet.
     */
    suspend fun beforeSave() { if (writer != null && seen > accepted) step() }

    /** The place was saved: the writer starts again from what was accepted, so reading carries on counting. */
    suspend fun afterSave() {
        val old = writer ?: return
        writer = null; pending = null; from = accepted
        attempt { reports.stop(old.epoch) }
        step()
    }

    /** The book is closing: the last batch goes in and the writer is let go. */
    suspend fun close() {
        repeat(2) { step() }
        writer?.let { attempt { reports.stop(it.epoch) } }
        writer = null
        href = null
    }

    private suspend fun <T> attempt(block: suspend () -> T): T? = try {
        block()
    } catch (e: CancellationException) {
        throw e
    } catch (e: ApiException) {
        // A start at a section's very end has nothing left to read there.
        if (e.code == "invalid_anchor") finished = true
        null
    } catch (_: Throwable) {
        null
    }

    private companion object {
        /** The server takes at most 2,048 UTF-16 units a batch. */
        const val MAX_BATCH = 2_000
    }
}

internal fun operationUuid(): String {
    val hex = "0123456789abcdef"
    val r = kotlin.random.Random
    fun part(n: Int) = buildString { repeat(n) { append(hex[r.nextInt(16)]) } }
    return "${part(8)}-${part(4)}-4${part(3)}-${hex[8 + r.nextInt(4)]}${part(3)}-${part(12)}"
}
