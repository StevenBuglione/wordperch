package wordperch.server

import io.ktor.server.application.Application
import io.ktor.server.application.plugin
import io.ktor.server.routing.RoutingNode
import io.ktor.server.routing.RoutingRoot
import io.ktor.server.testing.testApplication
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.host.PluginHost
import wordperch.server.install.Store
import wordperch.server.plugins.SqlitePluginStateStore
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * Ktor's routing tree for the Rust front door (#270, M10 slice S3b): every node in Kotlin's order, one per line,
 * indented two spaces a level, its selector as Ktor writes it and ` *` where it has a handler. Rust resolves a path
 * Kotlin no longer answers against it, so a miss gets Kotlin's 404, 405 or 400 and a route Kotlin still has reaches it.
 * The tree is the empty base path's with the plugin host on (its routes are in the contract).
 *
 * This test fails when the committed file is not Kotlin's tree now. To write it again, run it with
 * `-Pwordperch.test.writeRouteTree=true`.
 */
class RouteTreeVectorsTest {
    @get:Rule
    val directory = TemporaryFolder()

    private val file = Path.of(System.getProperty("wordperch.projectRoot"))
        .resolve("crates/wordperch-http/src/api/fallback/kotlin-routes.txt")
    private val write = System.getProperty("wordperch.test.writeRouteTree") == "true"
    private val handlers = RoutingNode::class.java.getDeclaredMethod("getHandlers\$ktor_server_core")

    @Test fun tree() = testApplication {
        val root = directory.root.toPath()
        var app: Application? = null
        application {
            val store = Store(root.resolve("state"), root.resolve("assets"))
            val plugins = PluginHost(Files.createDirectories(root.resolve("plugins")), SqlitePluginStateStore(store))
            wordperch(store, WebConfig(setOf("https://wordperch.example.test"), "", Files.createDirectories(root.resolve("web"))),
                plugins = plugins)
            app = this
        }
        startApplication()
        val out = StringBuilder()
        for (child in app!!.plugin(RoutingRoot).children) walk(child, 0, out)
        val bytes = out.toString().encodeToByteArray()
        if (write) Files.write(file, bytes)
        assertTrue(Files.exists(file) && Files.readAllBytes(file).contentEquals(bytes),
            "${file.fileName} is not Kotlin's routing tree now: run this test with -Pwordperch.test.writeRouteTree=true")
    }

    private fun walk(node: RoutingNode, depth: Int, out: StringBuilder) {
        val handled = (handlers.invoke(node) as List<*>).isNotEmpty()
        out.append("  ".repeat(depth)).append(node.selector.toString()).append(if (handled) " *" else "").append('\n')
        for (child in node.children) walk(child, depth + 1, out)
    }
}
