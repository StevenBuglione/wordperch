package wordperch.server.providers

import java.security.MessageDigest
import kotlinx.serialization.json.Json
import wordperch.intelligence.sandbox.ImageRecipe
import wordperch.plugin.api.HarnessRecipe

/**
 * The image recipe core builds from a provider's [HarnessRecipe] (#177). The revision is a digest of the whole
 * recipe, so any change to it, such as a new egress host or limit, gives a new image tag. A recipe that publishes
 * only a signature is refused until signature checks exist: every image is checked against a SHA-256.
 */
fun HarnessRecipe.imageRecipe(): ImageRecipe {
    val published = sha256 ?: throw IllegalArgumentException("$program publishes only a signature, which WordPerch cannot check yet")
    val recipe = Json.encodeToString(HarnessRecipe.serializer(), this).encodeToByteArray()
    val revision = MessageDigest.getInstance("SHA-256").digest(recipe).joinToString("") { "%02x".format(it) }.take(12)
    return ImageRecipe(program, version, published, revision, baseImage)
}
