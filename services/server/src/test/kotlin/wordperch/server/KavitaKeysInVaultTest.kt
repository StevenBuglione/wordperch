package wordperch.server

import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.install.Store
import wordperch.server.library.activeSource
import wordperch.server.install.verifier
import wordperch.server.library.LibrarySetup
import wordperch.server.library.ReaderFailure
import wordperch.server.library.initializeKey
import wordperch.server.library.readKey
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSecret
import wordperch.server.vault.VaultSlot
import java.net.InetSocketAddress
import java.nio.file.Files
import java.nio.file.Path
import java.security.GeneralSecurityException
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.io.path.isRegularFile
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

/**
 * Upgrading a server whose readers' Kavita keys are sealed in `library_reader` (#91): at start, the keys move into each
 * reader's vault, nothing of them is left in the database file, and sign-in, a paired TV and the catalog sync carry on
 * with the key read back from the vault. Every key is synthetic.
 */
class KavitaKeysInVaultTest {
    @get:Rule val directory = TemporaryFolder()

    private val readers = listOf(
        Triple("reader-one", 424242, "synthetic-key-424242-${"5eed".repeat(6)}"),
        Triple("reader-two", 515151, "synthetic-key-515151-${"b0a7".repeat(6)}"),
    )
    private val session = "a".repeat(43)
    private val tv = "c".repeat(43)

    /** A stand-in Kavita that knows only [keys], refuses any other, and records which key each request carried. */
    private class RecordingKavita(private val keys: Map<String, Int>) : AutoCloseable {
        private val http = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        val origin = "http://127.0.0.1:${http.address.port}"
        val requests = CopyOnWriteArrayList<Pair<String, String?>>()
        init {
            http.createContext("/") { exchange ->
                val key = exchange.requestHeaders.getFirst("x-api-key")
                val path = exchange.requestURI.path
                requests += path to key
                val id = keys[key]
                val (status, body) = if (key != null && id == null) 401 to "" else 200 to when (path) {
                    "/api/Account" -> """{"id":$id,"username":"reader-$id","kavitaVersion":"0.9.1.4","createdUtc":"2026-01-01T00:00:00Z","roles":["Download"]}"""
                    "/api/Library/libraries" -> """[{"id":1,"name":"Stories"}]"""
                    else -> "[]"
                }
                val bytes = body.encodeToByteArray()
                exchange.responseHeaders.add("Content-Type", "application/json")
                exchange.sendResponseHeaders(status, if (bytes.isEmpty()) -1 else bytes.size.toLong())
                exchange.responseBody.use { if (bytes.isNotEmpty()) it.write(bytes) }
            }
            http.start()
        }
        override fun close() = http.stop(0)
    }

    private fun bytesOf(directory: Path): ByteArray = Files.walk(directory).use { paths ->
        paths.filter { it.isRegularFile() }.toList().fold(ByteArray(0)) { all, file -> all + Files.readAllBytes(file) }
    }

    private fun contains(haystack: ByteArray, needle: ByteArray): Boolean =
        (0..haystack.size - needle.size).any { start -> needle.indices.all { haystack[start + it] == needle[it] } }

    @Test fun anUpgradeMovesEveryKeyIntoTheVaultAndReadingCarriesOn(): Unit = runBlocking {
        val root = directory.root.toPath()
        RecordingKavita(readers.associate { it.third to it.second }).use { kavita ->
            val state = root.resolve("state")
            val store = Store(state, root.resolve("assets"))
            val keyFile = root.resolve("key.tink").also(::initializeKey)
            val cipher = readKey(keyFile)
            fun setup() = LibrarySetup(store, keyFile, Files.createDirectories(root.resolve("staging")), true, false, 30, kavita.origin)

            // A server from before the vault: each key sealed in its reader row, with a session and a paired TV.
            val before = setup().also { it.load() }
            val source = store.dataSource.connection.use { checkNotNull(activeSource(it)) }
            before.active?.close()
            val sealed = HashMap<String, ByteArray>()
            store.transaction { db ->
                for ((id, upstream, key) in readers) {
                    sealed[id] = cipher.encrypt(key.encodeToByteArray(), "${source.id}/$id/$upstream".encodeToByteArray())
                    db.prepareStatement("""
                        INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active,upstream_created_utc)
                        VALUES(?,?,?,?,?,1,'2026-01-01T00:00:00Z')
                    """).use {
                        it.setString(1, id); it.setString(2, source.id); it.setInt(3, upstream); it.setString(4, "Reader $upstream")
                        it.setBytes(5, sealed[id]); it.executeUpdate()
                    }
                }
                db.prepareStatement("INSERT INTO reader_session VALUES(?,'reader-one',4000000000)").use { it.setBytes(1, verifier(session)); it.executeUpdate() }
                db.prepareStatement("INSERT INTO display_device VALUES('tv','reader-one','TV',?,4000000000)").use { it.setBytes(1, verifier(tv)); it.executeUpdate() }
            }

            // The upgraded server starts.
            val after = setup().also { it.load() }
            val library = checkNotNull(after.active)
            try {
                val vault = CredentialVault(store, { cipher })
                store.dataSource.connection.use { db ->
                    for ((id, upstream, key) in readers) {
                        val (moved, generation) = db.prepareStatement("SELECT key_in_vault,key_ciphertext FROM library_reader WHERE id=?").use {
                            it.setString(1, id)
                            it.executeQuery().use { rows -> rows.next(); (rows.getInt(1) == 1) to rows.getBytes(2) }
                        }
                        assertTrue(moved)
                        assertFalse(generation.contentEquals(sealed[id]))
                        // What's left in the row is not the key under any seal.
                        assertFailsWith<GeneralSecurityException> { cipher.decrypt(generation, "${source.id}/$id/$upstream".encodeToByteArray()) }
                        assertEquals(key, vault.use(id, VaultSlot.KAVITA, VaultSecret::reveal))
                    }
                    db.createStatement().executeQuery("SELECT principal_id,action,actor FROM credential_audit ORDER BY id").use {
                        val audit = buildList { while (it.next()) add(listOf(it.getString(1), it.getString(2), it.getString(3))) }
                        assertEquals(listOf(listOf("reader-one", "linked", "server"), listOf("reader-two", "linked", "server")), audit)
                    }
                    db.createStatement().execute("PRAGMA wal_checkpoint(TRUNCATE)")
                }
                // Neither the keys nor their old ciphertext remain anywhere in the database files.
                val files = bytesOf(state)
                for ((id, _, key) in readers) {
                    assertFalse(contains(files, key.encodeToByteArray()), "a Kavita key is on disk in plain text")
                    assertFalse(contains(files, sealed.getValue(id)), "the old sealed key is still on disk")
                }

                // The existing session reads through the vault, and the catalog sync uses the same key.
                kavita.requests.clear()
                val capabilities = library.readerCapabilities(session)
                assertTrue(capabilities.canBrowse)
                withTimeout(10_000) {
                    while (store.dataSource.connection.use { db ->
                        db.createStatement().executeQuery("SELECT finished_at FROM catalog_sync WHERE principal_id='reader-one'").use {
                            !(it.next() && it.getObject(1) != null)
                        }
                    }) delay(20)
                }
                val synced = kavita.requests.filter { it.first != "/api/Account" && it.first != "/api/Library/libraries" }
                assertTrue(synced.isNotEmpty(), "the catalog sync made no request")
                assertTrue(kavita.requests.all { it.second == readers[0].third }, "a request carried another key")

                // The paired TV still shows the reader's library.
                assertTrue(library.displayAuthors(tv).authors.isEmpty())
                // The owner's permission page reads the reader's libraries with the same key.
                assertEquals(listOf("Stories"), library.kavitaLibrariesOf("reader-two").map { it.name })

                // Signing in again with the same key keeps the reader and their link; no second copy is made.
                val token = library.signIn(readers[0].third, null)
                assertNotEquals(session, token)
                assertTrue(library.readerCapabilities(token).canBrowse)
                store.dataSource.connection.use { db ->
                    db.createStatement().executeQuery("SELECT count(*) FROM reader_credential WHERE principal_id='reader-one'").use {
                        it.next(); assertEquals(1, it.getInt(1))
                    }
                    db.createStatement().executeQuery("SELECT count(*) FROM credential_audit WHERE principal_id='reader-one'").use {
                        it.next(); assertEquals(1, it.getInt(1))
                    }
                }

                // A restart has nothing left to move.
                library.close()
                val again = setup().also { it.load() }
                assertTrue(checkNotNull(again.active).readerCapabilities(session).canBrowse)
                again.active?.close()
            } finally {
                runCatching { library.close() }
            }
        }
    }

    @Test fun aKeyKavitaRefusesAsksTheReaderToLinkAgain(): Unit = runBlocking {
        val root = directory.root.toPath()
        val keys = HashMap(readers.associate { it.third to it.second })
        RecordingKavita(keys).use { kavita ->
            val store = Store(root.resolve("state"), root.resolve("assets"))
            val keyFile = root.resolve("key.tink").also(::initializeKey)
            // This server admits new readers without an invitation.
            val setup = LibrarySetup(store, keyFile, Files.createDirectories(root.resolve("staging")), true, true, 30, kavita.origin)
                .also { it.load() }
            val library = checkNotNull(setup.active)
            try {
                val first = library.signIn(readers[0].third, null)
                val vault = CredentialVault(store, { readKey(keyFile) })
                val principal = library.readerId(first)
                assertEquals("linked", vault.statuses(principal).single().state)

                // Kavita stops accepting the key.
                keys.remove(readers[0].third)
                assertFailsWith<Exception> { library.readerCapabilities(first) }
                assertEquals("needs_relink", vault.statuses(principal).single().state)
                assertEquals("sign_in_required", assertFailsWith<ReaderFailure> { library.readerCapabilities(first) }.reason)

                // Signing in again with a key Kavita accepts for the same account relinks it.
                val replacement = "synthetic-key-424242-${"f00d".repeat(6)}"
                keys[replacement] = 424242
                val second = library.signIn(replacement, null)
                assertEquals(principal, library.readerId(second))
                assertEquals("linked", vault.statuses(principal).single().state)
                assertEquals(replacement, vault.use(principal, VaultSlot.KAVITA, VaultSecret::reveal))
                assertTrue(library.readerCapabilities(second).canBrowse)

                // From Settings: a key for another Kavita account is refused, one Kavita refuses is invalid, and a new key
                // for the same account replaces the link under the same handle.
                val handle = vault.statuses(principal).single().handle
                assertEquals("upstream_identity_changed",
                    assertFailsWith<ReaderFailure> { library.relinkKavita(second, readers[1].third) }.reason)
                assertEquals("invalid_credential",
                    assertFailsWith<ReaderFailure> { library.relinkKavita(second, "synthetic-key-424242-unknown") }.reason)
                val third = "synthetic-key-424242-${"cafe".repeat(6)}"
                keys[third] = 424242
                library.relinkKavita(second, third)
                assertEquals(handle, vault.statuses(principal).single().handle)
                assertEquals(third, vault.use(principal, VaultSlot.KAVITA, VaultSecret::reveal))
                assertTrue(library.readerCapabilities(second).canBrowse)

                // Removing it signs the reader out; signing in again links it anew.
                library.unlinkKavita(second, handle)
                assertTrue(vault.statuses(principal).isEmpty())
                assertEquals("sign_in_required", assertFailsWith<ReaderFailure> { library.readerCapabilities(second) }.reason)
                assertTrue(library.readerCapabilities(library.signIn(third, null)).canBrowse)
            } finally {
                library.close()
            }
        }
    }
}
