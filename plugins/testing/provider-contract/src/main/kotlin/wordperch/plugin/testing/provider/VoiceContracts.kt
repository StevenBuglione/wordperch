package wordperch.plugin.testing.provider

import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import wordperch.plugin.api.ActionCapability
import wordperch.plugin.api.ActionGate
import wordperch.plugin.api.ExperimentalModalities
import wordperch.plugin.api.Modality
import wordperch.plugin.api.ProviderDeclaration
import wordperch.plugin.api.ReaderChoice
import wordperch.plugin.api.RealtimeVoiceProvider
import wordperch.plugin.api.TaskCapability
import wordperch.plugin.api.Usage
import wordperch.plugin.api.VoiceEvent
import wordperch.plugin.api.VoiceRequest
import wordperch.plugin.api.VoiceSession

/** Every event a conversation delivered, in order, with a way to wait for the one a check needs. */
@ExperimentalModalities
class Heard {
    private val events = CopyOnWriteArrayList<VoiceEvent>()
    val all: List<VoiceEvent> get() = events.toList()
    val size get() = events.size

    fun add(event: VoiceEvent) { events += event }

    /** Waits until an event after [from] matches [what], and returns the events from [from] on. */
    suspend fun await(from: Int = 0, what: (VoiceEvent) -> Boolean): List<VoiceEvent> = withTimeout(10_000) {
        while (events.drop(from).none(what)) delay(10)
        events.drop(from)
    }

    /** The events from [from] on, once nothing new has arrived for [quiet] milliseconds. */
    suspend fun settle(from: Int = 0, quiet: Long = 300): List<VoiceEvent> {
        var seen = -1
        while (seen != events.size) {
            seen = events.size
            delay(quiet)
        }
        return events.drop(from)
    }
}

/**
 * What a live voice provider passes (#170, #202), on top of every modality's checks: the conversation task, live, voice
 * both ways; the reader's finished turn heard whole and answered in words and sound; an unfinished turn never answered;
 * a typed line answered like speech; each turn named once; no action proposed when none is offered; and an end that
 * closes the upstream once, after which nothing arrives. Actions have their own contract, [ActionContract].
 */
@ExperimentalModalities
abstract class RealtimeVoiceContract : ModalityContract<RealtimeVoiceProvider>() {
    interface Subject : ModalityContract.Subject<RealtimeVoiceProvider> {
        /** A synthetic passage to talk about. */
        val passage: String
        /** Synthetic speech the stand-in hears as [words]; with [finished] false the reader stops before pausing. */
        fun speech(words: String, finished: Boolean = true): ByteArray
        /** How many conversations are open at the stand-in now. */
        val live: Int
    }

    abstract override fun subject(): Subject
    override val task = TaskCapability.CONVERSATION

    private val ModalityContract.Subject<RealtimeVoiceProvider>.own get() = this as Subject
    private fun ModalityContract.Subject<RealtimeVoiceProvider>.request(reader: String, language: String = "en",
        model: String? = null, actions: List<String> = emptyList(), maxCost: Long? = null) =
        VoiceRequest(reader, own.passage, ReaderChoice(Modality.VOICE, "talk"), language, model, actions, maxCost)

    private suspend fun ModalityContract.Subject<RealtimeVoiceProvider>.talk(reader: String, maxCost: Long? = null,
        conversation: suspend (VoiceSession, Heard) -> Unit): Usage {
        val heard = Heard()
        val session = provider.open(request(reader, maxCost = maxCost), heard::add)
        val usage = try {
            conversation(session, heard)
            session.end()
        } catch (failed: Throwable) {
            runCatching { session.end() }
            throw failed
        }
        saw(heard.all.flatMap(::texts))
        saw(usage.model, usage.reference, usage.destinations)
        return usage
    }

    override suspend fun ModalityContract.Subject<RealtimeVoiceProvider>.supported(reader: String, maxCost: Long?) =
        talk(reader, maxCost) { session, heard ->
            session.audio(own.speech(WORDS))
            heard.await { it is VoiceEvent.Answer && it.final }
        }

    override fun ModalityContract.Subject<RealtimeVoiceProvider>.unsupported(reader: String): Map<String, suspend () -> Unit> = mapOf(
        "a language it doesn't speak" to { provider.open(request(reader, language = "zz")) {} },
        "a model it doesn't serve" to { provider.open(request(reader, model = "unknown/model-0")) {} },
        "an action it doesn't declare" to { provider.open(request(reader, actions = listOf("summon"))) {} },
    )

    override fun ModalityContract.Subject<RealtimeVoiceProvider>.privateText() = listOf(own.passage, WORDS)

    @Test fun aFinishedTurnIsHeardWholeThenAnsweredInWordsAndSound(): Unit = (open() as Subject).run {
        connect("reader-a")
        runBlocking {
            talk("reader-a") { session, heard ->
                session.audio(speech(WORDS))
                val events = heard.await { it is VoiceEvent.Answer && it.final }
                val turn = events.filterIsInstance<VoiceEvent.Heard>()
                val whole = turn.single { it.final }
                assertEquals(WORDS, whole.text.trim(), "the final piece carries the whole line")
                assertTrue(turn.all { it.turn == whole.turn }, "a turn's pieces share its name")
                assertTrue(events.indexOf(whole) < events.indexOfFirst { it is VoiceEvent.Answer && it.final }, "heard before answered")
                assertTrue(events.filterIsInstance<VoiceEvent.Answer>().single { it.final }.text.isNotBlank())
                val audio = events.filterIsInstance<VoiceEvent.Audio>()
                assertTrue(audio.isNotEmpty() && audio.all { it.pcm.isNotEmpty() && it.pcm.size % 2 == 0 }, "whole 16-bit samples")
                assertTrue(heard.settle().none { it is VoiceEvent.Proposed }, "no action when none is offered")
            }
        }
    }

    @Test fun anUnfinishedTurnIsNeverAnswered(): Unit = (open() as Subject).run {
        connect("reader-a")
        runBlocking {
            talk("reader-a") { session, heard ->
                session.audio(speech(WORDS, finished = false))
                val events = heard.settle()
                assertTrue(events.none { it is VoiceEvent.Heard && it.final || it is VoiceEvent.Answer || it is VoiceEvent.Proposed },
                    "a turn the reader hasn't finished gets no answer")
            }
        }
    }

    @Test fun aTypedLineIsAnsweredLikeSpeechAndEachTurnHasItsOwnName(): Unit = (open() as Subject).run {
        connect("reader-a")
        runBlocking {
            talk("reader-a") { session, heard ->
                session.text(WORDS)
                heard.await { it is VoiceEvent.Answer && it.final }
                val first = heard.size
                session.audio(speech(WORDS))
                heard.await(first) { it is VoiceEvent.Answer && it.final }
                val turns = heard.all.filterIsInstance<VoiceEvent.Heard>().filter { it.final }.map { it.turn }
                assertEquals(2, turns.size)
                assertEquals(2, turns.toSet().size, "each turn has its own name")
                for (turn in turns) assertTrue(TURN.matches(turn), "a turn's name is short and carries no text")
            }
        }
    }

    @Test fun endingClosesTheUpstreamOnceAndNothingArrivesAfter(): Unit = (open() as Subject).run {
        connect("reader-a")
        runBlocking {
            val heard = Heard()
            val session = provider.open(request("reader-a"), heard::add)
            assertEquals(1, live, "one conversation is open")
            session.audio(speech(WORDS))
            heard.await { it is VoiceEvent.Answer && it.final }
            session.end()
            session.end()
            val ended = heard.await { it is VoiceEvent.Ended }
            assertEquals(1, ended.count { it is VoiceEvent.Ended }, "ended once")
            assertEquals(null, (ended.last() as VoiceEvent.Ended).problem, "an end the reader asked for is no failure")
            val after = heard.size
            session.audio(speech(WORDS))
            assertEquals(after, heard.settle().size, "nothing arrives after the end")
            assertTrue(heard.all.last() is VoiceEvent.Ended, "the end is last")
            assertEquals(0, live, "the upstream is closed")
            saw(heard.all.flatMap(::texts))
        }
    }

    companion object {
        /** What the synthetic reader says: a question about the passage. */
        const val WORDS = "Why did Mara leave the key with Jory?"
        val TURN = Regex("[A-Za-z0-9._:-]{1,64}")

        fun texts(event: VoiceEvent) = when (event) {
            is VoiceEvent.Heard -> listOf(event.text, event.turn)
            is VoiceEvent.Answer -> listOf(event.text)
            is VoiceEvent.Proposed -> listOf(event.action.action, event.action.turn)
            else -> emptyList()
        }
    }
}

/**
 * What a provider that proposes reader actions passes (#202), whatever carries its conversation: every action declared,
 * known and on its task; a finished turn that asks for one proposes it once, for that turn; an unfinished, declined or
 * unrelated turn proposes nothing; an action core didn't offer is never proposed; and every proposal passes core's own
 * [ActionGate]. Core, not the provider, then takes the action where the reader is.
 */
abstract class ActionContract {
    /** One conversation in which the subject plays the reader. */
    interface Turns {
        /** Plays one turn saying [words], finished or cut short, and returns everything that came back for it. */
        suspend fun say(words: String, finished: Boolean = true): List<Any>
        suspend fun end()
    }

    interface Subject : AutoCloseable {
        val declaration: ProviderDeclaration
        /** Opens a conversation for [reader] in which core offers [offered]. */
        suspend fun turns(reader: String, offered: List<String>): Turns
        /** Synthetic words that ask for [action], such as "Bookmark this page." */
        fun asking(action: String): String
        /** Synthetic words that name [action] without asking for it, such as "Don't bookmark this." */
        fun declining(action: String): String
        /** A synthetic passage the conversations are about. No proposal may carry it. */
        val passage: String
        val secrets: List<String> get() = emptyList()
        override fun close() {}
    }

    abstract fun subject(): Subject

    private val opened = mutableListOf<Subject>()
    private val watch = SecretWatch()
    private fun open() = subject().also { opened += it }

    @AfterTest fun closeSubjects() {
        try {
            watch.check(opened.flatMap { it.secrets })
        } finally {
            watch.close()
            opened.forEach { it.close() }
        }
    }

    private val Subject.actions get() = declaration.actions.map(ActionCapability::action)

    /** A finished turn's proposals, each checked against core's gate. */
    @OptIn(ExperimentalModalities::class)
    private fun proposals(events: List<Any>, gate: ActionGate): List<wordperch.plugin.api.ProposedAction> {
        val proposed = mutableListOf<wordperch.plugin.api.ProposedAction>()
        for (event in events) when (event) {
            is VoiceEvent.Heard -> gate.heard(event.turn, event.final)
            is VoiceEvent.Proposed -> {
                watch.saw(event.action.action, event.action.turn)
                assertTrue(gate.admit(event.action), "core's gate admits ${event.action}: offered, for a finished turn, once")
                proposed += event.action
            }
        }
        return proposed
    }

    @OptIn(ExperimentalModalities::class)
    private fun finalTurn(events: List<Any>) = events.filterIsInstance<VoiceEvent.Heard>().last { it.final }.turn

    @Test fun everyActionIsKnownAndDeclaredOnItsTask(): Unit = open().run {
        assertTrue(declaration.actions.isNotEmpty(), "a provider under this contract declares actions")
        assertEquals(emptyList(), declaration.problems())
        for (action in declaration.actions) assertTrue(action.task in ActionCapability.ACTIONS.getValue(action.action))
    }

    @Test fun aFinishedTurnThatAsksProposesItsActionOnceForThatTurn(): Unit = open().run {
        runBlocking {
            for (action in actions) {
                val turns = turns("reader-a", actions)
                val gate = ActionGate(declaration, actions)
                val events = turns.say(asking(action))
                val proposed = proposals(events, gate)
                assertEquals(listOf(action), proposed.map { it.action }, "one proposal for '${asking(action)}'")
                assertEquals(finalTurn(events), proposed.single().turn, "it names the turn that asked")
                assertFalse(passage in proposed.single().turn, "a proposal carries no text")
                // The same request again is a new turn, and a new proposal for it.
                val again = turns.say(asking(action))
                assertEquals(listOf(finalTurn(again)), proposals(again, gate).map { it.turn })
                turns.end()
            }
        }
    }

    @Test fun anUnfinishedDeclinedOrUnrelatedTurnProposesNothing(): Unit = open().run {
        runBlocking {
            for (action in actions) {
                val turns = turns("reader-a", actions)
                val gate = ActionGate(declaration, actions)
                for ((words, finished) in listOf(asking(action) to false, declining(action) to true, "What happens next?" to true)) {
                    assertEquals(emptyList(), proposals(turns.say(words, finished), gate), "'$words', finished=$finished")
                }
                turns.end()
            }
        }
    }

    @Test fun anActionCoreDidNotOfferIsNeverProposed(): Unit = open().run {
        runBlocking {
            for (action in actions) {
                val others = actions - action
                val turns = turns("reader-a", others)
                val gate = ActionGate(declaration, others)
                assertEquals(emptyList(), proposals(turns.say(asking(action)), gate).filter { it.action == action }, action)
                turns.end()
            }
        }
    }
}

/**
 * [ActionContract.Turns] over any live voice provider: each turn is spoken with [speech] and lasts until the voice's
 * whole answer, or, cut short, until nothing more arrives.
 */
@ExperimentalModalities
class VoiceTurns private constructor(private val session: VoiceSession, private val heard: Heard,
    private val speech: (String, Boolean) -> ByteArray) : ActionContract.Turns {
    override suspend fun say(words: String, finished: Boolean): List<Any> {
        val from = heard.size
        session.audio(speech(words, finished))
        return if (finished) heard.await(from) { it is VoiceEvent.Answer && it.final } else heard.settle(from)
    }

    override suspend fun end() {
        session.end()
    }

    companion object {
        suspend fun open(provider: RealtimeVoiceProvider, reader: String, passage: String, offered: List<String>,
            speech: (String, Boolean) -> ByteArray): VoiceTurns {
            val heard = Heard()
            val session = provider.open(VoiceRequest(reader, passage, ReaderChoice(Modality.VOICE, "talk"), actions = offered), heard::add)
            return VoiceTurns(session, heard, speech)
        }
    }
}
