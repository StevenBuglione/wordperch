@file:OptIn(ExperimentalModalities::class)

package wordperch.plugin.testing.provider

import kotlin.test.Test
import kotlin.test.assertTrue
import org.slf4j.LoggerFactory
import wordperch.plugin.api.ExperimentalModalities
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.ModelInfo
import wordperch.plugin.api.ProposedAction
import wordperch.plugin.api.RealtimeVoiceProvider
import wordperch.plugin.api.VoiceEvent
import wordperch.plugin.api.VoiceRequest
import wordperch.plugin.api.VoiceSession
import wordperch.plugin.api.SpeechRequest
import wordperch.plugin.api.SpeechResult
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult

/**
 * The suite fails the providers it should: one that logs a key, one whose subject skips a steered check without a
 * reason, one that sends before refusing, a voice provider that sends a segment it can't read, one that lists a model it
 * doesn't serve, a live voice that answers a turn the reader hasn't finished, and actions proposed for a piece of a
 * turn, twice for one turn, or when core didn't offer them. A suite that passed
 * these would let the same mistakes into a real provider.
 */
class TheSuiteCatchesTest {
    /** Runs one check of [contract] and its cleanup, and expects one of them to fail. */
    private fun <C : Any> fails(contract: C, cleanup: C.() -> Unit, check: C.() -> Unit) {
        val first = runCatching { contract.check() }.exceptionOrNull()
        val second = runCatching { contract.cleanup() }.exceptionOrNull()
        assertTrue((first ?: second) is AssertionError, "the check should fail, but ${first ?: second ?: "nothing"} was thrown")
    }

    private fun contract(subject: () -> ProviderContract.Subject) = object : ProviderContract() {
        override fun subject() = subject()
    }

    /** The fake's subject, steering everything, around [provider]. */
    private fun subject(fake: FakeProvider, provider: IntelligenceProvider = fake, secret: String? = null) = object : ProviderContract.Subject {
        override val provider = provider
        override val passage = FakeProvider.PASSAGE
        override val goodCode = FakeProvider.GOOD_CODE
        override val refusedCode = FakeProvider.REFUSED_CODE
        override fun stallNextRun() = fake.stallNextRun()
        override val sent get() = fake.ran.size
        override fun ungroundNextAnswer() = fake.ungroundNextAnswer()
        override fun limitUpstream() { fake.limited = true }
        override fun interruptNextAnswer() = fake.interruptNextAnswer()
        override fun revoke(reader: String) = fake.revoke(reader)
        override val secrets = listOfNotNull(secret)
    }

    @Test fun aKeyInALogFails() {
        val fake = FakeProvider()
        val leaky = object : IntelligenceProvider by fake {
            override suspend fun run(request: TaskRequest): TaskResult =
                fake.run(request).also { LoggerFactory.getLogger("leaky").info("ran with key {}", KEY) }
        }
        fails(contract { subject(fake, leaky, KEY) }, { closeSubjects() }) { anExplanationCitesThePassage() }
    }

    @Test fun aSteeredCheckSkippedWithoutAReasonFails() {
        val fake = FakeProvider()
        val quiet = object : ProviderContract.Subject {
            override val provider = fake
            override val passage = FakeProvider.PASSAGE
            override val goodCode = FakeProvider.GOOD_CODE
            override val refusedCode = FakeProvider.REFUSED_CODE
            override fun stallNextRun() = fake.stallNextRun()
            override val waived = mapOf(ProviderContract.Steer.COUNT to "why")
        }
        fails(contract { quiet }, { closeSubjects() }) { everySteeredCheckIsDrivenOrWaived() }
    }

    @Test fun sendingBeforeRefusingAnotherModelFails() {
        val fake = FakeProvider()
        val eager = object : IntelligenceProvider by fake {
            override suspend fun run(request: TaskRequest): TaskResult {
                fake.ran += request.reader
                return fake.run(request)
            }
        }
        fails(contract { subject(fake, eager) }, { closeSubjects() }) { aModelTheProviderDoesNotServeIsRefusedBeforeAnythingRuns() }
    }

    @Test fun aVoiceThatSendsWhatItCannotReadFails() {
        val speech = StandInSpeech()
        var sent = 0
        val eager = object : wordperch.plugin.api.SpeechProvider by speech {
            override suspend fun speak(request: SpeechRequest): SpeechResult {
                sent++
                return speech.speak(request)
            }
        }
        val contract = object : SpeechContract() {
            override fun subject() = object : Subject {
                override val provider = eager
                override val text = "Mara left the old iron key with Jory."
                override val sent get() = sent
                override fun stallNext() = speech.stallNext()
            }
        }
        fails(contract, { closeSubjects() }) { whatTheProviderDoesNotSupportIsRefusedBeforeAnythingIsSent() }
    }

    @Test fun listingAModelItDoesNotServeFails() {
        val fake = FakeProvider()
        val boastful = object : IntelligenceProvider by fake {
            override suspend fun models(reader: String) = fake.models(reader) + ModelInfo("fake-huge", "Fake huge")
        }
        fails(contract { subject(fake, boastful) }, { closeSubjects() }) { theModelsItListsAreOnesItServes() }
    }

    /** A live voice whose upstream answers every piece of what it hears, as if each were a whole turn. */
    private class Hasty(private val voice: StandInRealtimeVoice) : RealtimeVoiceProvider by voice {
        override suspend fun open(request: VoiceRequest, events: (VoiceEvent) -> Unit): VoiceSession {
            val session = voice.open(request, events)
            return object : VoiceSession by session {
                override suspend fun audio(pcm: ByteArray) {
                    session.audio(pcm)
                    val pause = SyntheticSpeech.of("", finished = true)
                    session.audio(pause)
                }
            }
        }
    }

    @Test fun answeringAnUnfinishedTurnFails() {
        val voice = StandInRealtimeVoice()
        val contract = object : RealtimeVoiceContract() {
            override fun subject() = object : Subject {
                override val provider = Hasty(voice)
                override val passage = "Mara left the old iron key with Jory beside the river."
                override fun speech(words: String, finished: Boolean) = SyntheticSpeech.of(words, finished)
                override val live get() = voice.open
                override val sent get() = voice.sent
                override fun stallNext() = voice.stallNext()
            }
        }
        fails(contract, { closeSubjects() }) { anUnfinishedTurnIsNeverAnswered() }
    }

    /** The action contract around [provider], a changed stand-in with the bookmark action. */
    private fun actions(provider: RealtimeVoiceProvider) = object : ActionContract() {
        override fun subject() = object : Subject {
            override val declaration = provider.declaration
            override val passage = "Mara left the old iron key with Jory beside the river."
            override suspend fun turns(reader: String, offered: List<String>) =
                VoiceTurns.open(provider, reader, passage, offered) { words, finished -> SyntheticSpeech.of(words, finished) }
            override fun asking(action: String) = "Please $action this page."
            override fun declining(action: String) = "Don't $action this yet."
        }
    }

    /** A stand-in whose sessions add [extra] proposals after each event it delivers. */
    private class Overeager(private val voice: StandInVoiceActions, private val extra: (VoiceEvent) -> List<ProposedAction>) :
        RealtimeVoiceProvider by voice {
        override suspend fun open(request: VoiceRequest, events: (VoiceEvent) -> Unit): VoiceSession =
            voice.open(request) { event ->
                events(event)
                extra(event).forEach { events(VoiceEvent.Proposed(it)) }
            }
    }

    @Test fun proposingForAPieceOfATurnFails() {
        val provider = Overeager(StandInVoiceActions()) { event ->
            if (event is VoiceEvent.Heard && !event.final) listOf(ProposedAction("bookmark", event.turn)) else emptyList()
        }
        fails(actions(provider), { closeSubjects() }) { anUnfinishedDeclinedOrUnrelatedTurnProposesNothing() }
    }

    @Test fun proposingTwiceForOneTurnFails() {
        val provider = Overeager(StandInVoiceActions()) { event ->
            if (event is VoiceEvent.Proposed) listOf(event.action) else emptyList()
        }
        fails(actions(provider), { closeSubjects() }) { aFinishedTurnThatAsksProposesItsActionOnceForThatTurn() }
    }

    @Test fun proposingAnActionCoreDidNotOfferFails() {
        val voice = StandInVoiceActions()
        val ignoring = object : RealtimeVoiceProvider by voice {
            override suspend fun open(request: VoiceRequest, events: (VoiceEvent) -> Unit): VoiceSession =
                voice.open(VoiceRequest(request.reader, request.passage, request.choice, actions = listOf("bookmark")), events)
        }
        fails(actions(ignoring), { closeSubjects() }) { anActionCoreDidNotOfferIsNeverProposed() }
    }

    private companion object {
        /** A synthetic key, never a real one. */
        const val KEY = "sk-synthetic-0000-leak"
    }
}
