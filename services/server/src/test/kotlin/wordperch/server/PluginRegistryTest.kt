package wordperch.server

import com.sun.net.httpserver.HttpServer
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import wordperch.plugin.host.PluginHost
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.LibrarySetup
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import wordperch.server.plugins.PluginSignatures
import wordperch.server.plugins.SqlitePluginStateStore
import java.io.ByteArrayOutputStream
import java.net.InetSocketAddress
import java.nio.file.Files
import java.nio.file.Path
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.MessageDigest
import java.security.Signature
import java.util.Base64
import java.util.HexFormat
import java.util.concurrent.ConcurrentHashMap
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream
import kotlin.io.path.Path
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Plugins installed from a signed registry (#95): a stand-in registry on loopback serves a static index and synthetic
 * plugin packages, signed with a key made for the test. No real registry is ever reached.
 */
class PluginRegistryTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val alice = "a".repeat(43)
    private val bob = "b".repeat(43)
    private val json = Json { ignoreUnknownKeys = true }

    private fun fixture(name: String) = Files.readAllBytes(Path(requireNotNull(System.getProperty("fixture.$name"))))

    /** [jar] with its plugin manifest's version and permissions rewritten: a synthetic later release. */
    private fun release(jar: ByteArray, version: String, permissions: List<String>): ByteArray {
        val out = ByteArrayOutputStream()
        ZipOutputStream(out).use { zip ->
            ZipInputStream(jar.inputStream()).use { input ->
                while (true) {
                    val entry = input.nextEntry ?: break
                    var bytes = input.readBytes()
                    if (entry.name == "META-INF/wordperch/plugin.json") {
                        val manifest = json.parseToJsonElement(bytes.decodeToString()).jsonObject.toMutableMap()
                        manifest["version"] = kotlinx.serialization.json.JsonPrimitive(version)
                        manifest["permissions"] = buildJsonArray { permissions.forEach { add(kotlinx.serialization.json.JsonPrimitive(it)) } }
                        bytes = JsonObject(manifest).toString().encodeToByteArray()
                    }
                    zip.putNextEntry(java.util.zip.ZipEntry(entry.name))
                    zip.write(bytes)
                    zip.closeEntry()
                }
            }
        }
        return out.toByteArray()
    }

    private fun sha256(bytes: ByteArray) = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes))

    private class Key(val pair: KeyPair) {
        val raw: ByteArray = pair.public.encoded.takeLast(32).toByteArray()
        val base64: String = Base64.getEncoder().encodeToString(raw)
        val id = PluginSignatures.keyId(raw)
        fun sign(sha: String): String = Base64.getEncoder().encodeToString(Signature.getInstance("Ed25519").run {
            initSign(pair.private); update(PluginSignatures.message(sha)); sign()
        })
    }

    private fun key() = Key(KeyPairGenerator.getInstance("Ed25519").generateKeyPair())

    /** A static registry on loopback: an index and packages the test can change between requests. */
    private class StandIn : AutoCloseable {
        val files = ConcurrentHashMap<String, ByteArray>()
        private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            createContext("/") { exchange ->
                val body = files[exchange.requestURI.path]
                if (body == null) exchange.sendResponseHeaders(404, -1)
                else { exchange.sendResponseHeaders(200, body.size.toLong()); exchange.responseBody.use { it.write(body) } }
                exchange.close()
            }
            start()
        }
        val base = "http://127.0.0.1:${server.address.port}"
        override fun close() = server.stop(0)
    }

    private class Package(val id: String, val version: String, val permissions: List<String>, val bytes: ByteArray,
                          val api: String = "1.0", val publisher: String = "Fixture Press")

    /** Publishes [packages] in the stand-in's index, each signed by [signer] unless [unsigned]. */
    private fun StandIn.publish(packages: List<Package>, signer: Key?, served: (Package) -> ByteArray = { it.bytes }) {
        val entries = buildJsonArray {
            for (p in packages) {
                val path = "/packages/${p.id}-${p.version}.jar"
                files[path] = served(p)
                val sha = sha256(p.bytes)
                add(buildJsonObject {
                    put("id", p.id); put("name", "Greeter"); put("version", p.version); put("description", "A synthetic test plugin.")
                    put("publisher", p.publisher)
                    put("pluginApi", buildJsonObject { put("min", p.api) })
                    put("permissions", buildJsonArray { p.permissions.forEach { add(kotlinx.serialization.json.JsonPrimitive(it)) } })
                    put("package", buildJsonObject { put("url", "packages/${p.id}-${p.version}.jar"); put("sha256", sha); put("size", p.bytes.size) })
                    if (signer != null) put("signature", buildJsonObject { put("key", signer.id); put("ed25519", signer.sign(sha)) })
                })
            }
        }
        files["/index.json"] = buildJsonObject { put("format", "wordperch-registry-1"); put("name", "Stand-in registry"); put("plugins", entries) }
            .toString().encodeToByteArray()
    }

    private class World(val store: Store, val setup: LibrarySetup, val kavita: OpdsKavita, val host: PluginHost, val registry: StandIn)

    private fun world(root: Path): World {
        val kavita = OpdsKavita()
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val keyPath = root.resolve("fixture.tink")
        initializeKey(keyPath)
        val cipher = readKey(keyPath)
        store.transaction { db ->
            val source = installSource(db, 1, kavita.origin, null)
            for ((index, user) in listOf("alice", "bob").withIndex()) {
                val number = index + 1
                val sealed = cipher.encrypt("$number".encodeToByteArray(), "${source.id}/$user/$number".encodeToByteArray())
                db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,?,?,?,?,1)").use {
                    it.setString(1, user); it.setString(2, source.id); it.setString(3, "$number"); it.setString(4, user.replaceFirstChar(Char::uppercase))
                    it.setBytes(5, sealed); it.executeUpdate()
                }
                db.prepareStatement("INSERT INTO reader_session VALUES(?,?,4000000000)").use {
                    it.setBytes(1, verifier(if (index == 0) alice else bob)); it.setString(2, user); it.executeUpdate()
                }
            }
        }
        val setup = LibrarySetup(store, keyPath, root.resolve("assets"), true, false, 30, null).also { it.load() }
        val host = PluginHost(root.resolve("plugins"), SqlitePluginStateStore(store), PluginHost.Options(allowLoopbackHttp = true))
        return World(store, setup, kavita, host, StandIn())
    }

    private fun scenario(test: suspend ApplicationTestBuilder.(World, String) -> Unit) = testApplication {
        val root = directory.root.toPath()
        val world = world(root)
        val web = Files.createDirectories(root.resolve("web")).also { Files.writeString(it.resolve("index.html"), "<title>t</title>") }
        val code = world.store.issue(recovery = false)
        application { wordperch(world.store, WebConfig(setOf(origin), "", web), world.setup, plugins = world.host) }
        try {
            val claimed = client.post("/api/v2/setup/claim") {
                header(HttpHeaders.Origin, origin); contentType(ContentType.Application.Json)
                setBody("""{"name":"Fixture Owner","code":"$code"}""")
            }
            val owner = requireNotNull(claimed.headers[HttpHeaders.SetCookie]).substringBefore(';')
            test(world, owner)
        } finally {
            world.registry.close(); world.host.close(); world.setup.active?.close(); world.kavita.close()
        }
    }

    private fun parse(response: HttpResponse) = kotlinx.coroutines.runBlocking { json.parseToJsonElement(response.bodyAsText()).jsonObject }
    private fun JsonObject.text(key: String) = this[key]?.jsonPrimitive?.content

    private suspend fun ApplicationTestBuilder.addRegistry(owner: String, url: String, vararg keys: String) = client.post("/api/v2/admin/plugin-registries") {
        header(HttpHeaders.Origin, origin); header(HttpHeaders.Cookie, owner); contentType(ContentType.Application.Json)
        setBody(buildJsonObject {
            put("label", "Stand-in"); put("url", url)
            put("publicKeys", buildJsonArray { keys.forEach { add(kotlinx.serialization.json.JsonPrimitive(it)) } })
        }.toString())
    }

    private suspend fun ApplicationTestBuilder.listing(owner: String, registry: String) =
        parse(client.get("/api/v2/admin/plugin-registries/$registry/listing") { header(HttpHeaders.Cookie, owner) })["plugins"]!!.jsonArray.map { it.jsonObject }

    private suspend fun ApplicationTestBuilder.install(owner: String, registry: String, version: String, permissions: List<String>,
                                                       plugin: String = "fixture.greeter") =
        client.post("/api/v2/admin/plugin-registries/$registry/install") {
            header(HttpHeaders.Origin, origin); header(HttpHeaders.Cookie, owner); contentType(ContentType.Application.Json)
            setBody(buildJsonObject {
                put("plugin", plugin); put("version", version)
                put("permissions", buildJsonArray { permissions.forEach { add(kotlinx.serialization.json.JsonPrimitive(it)) } })
            }.toString())
        }

    private suspend fun ApplicationTestBuilder.hello(session: String) =
        client.get("/api/v2/plugins/fixture.greeter/api/hello/Ada") { header(HttpHeaders.Cookie, "$readerCookie=$session") }

    private suspend fun ApplicationTestBuilder.turn(session: String, on: Boolean, plugin: String = "fixture.greeter") = client.put("/api/v2/me/plugins/$plugin") {
        header(HttpHeaders.Origin, origin); header(HttpHeaders.Cookie, "$readerCookie=$session"); contentType(ContentType.Application.Json)
        setBody("""{"on":$on}""")
    }

    private fun code(response: HttpResponse) = parse(response).text("code")

    @Test fun theOwnerAddsARegistryAndSeesWhichPackagesMayBeInstalled() = scenario { world, owner ->
        val trusted = key()
        val stranger = key()
        val v1 = Package("fixture.greeter", "1.0.0", listOf("storage"), fixture("greeter-v1"))
        world.registry.publish(listOf(v1), trusted)

        // Only the owner manages registries, and only from WordPerch's own pages.
        assertEquals(HttpStatusCode.Forbidden, client.post("/api/v2/admin/plugin-registries") {
            header(HttpHeaders.Origin, origin); header(HttpHeaders.Cookie, "$readerCookie=$alice"); contentType(ContentType.Application.Json)
            setBody("""{"label":"x","url":"https://example.test/index.json","publicKeys":["${trusted.base64}"]}""")
        }.status)
        assertEquals("invalid_registry_key", code(addRegistry(owner, "${world.registry.base}/index.json", "not a key")))
        assertEquals("invalid_registry", code(addRegistry(owner, "ftp://example.test/index.json", trusted.base64)))
        val added = addRegistry(owner, "${world.registry.base}/index.json", trusted.base64)
        assertEquals(HttpStatusCode.Created, added.status)
        val registry = parse(added).text("id")!!
        assertEquals(trusted.id, parse(added)["keys"]!!.jsonArray.single().jsonObject.text("id"))
        assertEquals("registry_exists", code(addRegistry(owner, "${world.registry.base}/index.json", trusted.base64)))
        val listed = parse(client.get("/api/v2/admin/plugin-registries") { header(HttpHeaders.Cookie, owner) })
        assertEquals("0", listed.text("defaultKeys"))

        val entry = listing(owner, registry).single()
        assertEquals("install", entry.text("action"))
        assertEquals(trusted.id, entry.text("signedBy"))
        assertEquals("Fixture Press", entry.text("publisher"))
        assertEquals("true", entry.text("compatible"))

        // Signed by a key the owner never added, unsigned, or made for another plugin API: listed, never installable.
        world.registry.publish(listOf(v1), stranger)
        assertEquals("unavailable", listing(owner, registry).single().text("action"))
        assertEquals("package_unsigned", code(install(owner, registry, "1.0.0", listOf("storage"))))
        world.registry.publish(listOf(v1), null)
        assertEquals("unavailable", listing(owner, registry).single().text("action"))
        world.registry.publish(listOf(Package("fixture.greeter", "1.0.0", listOf("storage"), v1.bytes, api = "2.0")), trusted)
        assertEquals("plugin_api_mismatch", code(install(owner, registry, "1.0.0", listOf("storage"))))
        assertTrue(world.host.list().isEmpty())

        // Removing the registry forgets it.
        assertEquals(HttpStatusCode.NoContent, client.delete("/api/v2/admin/plugin-registries/$registry") {
            header(HttpHeaders.Origin, origin); header(HttpHeaders.Cookie, owner)
        }.status)
        assertEquals(HttpStatusCode.NotFound, client.get("/api/v2/admin/plugin-registries/$registry/listing") { header(HttpHeaders.Cookie, owner) }.status)
    }

    @Test fun aTamperedOrMislabelledPackageIsRefusedBeforeAnythingRuns() = scenario { world, owner ->
        val trusted = key()
        val registry = parse(addRegistry(owner, "${world.registry.base}/index.json", trusted.base64)).text("id")!!
        val v1 = Package("fixture.greeter", "1.0.0", listOf("storage"), fixture("greeter-v1"))

        // The registry serves different bytes from the ones it signed.
        world.registry.publish(listOf(v1), trusted) { it.bytes.copyOf().also { bytes -> bytes[bytes.size / 2] = (bytes[bytes.size / 2] + 1).toByte() } }
        assertEquals("package_tampered", code(install(owner, registry, "1.0.0", listOf("storage"))))
        // A signed package whose manifest asks for more than its listing shows.
        world.registry.publish(listOf(Package("fixture.greeter", "1.0.0", emptyList(), v1.bytes)), trusted)
        assertEquals("package_mismatch", code(install(owner, registry, "1.0.0", emptyList())))
        // The owner approves only what they saw: a listing that changed since is refused.
        world.registry.publish(listOf(v1), trusted)
        assertEquals("permissions_changed", code(install(owner, registry, "1.0.0", emptyList())))
        assertTrue(world.host.list().isEmpty())
        assertEquals(HttpStatusCode.NotFound, hello(alice).status)

        // A plugin the owner installed another way keeps its id: the registry's package can't replace it.
        client.post("/api/v2/admin/plugins") {
            header(HttpHeaders.Origin, origin); header(HttpHeaders.Cookie, owner); header(HttpHeaders.ContentType, "application/java-archive")
            setBody(fixture("greeter-v1"))
        }
        assertEquals("plugin_id_taken", code(install(owner, registry, "1.0.0", listOf("storage"))))
    }

    @Test fun approvedPluginsServeOnlyTheReadersWhoTurnThemOn() = scenario { world, owner ->
        val trusted = key()
        val registry = parse(addRegistry(owner, "${world.registry.base}/index.json", trusted.base64)).text("id")!!
        val v1 = Package("fixture.greeter", "1.0.0", listOf("storage"), fixture("greeter-v1"))
        world.registry.publish(listOf(v1), trusted)

        val installed = install(owner, registry, "1.0.0", listOf("storage"))
        assertEquals(HttpStatusCode.Created, installed.status, installed.bodyAsText())
        assertEquals("ACTIVE", parse(installed).text("status"))
        assertEquals("installed", listing(owner, registry).single().text("action"))

        // Available, but off for every reader until they turn it on.
        val offered = parse(client.get("/api/v2/me/plugins") { header(HttpHeaders.Cookie, "$readerCookie=$alice") })["plugins"]!!.jsonArray.single().jsonObject
        assertEquals("false", offered.text("on"))
        assertEquals("Fixture Press", offered.text("publisher"))
        assertEquals(HttpStatusCode.NotFound, hello(alice).status)
        assertEquals(HttpStatusCode.OK, turn(alice, true).status)
        assertEquals("Hello, Ada", parse(hello(alice)).text("greeting"))
        // Bob didn't, so neither its endpoint nor its view reaches him.
        assertEquals(HttpStatusCode.NotFound, hello(bob).status)
        val views = parse(client.get("/api/v2/plugin-views?slot=home") { header(HttpHeaders.Cookie, "$readerCookie=$bob") })
        assertTrue(views["views"]!!.jsonArray.isEmpty())
        val hers = parse(client.get("/api/v2/plugin-views?slot=home") { header(HttpHeaders.Cookie, "$readerCookie=$alice") })
        assertEquals("fixture.greeter", hers["views"]!!.jsonArray.single().jsonObject.text("plugin"))
        // Turning it off stops it at the next request; changing it needs the reader's own page.
        assertEquals(HttpStatusCode.OK, turn(alice, false).status)
        assertEquals(HttpStatusCode.NotFound, hello(alice).status)
        assertEquals(HttpStatusCode.Forbidden, client.put("/api/v2/me/plugins/fixture.greeter") {
            header(HttpHeaders.Cookie, "$readerCookie=$alice"); contentType(ContentType.Application.Json); setBody("""{"on":true}""")
        }.status)
        assertEquals(HttpStatusCode.NotFound, client.put("/api/v2/me/plugins/other.plugin") {
            header(HttpHeaders.Origin, origin); header(HttpHeaders.Cookie, "$readerCookie=$alice"); contentType(ContentType.Application.Json); setBody("""{"on":true}""")
        }.status)
    }

    @Test fun anUpdateAskingForMoreNeedsTheOwnersFreshApprovalAndNeverGoesBack() = scenario { world, owner ->
        val trusted = key()
        val registry = parse(addRegistry(owner, "${world.registry.base}/index.json", trusted.base64)).text("id")!!
        val v1 = Package("fixture.greeter", "1.0.0", listOf("storage"), fixture("greeter-v1"))
        val v2 = Package("fixture.greeter", "2.0.0", listOf("storage"), fixture("greeter-v2"))
        val v21 = Package("fixture.greeter", "2.1.0", listOf("storage", "network:api.example.test"),
            release(fixture("greeter-v2"), "2.1.0", listOf("storage", "network:api.example.test")))
        world.registry.publish(listOf(v1), trusted)
        install(owner, registry, "1.0.0", listOf("storage"))
        turn(alice, true)

        // Same permissions: an update.
        world.registry.publish(listOf(v1, v2), trusted)
        val update = listing(owner, registry).single { it.text("version") == "2.0.0" }
        assertEquals("update", update.text("action"))
        assertTrue(update["newPermissions"]!!.jsonArray.isEmpty())
        assertEquals("ACTIVE", parse(install(owner, registry, "2.0.0", listOf("storage"))).text("status"))
        assertEquals("Hola, Ada", parse(hello(alice)).text("greeting"))
        assertEquals("plugin_downgrade", code(install(owner, registry, "1.0.0", listOf("storage"))))

        // More permissions: shown as new, and installed only with the owner's approval of the whole new list.
        world.registry.publish(listOf(v2, v21), trusted)
        val more = listing(owner, registry).single { it.text("version") == "2.1.0" }
        assertEquals(listOf("network:api.example.test"), more["newPermissions"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertEquals("permissions_changed", code(install(owner, registry, "2.1.0", listOf("storage"))))
        assertEquals("2.0.0", world.host.info("fixture.greeter")!!.version)
        val approved = parse(install(owner, registry, "2.1.0", listOf("storage", "network:api.example.test")))
        assertEquals("2.1.0", approved.text("version"))
        assertEquals(setOf("storage", "network:api.example.test"), approved["granted"]!!.jsonArray.map { it.jsonPrimitive.content }.toSet())
    }

    @Test fun aRegistryPluginsAiProviderNeedsTheReadersOwnTurnOnBesideTheOwnersGrant() = scenario { world, _ ->
        val profile = "plugin:fixture.helper:assistant:model-1"
        world.store.transaction { db ->
            db.prepareStatement("INSERT INTO local_provider_grant(principal_id,profile,granted_at) VALUES('alice',?,1)").use { it.setString(1, profile); it.executeUpdate() }
            // Installed directly by the owner: the owner's grant is enough, as before.
            assertTrue(wordperch.server.study.canUseProvider(db, "alice", profile))
            db.createStatement().use { it.execute("""INSERT INTO plugin_registry_install VALUES('fixture.helper','r','https://registry.test/index.json','1.0.0','00','k','Fixture Press','[]',1)""") }
            assertFalse(wordperch.server.study.canUseProvider(db, "alice", profile))
            db.createStatement().use { it.execute("INSERT INTO plugin_reader_choice VALUES('alice','fixture.helper',2)") }
            assertTrue(wordperch.server.study.canUseProvider(db, "alice", profile))
            assertFalse(wordperch.server.study.canUseProvider(db, "bob", profile))
        }
    }

    /** #106: a registry plugin's hook is a target only for the readers who turned the plugin on. */
    @Test fun aRegistryPluginsHookIsOfferedOnlyToReadersWhoTurnItOn() = scenario { world, owner ->
        val trusted = key()
        val registry = parse(addRegistry(owner, "${world.registry.base}/index.json", trusted.base64)).text("id")!!
        val permissions = listOf("storage", "events:highlight.created", "events:book.finished")
        world.registry.publish(listOf(Package("fixture.hooks", "1.0.0", permissions, fixture("hook-recorder"), api = "1.9")), trusted)
        assertEquals(HttpStatusCode.Created, install(owner, registry, "1.0.0", permissions, plugin = "fixture.hooks").status)

        suspend fun hooks(session: String) = parse(client.get("/api/v2/me/automations") { header(HttpHeaders.Cookie, "$readerCookie=$session") })["targets"]!!
            .jsonArray.map { it.jsonObject }.filter { it.text("target") == "hook" }
        assertTrue(hooks(alice).isEmpty(), "installed, but off until the reader turns it on")
        assertEquals(HttpStatusCode.OK, turn(alice, true, plugin = "fixture.hooks").status)
        assertEquals("fixture.hooks", hooks(alice).single().text("plugin"))
        assertTrue(hooks(bob).isEmpty(), "another reader's choice opens nothing for Bob")
    }

    /** #106: an endpoint marked for the owner answers only the owner. */
    @Test fun anOwnerOnlyEndpointAnswersOnlyTheOwner() = scenario { world, owner ->
        world.host.install(fixture("boundary-lab"))
        world.host.approve("fixture.boundary", listOf("network:127.0.0.1"))
        suspend fun ask(cookie: String) = client.get("/api/v2/plugins/fixture.boundary/api/owner") { header(HttpHeaders.Cookie, cookie) }
        assertEquals(HttpStatusCode.OK, ask(owner).status)
        assertEquals(HttpStatusCode.Forbidden, ask("$readerCookie=$alice").status)
    }

    @Test fun uninstallingKeepsReadersDataUnlessTheOwnerDeletesIt() = scenario { world, owner ->
        val trusted = key()
        val registry = parse(addRegistry(owner, "${world.registry.base}/index.json", trusted.base64)).text("id")!!
        world.registry.publish(listOf(Package("fixture.greeter", "1.0.0", listOf("storage"), fixture("greeter-v1"))), trusted)
        install(owner, registry, "1.0.0", listOf("storage"))
        turn(alice, true)
        assertEquals("1", parse(hello(alice)).text("calls"))

        suspend fun uninstall(delete: Boolean) = client.delete("/api/v2/admin/plugins/fixture.greeter" + if (delete) "?deleteData=true" else "") {
            header(HttpHeaders.Origin, origin); header(HttpHeaders.Cookie, owner)
        }
        assertEquals(HttpStatusCode.NoContent, uninstall(false).status)
        assertEquals(HttpStatusCode.NotFound, hello(alice).status)
        // Reinstalled, it comes back as Alice left it, with what it stored.
        install(owner, registry, "1.0.0", listOf("storage"))
        assertEquals("2", parse(hello(alice)).text("calls"))

        assertEquals(HttpStatusCode.NoContent, uninstall(true).status)
        install(owner, registry, "1.0.0", listOf("storage"))
        assertEquals(HttpStatusCode.NotFound, hello(alice).status)
        turn(alice, true)
        assertEquals("1", parse(hello(alice)).text("calls"))
        assertNull(world.store.transaction { db ->
            db.prepareStatement("SELECT 1 FROM plugin_reader_choice WHERE principal_id='bob'").use { s -> s.executeQuery().use { if (it.next()) 1 else null } }
        })
        assertFalse(world.host.list().isEmpty())
    }
}
