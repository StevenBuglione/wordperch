package wordperch.plugin.host

import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.EventBook
import wordperch.plugin.api.EventHighlight
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.HookFailure
import wordperch.plugin.api.ReaderEvent
import wordperch.plugin.api.ReaderEvents
import java.nio.file.Files
import kotlin.io.path.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.seconds

/** A plugin's hooks (#108): the owner grants each event kind, and a hook gets only the kinds it was granted. */
class HookPluginTest {
    @get:Rule val temp = TemporaryFolder()
    private lateinit var state: InMemoryPluginStateStore
    private lateinit var host: PluginHost

    @Before fun setUp() {
        state = InMemoryPluginStateStore()
        host = PluginHost(temp.newFolder("plugins").toPath(), state, PluginHost.Options(drainTimeout = 5.seconds))
    }

    @After fun tearDown() = host.close()

    private fun event(id: String, quote: String) = ReaderEvent(id, ReaderEvents.HIGHLIGHT_CREATED, 1_800_000_000,
        EventBook("book-1", "The Lantern Road", listOf("A. Writer")), highlight = EventHighlight("note-1", quote, href = "ch1.xhtml"))

    @Test fun aHookReceivesOnlyTheEventsTheOwnerGranted() = runBlocking {
        val bytes = Files.readAllBytes(Path(requireNotNull(System.getProperty("fixture.hook-recorder")) { "Run through Gradle." }))
        val info = host.install(bytes)
        val permissions = listOf("storage", "events:highlight.created", "events:book.finished")
        assertEquals(permissions, info.permissions)
        assertTrue(host.extensions(ExtensionPoint.Hooks).isEmpty(), "no hook runs before the owner approves")
        host.approve("fixture.hooks", permissions)

        val hook = host.extensions(ExtensionPoint.Hooks).single()
        assertEquals(setOf(ReaderEvents.HIGHLIGHT_CREATED, ReaderEvents.BOOK_FINISHED), hook.use { it.events })
        assertEquals("true", state.get("fixture.hooks", "greedy-refused"), "a kind not in the manifest is refused")

        hook.use { it.deliver(event("e1", "Mara kept the key.")) }
        hook.use { it.deliver(event("e1", "Mara kept the key.")) }
        val busy = assertFailsWith<HookFailure> { hook.use { it.deliver(event("e2", "The ferry was busy.")) } }
        assertEquals(5L, busy.retryAfterSeconds)
        hook.use { it.deliver(event("e2", "The ferry was busy.")) }
        assertEquals("2", state.get("fixture.hooks", "count"), "a repeated event id is handled once")
    }
}
