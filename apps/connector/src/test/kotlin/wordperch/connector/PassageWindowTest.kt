package wordperch.connector

import java.nio.file.Files
import java.time.Instant
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class PassageWindowTest {
    private val quote = "Elin handed the blue atlas to Rowan."
    private fun now() = Instant.now().epochSecond

    private fun withChild(body: String, run: (PassageWindow) -> Unit) {
        val file = Files.createTempFile("local-review", ".sh")
        try {
            Files.writeString(file, "#!/bin/sh\nset -eu\n" + body)
            check(file.toFile().setExecutable(true, true))
            run(PassageWindow(file))
        } finally {
            Files.deleteIfExists(file)
        }
    }

    @Test fun onlyOneExactAnswerFromTheWindowBeforeExpiry() {
        val until = now() + 20
        val input = """{"account":2,"model":"Birch","passage":"$quote","expires":$until}"""
        // Fail if any request data was passed as command arguments instead of on stdin.
        withChild("""
            test "$#" = 0
            read -r data || :
            test "${'$'}data" = '$input'
            printf 'allow-once\n'
        """.trimIndent()) { window ->
            assertTrue(window.allowOnce(2, "Birch", quote, until))
            assertFalse(window.allowOnce(2, "Birch", quote, now() - 1))
        }
        for (reply in listOf(":", "echo allow", "echo allow-once; echo allow-once", "echo allow-once; exit 1")) {
            withChild("read -r data || :\n$reply") {
                assertFalse(it.allowOnce(2, "Birch", quote, until))
            }
        }
    }

    @Test fun launchFailureOrTimeoutCannotAuthorize() {
        assertFalse(PassageWindow(java.nio.file.Path.of("/no-such-directory/approval"))
            .allowOnce(2, "Birch", quote, now() + 10))
        withChild("read -r data || :\necho allow-once\nexec sleep 5") {
            assertFalse(it.allowOnce(2, "Birch", quote, now() + 2))
        }
    }
}
