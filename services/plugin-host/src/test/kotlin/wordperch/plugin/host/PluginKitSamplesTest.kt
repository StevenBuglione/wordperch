package wordperch.plugin.host

import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.problems
import wordperch.plugin.api.ViewSlot
import wordperch.plugin.api.ViewRequest
import wordperch.plugin.api.ViewNode
import wordperch.plugin.api.ViewAction
import wordperch.plugin.api.Caller
import wordperch.plugin.api.Access
import wordperch.plugin.api.Passage
import java.nio.file.Files
import java.nio.file.Path
import kotlin.io.path.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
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
        assertEquals(listOf("text:read", "storage"), info.permissions)
        assertTrue(host.extensions(ExtensionPoint.ReadingAssistants).isEmpty(), "nothing runs before the owner approves")
        assertEquals(PluginStatus.ACTIVE, host.approve("hello-assistant", listOf("text:read", "storage")).status)
        val assistant = host.extensions(ExtensionPoint.ReadingAssistants).single()
        val text = "Mara left the old iron key with Jory beside the river. Then she walked home."
        val question = assistant.use { it.studyQuestion(Passage("chapter-1.xhtml", text)) }
        assertTrue(question.quote.isNotBlank() && question.quote in text)
        assertEquals("hello-assistant", assistant.use { it.id })

        // Its views (#107): a settings page, a book's Details card and a reader More entry, each within the catalog's limits.
        val views = host.extensions(ExtensionPoint.Views)
        assertEquals(setOf(ViewSlot.SETTINGS, ViewSlot.BOOK_DETAIL, ViewSlot.READER), views.map { v -> v.use { it.slot } }.toSet())
        val reader = ViewRequest(Caller(Access.READER, "ada"), null, "book-1", "chapter-1.xhtml")
        for (view in views) view.use { assertEquals(emptyList(), assertNotNull(it.render(reader)).problems(it.actions), it.id) }
        val settings = views.single { v -> v.use { it.slot == ViewSlot.SETTINGS } }
        val after = settings.use { it.act(ViewAction("summaries", reader, on = true)) } as ViewNode.Section
        assertEquals(true, (after.children[0] as ViewNode.Toggle).on)
        assertTrue(host.uninstall("hello-assistant"))
        assertTrue(host.extensions(ExtensionPoint.ReadingAssistants).isEmpty())
        assertTrue(host.extensions(ExtensionPoint.Views).isEmpty())
    }

    @Test fun theLibraryAndProviderSamplesInstallAndStart() {
        for ((name, permissions) in listOf("hello-library" to listOf("network:library.example"), "hello-provider" to listOf("text:read"))) {
            val info = host.install(jar(name))
            assertEquals(permissions, info.permissions, name)
            assertEquals(PluginStatus.ACTIVE, host.approve(name, permissions).status, name)
        }
    }
}
