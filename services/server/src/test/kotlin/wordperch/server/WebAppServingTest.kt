package wordperch.server

import wordperch.server.install.*
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.statement.bodyAsText
import io.ktor.client.statement.readRawBytes
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.testApplication
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayOutputStream
import java.nio.file.Files
import java.util.zip.GZIPOutputStream
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.test.assertFailsWith

/** The selected web app is served at /reader/. */
class WebAppServingTest {
    @get:Rule
    val directory = TemporaryFolder()

    @Test
    fun startupRejectsLegacyOrIncompleteWebBundles() {
        val root = directory.newFolder().toPath()
        val config = WebConfig(setOf("https://example.test"), "", root)
        Files.writeString(root.resolve("index.html"), "<script src='assets/main.js'></script>")
        val diagnostic = assertFailsWith<IllegalArgumentException> { config.requireReaderClient() }
        assertTrue(diagnostic.message.orEmpty().contains("tools/dev/flutter-reader"))
        assertTrue(diagnostic.message.orEmpty().contains("apps/flutter/build/reader"))
        Files.writeString(root.resolve("index.html"), "<script src='wordperch.js'></script><!-- sw.js -->")
        Files.writeString(root.resolve("wordperch.js"), "// loader")
        Files.writeString(root.resolve("sw.js"), "// worker")
        assertFailsWith<IllegalArgumentException> { config.requireReaderClient() }
        Files.writeString(root.resolve("app.wasm"), "broken")
        assertFailsWith<IllegalArgumentException> { config.requireReaderClient() }
        Files.write(root.resolve("app.wasm"), byteArrayOf(0, 97, 115, 109, 1, 0, 0, 0))
        config.requireReaderClient()
    }

    @Test
    fun rejectsPlaygroundAndIncompleteFlutterBuilds() {
        val root = directory.newFolder().toPath()
        val config = WebConfig(setOf("https://example.test"), "", root)
        val script = "<script src='flutter_bootstrap.js'></script>"
        Files.writeString(root.resolve("index.html"), script)
        for (asset in listOf("flutter_bootstrap.js", "main.dart.js", "canvaskit/canvaskit.js",
            "assets/AssetManifest.bin.json", "assets/FontManifest.json")) {
            Files.createDirectories(root.resolve(asset).parent)
            Files.writeString(root.resolve(asset), "{}")
        }
        val module = root.resolve("canvaskit/canvaskit.wasm")
        Files.write(module, byteArrayOf(0, 97, 115, 109, 1, 0, 0, 0))
        assertFailsWith<IllegalArgumentException> { config.requireReaderClient() }
        val preview = WebConfig(setOf("http://127.0.0.1:8785"), "", root, voiceTrial = true)
        val reader = "<meta name='wordperch-flutter-reader'>"
        val lab = "<meta name='wordperch-flutter-voice-lab'>"
        Files.writeString(root.resolve("index.html"), "$lab$script")
        preview.requireReaderClient()
        assertFailsWith<IllegalArgumentException> { config.requireReaderClient() }
        Files.writeString(root.resolve("index.html"), "$reader$lab$script")
        assertFailsWith<IllegalArgumentException> { config.requireReaderClient() }
        assertFailsWith<IllegalArgumentException> { preview.requireReaderClient() }
        Files.writeString(root.resolve("index.html"), "$reader$script")
        config.requireReaderClient()
        assertFailsWith<IllegalArgumentException> { preview.requireReaderClient() }
        Files.writeString(module, "invalid")
        assertFailsWith<IllegalArgumentException> { config.requireReaderClient() }
    }

    @Test
    fun revalidatesTheFlutterReaderAfterInstallUpdateAndRollback() = testApplication {
        val root = directory.root.toPath()
        val web = Files.createDirectories(root.resolve("web"))
        val store = Store(root.resolve("state"), root.resolve("assets"))
        application { wordperch(store, WebConfig(setOf("https://wordperch.example.test"), "", web)) }

        for (name in listOf("index.html", "sw.js", "flutter_bootstrap.js", "main.dart.js",
            "canvaskit/canvaskit.wasm", "canvaskit/chromium/canvaskit.wasm")) {
            val file = web.resolve(name)
            Files.createDirectories(file.parent)
            val fixed = java.nio.file.attribute.FileTime.fromMillis(1_700_000_000_000L)
            fun stage(content: String) {
                Files.writeString(file, content)
                val zipped = file.resolveSibling(file.fileName.toString() + ".gz")
                Files.newOutputStream(zipped).use { GZIPOutputStream(it).use { out -> out.write(content.toByteArray()) } }
                listOf(file, zipped).forEach { Files.setLastModifiedTime(it, fixed) }
            }
            val tags = mutableSetOf<String>()
            for (encoding in listOf("identity", "gzip")) {
                suspend fun fetch(tag: String? = null) = client.get("/reader/$name") {
                    header(HttpHeaders.AcceptEncoding, encoding)
                    if (tag != null) {
                        header(HttpHeaders.IfNoneMatch, tag)
                        header(HttpHeaders.IfModifiedSince, "Tue, 14 Nov 2023 22:13:20 GMT")
                    }
                }
                stage("first")
                val initial = fetch()
                assertEquals(HttpStatusCode.OK, initial.status)
                assertEquals("no-cache", initial.headers[HttpHeaders.CacheControl])
                val firstTag = requireNotNull(initial.headers[HttpHeaders.ETag]) { "No ETag for $name ($encoding)" }
                assertTrue(tags.add(firstTag), "Each representation needs its own tag")
                val cached = fetch(firstTag)
                assertEquals(HttpStatusCode.NotModified, cached.status)
                assertEquals(0, cached.readRawBytes().size)
                stage("other")
                val updated = fetch(firstTag)
                assertEquals(HttpStatusCode.OK, updated.status)
                val newTag = requireNotNull(updated.headers[HttpHeaders.ETag])
                assertTrue(newTag != firstTag)
                stage("first")
                val restored = fetch(newTag)
                assertEquals(HttpStatusCode.OK, restored.status)
                assertEquals(firstTag, restored.headers[HttpHeaders.ETag])
            }
        }
    }

    @Test
    fun servesTheWasmAppWithItsTypesCachingAndPrecompressedFiles() = testApplication {
        val root = directory.root.toPath()
        val web = Files.createDirectories(root.resolve("web"))
        Files.writeString(web.resolve("index.html"), "<!doctype html><title>WordPerch</title>")
        val wasm = byteArrayOf(0, 97, 115, 109, 1, 0, 0, 0)
        Files.write(web.resolve("6c56c39d16176f79727d.wasm"), wasm)
        val gzipped = ByteArrayOutputStream().also { out -> GZIPOutputStream(out).use { it.write(wasm) } }.toByteArray()
        Files.write(web.resolve("6c56c39d16176f79727d.wasm.gz"), gzipped)
        Files.writeString(web.resolve("wordperch.js"), "//")
        Files.writeString(web.resolve("manifest.webmanifest"), "{}")
        val store = Store(root.resolve("state"), root.resolve("assets"))
        application { wordperch(store, WebConfig(setOf("https://wordperch.example.test"), "", web)) }
        val noRedirects = createClient { followRedirects = false }

        assertEquals("/reader/", noRedirects.get("/reader").headers[HttpHeaders.Location])
        assertEquals("/reader/", noRedirects.get("/").headers[HttpHeaders.Location])
        val manifest = client.get("/reader/manifest.webmanifest")
        assertEquals("application/manifest+json", manifest.headers[HttpHeaders.ContentType]?.substringBefore(';'))
        assertEquals("{}", manifest.bodyAsText())
        val index = client.get("/reader/")
        assertEquals(HttpStatusCode.OK, index.status)
        assertTrue(index.bodyAsText().contains("WordPerch"))
        assertEquals("no-cache", index.headers[HttpHeaders.CacheControl])

        val plain = client.get("/reader/6c56c39d16176f79727d.wasm") { header(HttpHeaders.AcceptEncoding, "identity") }
        assertEquals("application/wasm", plain.headers[HttpHeaders.ContentType])
        assertContentEquals(wasm, plain.readRawBytes())
        // Named by its content hash, it keeps for good; the loader that names it is checked every visit.
        assertEquals("max-age=31536000, public, immutable", plain.headers[HttpHeaders.CacheControl])
        assertEquals("no-cache", client.get("/reader/wordperch.js").headers[HttpHeaders.CacheControl])

        val compressed = noRedirects.get("/reader/6c56c39d16176f79727d.wasm") { header(HttpHeaders.AcceptEncoding, "gzip") }
        assertEquals("application/wasm", compressed.headers[HttpHeaders.ContentType])
        assertEquals("gzip", compressed.headers[HttpHeaders.ContentEncoding])
    }
}
