package wordperch.server

import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.testApplication
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.http.readerFailureStatus
import wordperch.server.install.Store
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Every failure code the server raises answers with its intended status, never the 401 that signs readers out. */
class ReaderFailureStatusTest {
    @get:Rule
    val directory = TemporaryFolder()

    @Test
    fun anOversizedArchiveIsUnprocessableRatherThanUnauthorized() = testApplication {
        val root = directory.root.toPath()
        val origin = "https://wordperch.example.test"
        val store = Store(root.resolve("state"), root.resolve("assets"))
        application { wordperch(store, WebConfig(setOf(origin), "", root)) }
        val response = client.post("/api/v2/me/import") {
            header(HttpHeaders.Origin, origin)
            setBody(ByteArray((32 shl 20) + 1))
        }
        assertEquals(HttpStatusCode.UnprocessableEntity, response.status)
        assertEquals("""{"code":"invalid_archive"}""", response.bodyAsText())
    }

    @Test
    fun theSixFormerlyUnmappedCodesAnswerWithTheirIntendedStatus() {
        val expected = mapOf(
            "invalid_archive" to HttpStatusCode.UnprocessableEntity,
            "invalid_catalog_query" to HttpStatusCode.UnprocessableEntity,
            "reading_place_required" to HttpStatusCode.Conflict,
            "source_changed_reselect" to HttpStatusCode.Conflict,
            "study_job_fenced" to HttpStatusCode.Conflict,
            "study_profile_changed" to HttpStatusCode.Conflict,
        )
        assertEquals(expected, expected.mapValues { readerFailureStatus(it.key) })
    }

    @Test
    fun everyCodeTheServerThrowsIsMappedSoNoneFallsThroughToUnauthorized() {
        val sources = generateSequence(File("").absoluteFile) { it.parentFile }
            .map { File(it, "services/server/src/main/kotlin") }.first { it.isDirectory }
        val thrown = sources.walk().filter { it.extension == "kt" }.flatMap { thrownReasons(it.readText()) }.toSortedSet()
        assertTrue("sign_in_required" in thrown && "invalid_archive" in thrown, "the scan found $thrown")
        val unmapped = thrown.filter { readerFailureStatus(it) == null }
        assertEquals(emptyList(), unmapped, "map each code in readerFailureStatus, or add it to the deliberate 401 codes")
        val unauthorized = thrown.filter { readerFailureStatus(it) == HttpStatusCode.Unauthorized }
        assertEquals(listOf("sign_in_required"), unauthorized, "only a missing or expired WordPerch session answers 401")
    }

    /** Code literals inside each `ReaderFailure(...)` call, including both arms of a conditional or `when`. */
    private fun thrownReasons(text: String): Sequence<String> = Regex("""\bReaderFailure\(""").findAll(text).flatMap { call ->
        var depth = 1
        var end = call.range.last + 1
        while (depth > 0 && end < text.length) {
            when (text[end]) { '(' -> depth++; ')' -> depth-- }
            end++
        }
        Regex(""""([a-z][a-z0-9_]*)"""").findAll(text.substring(call.range.last + 1, end)).map { it.groupValues[1] }
    }
}
