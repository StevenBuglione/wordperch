package wordperch.server

import io.ktor.client.request.get
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.testApplication
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.install.Store
import wordperch.server.release.ReleaseInfo
import wordperch.server.release.ReleaseNotes
import wordperch.server.release.ServerRelease

/** #45: what a client compares its own build with, and the release notes a reader can open. */
class ReleaseNotesTest {
    @get:Rule val directory = TemporaryFolder()

    /** As Release Please writes it, plus text no changelog should be able to turn into markup. */
    private val changelog = """
        # Changelog

        ## [0.2.0](https://github.com/StevenBuglione/wordperch/compare/v0.1.0...v0.2.0) (2027-01-04)


        ### Features

        * **notes:** filter highlights by chapter ([abc1234](https://github.com/StevenBuglione/wordperch/commit/abc1234))
        * **reader:** keep `Night` theme <script>alert(1)</script> ([def5678](javascript:alert(1)))

        ### Bug Fixes

        * restore the last page after reopening a book "quoted"
    """.trimIndent()

    @Test fun theChangelogBecomesAPlainPageAndNothingInItRunsAsMarkup() {
        val page = ReleaseNotes.page(ServerRelease("0.2.0", 218), changelog)
        assertTrue("This server runs WordPerch 0.2.0 Beta, build 218." in page, page)
        assertTrue("""<h2><a href="https://github.com/StevenBuglione/wordperch/compare/v0.1.0...v0.2.0">0.2.0</a> (2027-01-04)</h2>""" in page, page)
        assertTrue("<h3>Features</h3>" in page)
        assertTrue("<li><strong>notes:</strong> filter highlights by chapter (<a href=\"https://github.com/StevenBuglione/wordperch/commit/abc1234\">abc1234</a>)</li>" in page, page)
        assertTrue("<code>Night</code> theme &lt;script&gt;alert(1)&lt;/script&gt; (def5678)" in page, page)
        assertTrue("&quot;quoted&quot;" in page)
        assertFalse("<script" in page || "javascript:" in page, page)
        // The changelog's own title is not repeated under the page's.
        assertFalse("<h2>Changelog</h2>" in page)
    }

    @Test fun beforeTheFirstReleaseThePageSaysSo() {
        val page = ReleaseNotes.page(ServerRelease("0.1.0", 0), null)
        assertTrue("WordPerch 0.1.0 Beta, a development build" in page, page)
        assertTrue("No WordPerch release has been published yet" in page, page)
    }

    @Test fun anyClientCanAskWhichBuildItsServerRuns() = testApplication {
        val root = directory.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        application {
            wordperch(store, WebConfig(setOf("https://wordperch.example.test"), "", Files.createDirectories(root.resolve("web"))))
        }
        val release = client.get("/api/v2/release")
        assertEquals(HttpStatusCode.OK, release.status)
        val body = Json.parseToJsonElement(release.bodyAsText()).jsonObject
        val version = Files.readString(java.nio.file.Path.of(System.getProperty("wordperch.projectRoot"), "gradle/wordperch-version.txt")).trim()
        assertEquals(version, body["version"]!!.jsonPrimitive.content)
        // A development build reports 0; a household build reports the number it was built with.
        assertEquals(ReleaseInfo.current.build, body["build"]!!.jsonPrimitive.int)
        assertEquals(setOf("version", "build"), body.keys)

        val notes = client.get("/release-notes")
        assertEquals(HttpStatusCode.OK, notes.status)
        assertTrue(notes.headers[HttpHeaders.ContentType]!!.startsWith("text/html"))
        assertTrue("default-src 'none'" in notes.headers["Content-Security-Policy"]!!)
        assertTrue("Release notes" in notes.bodyAsText())
    }
}
