@file:OptIn(ExperimentalModalities::class)

package wordperch.plugin.testing.provider

import kotlin.test.Test
import kotlin.test.assertTrue
import org.slf4j.LoggerFactory
import wordperch.plugin.api.ExperimentalModalities
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.SpeechRequest
import wordperch.plugin.api.SpeechResult
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult

/**
 * The suite fails the providers it should: one that logs a key, one whose subject skips a steered check without a
 * reason, one that sends before refusing, and a voice provider that sends a segment it can't read. A suite that passed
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

    private companion object {
        /** A synthetic key, never a real one. */
        const val KEY = "sk-synthetic-0000-leak"
    }
}
