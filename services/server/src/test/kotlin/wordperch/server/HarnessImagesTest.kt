package wordperch.server

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue
import wordperch.intelligence.claude.AnthropicBuilds
import wordperch.server.providers.ClaudeProvider
import wordperch.server.providers.imageRecipe

class HarnessImagesTest {
    private val claude = ClaudeProvider.DECLARATION.recipe!!

    @Test fun claudesRecipeBecomesAnImageRecipeWithItsPublishedDigest() {
        val image = claude.imageRecipe()
        val (version, sha256) = AnthropicBuilds.linuxX64.entries.last().toPair()
        assertEquals(listOf("claude", version, sha256), listOf(image.program, image.version, image.sha256))
        assertTrue(image.tag.startsWith("localhost/wordperch-claude:$version-"))
        assertEquals(image, claude.imageRecipe(), "the revision is stable")
    }

    @Test fun anyChangeToTheRecipeGivesANewRevision() {
        assertNotEquals(claude.imageRecipe().revision, claude.copy(egress = claude.egress + "example.com").imageRecipe().revision)
        assertNotEquals(claude.imageRecipe().revision, claude.copy(memoryMiB = 512).imageRecipe().revision)
    }

    @Test fun aSignatureOnlyRecipeIsRefused() {
        assertFailsWith<IllegalArgumentException> { claude.copy(sha256 = null, signature = "https://example.com/sig").imageRecipe() }
    }
}
