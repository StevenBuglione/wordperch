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

    /** One section's reporting: what is on screen there, and what its writer has had accepted. */
    private class Section(val href: String, var from: Int, var seen: Int) {
        var writer: ReadingWriter? = null
        var sequence = 0
        var accepted = from
        var pending: Batch? = null
        /** An end the server refused as no text (whitespace only); nothing is sent until reading passes it. */
        var stuckAt = -1
        /** The section reached its end, or can't be reported; nothing more is sent for it. */
        var finished = false
        /** Steps a section the reader left has tried to send its last batch; it gives up after [LEAVING_TRIES]. */
        var tries = 0
        val unsent get() = !finished && seen > accepted && seen > stuckAt
    }

    private var current: Section? = null
    /**
     * The section the reader left, until what was read there is in. Its last batch, the end of the chapter,
     * goes before the next section starts, since the server keeps one writer per reader.
     */
    private var leaving: Section? = null

    /** Text from [start] to [end] of section [href] is on screen now. */
    fun seen(href: String, start: Int, end: Int) {
        if (end <= start) return
        val now = current
        if (href != now?.href) {
            val left = leaving
            when {
                // Back in the section still being sent: it carries on as before.
                left != null && left.href == href -> { current = left; leaving = null; left.seen = maxOf(left.seen, end); left.tries = 0; return }
                // A section with a writer keeps what was read there until its last batch is in. (A section only
                // starts once the one before is let go, so there is never a second one waiting.) A section passed
                // through before its writer started had nothing sent, and nothing to finish.
                now != null && now.writer != null && left == null -> leaving = now
            }
            current = Section(href, start, end)
            return
        }
        if (now.writer == null && start < now.from && start >= now.accepted) now.from = start
        now.seen = maxOf(now.seen, end)
    }

    /** One step of reporting; call it every couple of seconds while the book is open. */
    suspend fun step() {
        leaving?.let { old ->
            val w = old.writer
            if (w != null && old.unsent && old.tries < LEAVING_TRIES) {
                old.tries++
                send(old, w)
                if (old.unsent && old.writer != null && old.tries < LEAVING_TRIES) return
            }
            leaving = null
            old.writer?.let { attempt(old) { reports.stop(it.epoch) } }
        }
        val section = current ?: return
        if (section.finished) return
        val w = section.writer ?: run {
            val started = attempt(section) { reports.start(section.href, section.from) } ?: return
            section.writer = started; section.sequence = 0; section.accepted = started.offset; section.pending = null
            return
        }
        if (!section.unsent) return
        send(section, w)
    }

    /** Sends the next batch of [section]; a failure waits for the next step. */
    private suspend fun send(section: Section, w: ReadingWriter) {
        val batch = section.pending ?: Batch(section.sequence + 1, minOf(section.seen, section.accepted + MAX_BATCH), newId()).also { section.pending = it }
        try {
            val ack = reports.send(w.epoch, batch.sequence, batch.end, batch.id)
            section.sequence = ack.sequence; section.accepted = ack.end; section.pending = null
        } catch (e: CancellationException) {
            throw e
        } catch (e: ApiException) {
            when (e.code) {
                "reading_batch_too_early" -> Unit
                "invalid_anchor" -> { section.stuckAt = batch.end; section.pending = null }
                // The place moved (this device saved it, or another read on) or the lease lapsed: start again from here.
                else -> { section.writer = null; section.pending = null; section.from = section.accepted }
            }
        } catch (_: Throwable) {
            // Offline or the server's away: the same batch goes again next step.
        }
    }

    /**
     * The place is about to be saved, which ends this writer's lease on the old one: what's read so
     * far goes in first, if the server will take it yet.
     */
    suspend fun beforeSave() { if (leaving != null || current?.let { it.writer != null && it.unsent } == true) step() }

    /** The place was saved: the writer starts again from what was accepted, so reading carries on counting. */
    suspend fun afterSave() {
        val section = current ?: return
        val old = section.writer ?: return
        section.writer = null; section.pending = null; section.from = section.accepted
        attempt(section) { reports.stop(old.epoch) }
        step()
    }

    /**
     * Whether everything read of [href] is in, for completing it: sends what's left, a step at a time, as fast as
     * the server takes it. False while some of it is still waiting.
     */
    suspend fun flush(href: String): Boolean {
        step()
        val left = leaving
        if (left != null && left.href == href) return !left.unsent
        val section = current?.takeIf { it.href == href } ?: return left?.href != href
        return section.writer != null && !section.unsent || section.finished
    }

    /** The book is closing: the last batches go in and the writers are let go. */
    suspend fun close() {
        repeat(3) { step() }
        leaving?.let { old -> old.writer?.let { attempt(old) { reports.stop(it.epoch) } } }
        leaving = null
        current?.writer?.let { w -> current?.let { attempt(it) { reports.stop(w.epoch) } } }
        current = null
    }

    private suspend fun <T> attempt(section: Section, block: suspend () -> T): T? = try {
        block()
    } catch (e: CancellationException) {
        throw e
    } catch (e: ApiException) {
        // A start at a section's very end has nothing left to read there.
        if (e.code == "invalid_anchor") section.finished = true
        null
    } catch (_: Throwable) {
        null
    }

    private companion object {
        /** The server takes at most 2,048 UTF-16 units a batch. */
        const val MAX_BATCH = 2_000
        /** About half a minute of steps for a left section's last batch, then it's let go so the next can start. */
        const val LEAVING_TRIES = 12
    }
}

internal fun operationUuid(): String {
    val hex = "0123456789abcdef"
    val r = kotlin.random.Random
    fun part(n: Int) = buildString { repeat(n) { append(hex[r.nextInt(16)]) } }
    return "${part(8)}-${part(4)}-4${part(3)}-${hex[8 + r.nextInt(4)]}${part(3)}-${part(12)}"
}
