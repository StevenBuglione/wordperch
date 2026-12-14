package wordperch.ui.screens

import kotlin.test.Test
import kotlin.test.assertEquals
import wordperch.ui.screens.setup.localModelProblem

/** Why the server's own model can't take work, in words (#169). */
class LocalModelStatusTest {
    @Test fun anUnreachableOllamaIsNamedPlainly() {
        assertEquals("Ollama isn't answering on your server. Start it, then refresh.", localModelProblem("local_provider_unreachable"))
        assertEquals("Ollama is running, but it doesn't have the pinned model.", localModelProblem("local_provider_model_missing"))
        assertEquals("Your server's AI model isn't ready.", localModelProblem(null))
        assertEquals("Your server's AI model isn't ready: this reader may no longer use the model", localModelProblem("provider_grant_required"))
    }
}
