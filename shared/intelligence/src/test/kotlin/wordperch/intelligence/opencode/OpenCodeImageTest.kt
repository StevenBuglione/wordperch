package wordperch.intelligence.opencode

import java.io.ByteArrayOutputStream
import java.nio.file.Files
import java.util.zip.GZIPOutputStream
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.intelligence.claude.ClaudeImage
import wordperch.intelligence.sandbox.SandboxRefused
import wordperch.intelligence.sandbox.Tar
import wordperch.intelligence.sandbox.TarEntry

/** OpenCode's release archive, its image and its locked settings (#157), with synthetic files only. */
class OpenCodeImageTest {
    private fun gzip(bytes: ByteArray) = ByteArrayOutputStream().also { out -> GZIPOutputStream(out).use { it.write(bytes) } }.toByteArray()
    private val program = "\u007fELF synthetic OpenCode".encodeToByteArray()
    private val model = "meta/muse-ember-1.1:free"
    private val relay = "http://10.89.0.2:8080/api/v1"

    @Test fun theArchivesOneProgramGoesInUnchanged() {
        assertContentEquals(program, OpenCodeImage.unpack(gzip(Tar.write(listOf(TarEntry("opencode", program, 0x1ed))))))
    }

    @Test fun anythingElseInTheArchiveIsRefused() {
        val two = gzip(Tar.write(listOf(TarEntry("opencode", program, 0x1ed), TarEntry("opencode-extra", program, 0x1ed))))
        val other = gzip(Tar.write(listOf(TarEntry("install.sh", program, 0x1ed))))
        for (archive in listOf(two, other, program)) assertFailsWith<SandboxRefused> { OpenCodeImage.unpack(archive) }
    }

    @Test fun theImageHoldsTheProgramItsCLibraryAndTheTrustStore() {
        val glibc = Files.createTempDirectory("glibc")
        for (name in ClaudeImage.LIBRARIES + "ld-linux-x86-64.so.2") Files.writeString(glibc.resolve(name), "synthetic $name")
        val trust = Files.createTempFile("trust", ".crt").also { Files.writeString(it, "synthetic") }
        val layout = OpenCodeImage.layout(glibc, trust)(program)
        val paths = layout.files.map { it.path }.toSet()
        assertTrue(OpenCodeImage.BINARY.removePrefix("/") in paths && "lib64/ld-linux-x86-64.so.2" in paths)
        assertTrue("etc/ssl/certs/ca-certificates.crt" in paths)
        assertEquals(listOf(OpenCodeImage.BINARY), layout.entrypoint)
        assertEquals(OpenCodeImage.sha256(program), layout.labels[OpenCodeImage.LABEL])
        glibc.toFile().deleteRecursively(); Files.delete(trust)
    }

    @Test fun theSettingsDenyEveryToolAndPinTheOneModelBehindTheRelay() {
        val config = OpenCodeConfig.config(model, relay)
        assertEquals("wordperch/$model", config["model"]!!.jsonPrimitive.content)
        assertEquals("""[{"action":"*","resource":"*","effect":"deny"}]""", config["permissions"].toString())
        val provider = config["providers"]!!.jsonObject.keys.single()
        assertEquals("wordperch", provider)
        val settings = config["providers"]!!.jsonObject[provider]!!.jsonObject["settings"]!!.jsonObject
        assertEquals(OpenCodeConfig.PLACEHOLDER, settings["apiKey"]!!.jsonPrimitive.content)
        assertEquals(relay, settings["baseURL"]!!.jsonPrimitive.content)
        assertEquals(listOf(model), config["providers"]!!.jsonObject[provider]!!.jsonObject["models"]!!.jsonObject.keys.toList())
        val denied = config["policies"]!!.jsonArray.map { it.jsonObject }.filter { it["effect"]!!.jsonPrimitive.content == "deny" }
            .map { it["action"]!!.jsonPrimitive.content }
        assertTrue(listOf("tool.use", "mcp.use", "skill.use", "plugin.use", "websearch.use").all { it in denied })
        assertEquals("disable", config["update"]!!.jsonPrimitive.content)
        // The relay is reached only at an internal address; nothing else is accepted as the base.
        for (bad in listOf("https://openrouter.ai/api/v1", "http://relay:8080/api/v1", "http://10.89.0.2:9090/api/v1"))
            assertFailsWith<IllegalArgumentException> { OpenCodeConfig.config(model, bad) }
        assertFailsWith<IllegalArgumentException> { OpenCodeConfig.config("not a model", relay) }
        val env = OpenCodeConfig.environment(model, relay)
        assertTrue(env.keys.none { "KEY" in it || "TOKEN" in it }, "no key in OpenCode's environment")
        assertEquals("1", env["OPENCODE_DISABLE_AUTOUPDATE"])
    }
}
