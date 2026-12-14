package wordperch.plugin.host

import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.Passage
import java.nio.file.Files
import java.nio.file.Path
import kotlin.io.path.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.seconds

/**
 * The plugin kit's samples (#110), each scaffolded by tools/plugin-kit/new, install and start on the real host the way
 * an owner installs a JAR: the owner sees the permissions first, and only an approved plugin runs.
 */
class PluginKitSamplesTest {
    @get:Rule val temp = TemporaryFolder()
    private lateinit var host: PluginHost

    private fun jar(name: String): ByteArray =
        Files.readAllBytes(Path(requireNotNull(System.getProperty("fixture.$name")) { "Run through Gradle." }))

    @Before fun setUp() {
        host = PluginHost(temp.newFolder("plugins").toPath(), InMemoryPluginStateStore(), PluginHost.Options(drainTimeout = 5.seconds))
    }

    @After fun tearDown() = host.close()

    @Test fun theAssistantSampleInstallsAndAnswersWithAQuoteFromThePassage() = runBlocking {
        val info = host.install(jar("hello-assistant"))
        assertEquals(PluginStatus.AWAITING_APPROVAL, info.status)
        assertEquals(listOf("text:read"), info.permissions)
        assertTrue(host.extensions(ExtensionPoint.ReadingAssistants).isEmpty(), "nothing runs before the owner approves")
        assertEquals(PluginStatus.ACTIVE, host.approve("hello-assistant", listOf("text:read")).status)
        val assistant = host.extensions(ExtensionPoint.ReadingAssistants).single()
        val text = "Mara left the old iron key with Jory beside the river. Then she walked home."
        val question = assistant.use { it.studyQuestion(Passage("chapter-1.xhtml", text)) }
        assertTrue(question.quote.isNotBlank() && question.quote in text)
        assertEquals("hello-assistant", assistant.use { it.id })
        assertTrue(host.uninstall("hello-assistant"))
        assertTrue(host.extensions(ExtensionPoint.ReadingAssistants).isEmpty())
    }

    @Test fun theLibraryAndProviderSamplesInstallAndStart() {
        for ((name, permissions) in listOf("hello-library" to listOf("network:library.example"), "hello-provider" to listOf("text:read"))) {
            val info = host.install(jar(name))
            assertEquals(permissions, info.permissions, name)
            assertEquals(PluginStatus.ACTIVE, host.approve(name, permissions).status, name)
        }
    }
}
