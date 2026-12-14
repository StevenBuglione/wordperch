package __package__

import kotlinx.coroutines.runBlocking
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.testing.provider.ProviderContract
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse

/**
 * __label__ passes the AI provider contract against the stand-in model. Every provider runs this suite unchanged, and
 * drives each check that steers its stand-in: a subject that leaves one out fails until it drives it or says why not.
 */
class __Name__ContractTest : ProviderContract() {
    override fun subject() = object : Subject {
        val model = StandInModel()
        override val provider = __Name__Provider(model)
        override val passage = "Mara left the old iron key with Jory beside the river. Then she walked home."
        override val goodCode: String? = null
        override val refusedCode: String? = null
        override fun stallNextRun() = model.stallNext()
        override val sent get() = model.calls.get()
        override fun ungroundNextAnswer() = model.ungroundNext()
        override fun limitUpstream() { model.offline = true }
        override fun interruptNextAnswer() = model.dropNext()
    }
}

/** What the contract can't see from outside: how this provider reports its model failing. */
class __Name__FailureTest {
    private val passage = "Mara left the old iron key with Jory beside the river. Then she walked home."

    @Test fun anUnreachableModelIsUnavailableAndRepeatsNoPassage() {
        val model = StandInModel().apply { offline = true }
        val failure = assertFailsWith<ProviderFailure> { runBlocking { __Name__Provider(model).run(TaskRequest("reader-a", "explain", listOf(passage))) } }
        assertEquals(ProviderProblem.UNAVAILABLE, failure.problem)
        assertFalse(passage in failure.toString())
    }

    @Test fun anUngroundedReplyIsRefused() {
        val invented = object : __Name__Model {
            override val name = "invents-1"
            override suspend fun ready() = true
            override suspend fun complete(instructions: String, passage: String) = """{"meaning":"Something","evidence":"words that are not there"}"""
        }
        val failure = assertFailsWith<ProviderFailure> { runBlocking { __Name__Provider(invented).run(TaskRequest("reader-a", "explain", listOf(passage))) } }
        assertEquals(ProviderProblem.FAILED, failure.problem)
    }
}
