package wordperch.server

import com.google.crypto.tink.Aead
import com.google.crypto.tink.InsecureSecretKeyAccess
import com.google.crypto.tink.KeyStatus
import com.google.crypto.tink.KeysetHandle
import com.google.crypto.tink.TinkProtoKeysetFormat
import com.google.crypto.tink.aead.AeadConfig2026
import com.google.crypto.tink.aead.AesGcmParameters
import com.google.crypto.tink.proto.Keyset
import com.google.crypto.tink.proto.OutputPrefixType
import com.google.protobuf.ExtensionRegistryLite
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.automation.WebhookTarget
import wordperch.server.install.Store
import wordperch.server.install.secretToken
import wordperch.server.install.verifier
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.memberLinkContext
import wordperch.server.library.readKey
import wordperch.server.plugins.PluginSignatures
import wordperch.server.push.PushMessage
import wordperch.server.push.WebPush
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSlot
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import java.security.GeneralSecurityException
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.Signature
import java.security.interfaces.ECPrivateKey
import java.security.interfaces.ECPublicKey
import java.util.Base64
import java.util.HexFormat
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlin.test.fail

/**
 * The cryptography vectors the Rust server is checked against (#263): `tests/fixtures/crypto/vectors.json`. Every key
 * in it is a throwaway made for the fixture by the real Kotlin code path; no real installation key is ever read.
 *
 * This test checks that the committed vectors still decrypt and verify in Kotlin, both the ones Kotlin made and the
 * ones the Rust crate made (`rust`), so neither side can drift. To make the Kotlin vectors again, run it with
 * `-Pwordperch.test.writeCryptoVectors=true`, then make the Rust ones again; see `docs/contributing/rust.md`.
 */
class CryptoVectorsTest {
    @get:Rule val directory = TemporaryFolder()

    private val fixture = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/crypto/vectors.json")
    private val config = AeadConfig2026.get()
    private val b64 = Base64.getEncoder()
    private val unb64 = Base64.getDecoder()
    private val hex = HexFormat.of()

    @Test fun `the committed vectors decrypt and verify in Kotlin`() {
        if (System.getProperty("wordperch.test.writeCryptoVectors") == "true") write()
        val vectors = Json.parseToJsonElement(Files.readString(fixture)).jsonObject
        val key = keyFile(unb64.decode(vectors.text("keyset")))
        val aead = readKey(key)
        checkAead(aead, vectors.getValue("aead").jsonArray)
        checkVault(aead, vectors.getValue("vault").jsonObject)
        checkRotation(vectors.getValue("rotation").jsonObject)
        checkLegacy(vectors.getValue("legacy").jsonObject)
        checkDigests(vectors)

        val rust = vectors["rust"]?.jsonObject
            ?: fail("vectors.json has no `rust` section: make the Rust vectors again (docs/contributing/rust.md)")
        checkAead(aead, rust.getValue("aead").jsonArray)
        checkVault(aead, rust.getValue("vault").jsonObject)
        checkRotation(rust.getValue("rotation").jsonObject, keyset = vectors.getValue("rotation").jsonObject.text("keyset"))
    }

    /**
     * The agent runtime's names and the study seals (`tests/fixtures/crypto/agents.json`, #268): each reader's volume
     * name for a provider under fixed volume keys ([AgentRuntime.volumeName]), and [StudyOperations.seal] under a fixed
     * key with the exact JSON it signs. Everything here is deterministic; with the other Intelligence vectors,
     * `-Pwordperch.test.writeIntelligenceVectors=true` writes the file again (writeCryptoVectors would remake vectors.json).
     */
    @Test fun `the agent volume names and study seals match Kotlin`() {
        val file = fixture.resolveSibling("agents.json")
        val keys = listOf(ByteArray(16) { it.toByte() }, ByteArray(32) { (0xa0 + it).toByte() })
        val readers = listOf("alice", "Bob Ö", "", "a\u0000b", "📚 reader", "x".repeat(200))
        val vectors = buildJsonObject {
            putJsonArray("volumeNames") {
                for (key in keys) {
                    val runtime = wordperch.intelligence.sandbox.AgentRuntime(wordperch.intelligence.sandbox.EngineStatus.Unavailable("none"), key)
                    for (provider in listOf("claude", "codex", "opencode", "agy2", "Bad", "open-code", "")) for (reader in readers) addJsonObject {
                        put("key", hex.formatHex(key)); put("provider", provider); put("reader", reader)
                        runCatching { runtime.volumeName(provider, reader) }
                            .onSuccess { put("name", it) }.onFailure { put("refused", it.message) }
                    }
                }
            }
            val sealKey = ByteArray(32) { (31 - it).toByte() }
            put("sealKey", hex.formatHex(sealKey))
            putJsonArray("seals") {
                for (fields in SEAL_FIELDS) addJsonObject {
                    putJsonArray("fields") { fields.forEach { add(kotlinx.serialization.json.JsonPrimitive(it)) } }
                    put("signed", Json.encodeToString(fields))
                    put("seal", wordperch.server.intelligence.StudyOperations.seal(javax.crypto.spec.SecretKeySpec(sealKey, "HmacSHA256"), fields))
                }
            }
        }
        val bytes = (IntelligenceVectors.render(vectors, "") + "\n").encodeToByteArray()
        if (System.getProperty("wordperch.test.writeIntelligenceVectors") == "true") Files.write(file, bytes)
        assertTrue(Files.exists(file) && Files.readAllBytes(file).contentEquals(bytes),
            "tests/fixtures/crypto/agents.json is not what Kotlin answers now: run this test with -Pwordperch.test.writeIntelligenceVectors=true")
    }

    /**
     * Web Push (`tests/fixtures/crypto/webpush.json`, #267): messages Kotlin encrypted with recorded throwaway sender keys
     * and salts, which must encrypt to the same bytes again, VAPID tokens, topics, keys and decodings; and the `rust`
     * section's messages and tokens, which Kotlin must open and verify. Every value is deterministic or checked by
     * verifying, never by the bytes of a random signature, so a JDK update can't change the outcome.
     */
    @Test fun `the committed Web Push vectors match Kotlin`() {
        if (System.getProperty("wordperch.test.writePushVectors") == "true") writePush()
        val vectors = Json.parseToJsonElement(Files.readString(pushFixture)).jsonObject
        for (entry in vectors.getValue("messages").jsonArray.map { it.jsonObject }) {
            val sender = WebPush.keys(WebPush.unb64(entry.text("senderPublic")), WebPush.unb64(entry.text("senderPrivate")))
            val body = WebPush.encrypt(WebPush.unb64(entry.text("plaintext")), WebPush.unb64(entry.text("uaPublic")),
                WebPush.unb64(entry.text("auth")), sender, WebPush.unb64(entry.text("salt")))
            assertEquals(entry.text("body"), WebPush.b64(body), entry.text("use"))
            assertOpens(entry, entry.text("body"))
        }
        for (entry in vectors.getValue("contentKeys").jsonArray.map { it.jsonObject }) {
            val (cek, nonce) = WebPush.contentKeys(WebPush.unb64(entry.text("shared")), WebPush.unb64(entry.text("auth")),
                WebPush.unb64(entry.text("uaPublic")), WebPush.unb64(entry.text("asPublic")), WebPush.unb64(entry.text("salt")))
            assertEquals(entry.text("cek"), WebPush.b64(cek)); assertEquals(entry.text("nonce"), WebPush.b64(nonce))
        }
        val vapid = vectors.getValue("vapid").jsonObject
        val keys = WebPush.keys(WebPush.unb64(vapid.text("public")), WebPush.unb64(vapid.text("private")))
        for (entry in vapid.getValue("tokens").jsonArray.map { it.jsonObject }) checkVapid(entry, keys)
        for (entry in vectors.getValue("topics").jsonArray.map { it.jsonObject }) assertEquals(entry.text("topic"), pushTopic(entry.text("id")))
        for (entry in vectors.getValue("publicKeys").jsonArray.map { it.jsonObject }) {
            assertEquals(entry.getValue("valid").jsonPrimitive.boolean, runCatching { WebPush.publicKey(WebPush.unb64(entry.text("key"))) }.isSuccess, entry.text("key"))
        }
        for (entry in vectors.getValue("decodings").jsonArray.map { it.jsonObject }) {
            val decoded = runCatching { WebPush.unb64(entry.text("text")) }.getOrNull()?.let(hex::formatHex)
            assertEquals(entry["hex"]?.jsonPrimitive?.contentOrNullText(), decoded, entry.text("text"))
        }
        for (entry in vectors.getValue("pushMessages").jsonArray.map { it.jsonObject }) {
            val message = Json.decodeFromString(PushMessage.serializer(), entry.text("json"))
            assertEquals(entry.text("json"), pushJson.encodeToString(PushMessage.serializer(), message))
        }
        val rust = vectors["rust"]?.jsonObject
            ?: fail("webpush.json has no `rust` section: make the Rust vectors again (docs/contributing/rust.md)")
        for (entry in rust.getValue("messages").jsonArray.map { it.jsonObject }) assertOpens(entry, entry.text("body"))
        for (entry in rust.getValue("tokens").jsonArray.map { it.jsonObject }) checkVapid(entry, keys)
    }

    private val pushFixture = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/crypto/webpush.json")
    /** PushSender's message encoding. */
    private val pushJson = Json { encodeDefaults = false }

    private fun kotlinx.serialization.json.JsonPrimitive.contentOrNullText(): String? = if (this is kotlinx.serialization.json.JsonNull) null else content

    /** The device's side: the recorded device keys open the message to the recorded plaintext. */
    private fun assertOpens(entry: JsonObject, body: String) {
        val device = WebPush.keys(WebPush.unb64(entry.text("uaPublic")), WebPush.unb64(entry.text("uaPrivate")))
        assertEquals(entry.text("plaintext"), WebPush.b64(WebPush.decrypt(WebPush.unb64(body), device, WebPush.unb64(entry.text("auth")))))
    }

    /** A push service's side: the token's claims are the ones Kotlin writes and its signature verifies under the key it names. */
    private fun checkVapid(entry: JsonObject, keys: java.security.KeyPair) {
        val header = entry.text("header")
        val made = WebPush.vapid(keys, entry.text("audience"), entry.text("subject"), entry.text("now").toLong())
        val signed = { h: String -> h.substringAfter("vapid t=").substringBeforeLast(".") }
        assertEquals(signed(made), signed(header))
        assertEquals(made.substringAfter(", k="), header.substringAfter(", k="))
        val raw = WebPush.unb64(header.substringAfter("vapid t=").substringBefore(", k=").substringAfterLast("."))
        assertEquals(64, raw.size)
        fun der(part: ByteArray): ByteArray { val v = java.math.BigInteger(1, part).toByteArray(); return byteArrayOf(2, v.size.toByte()) + v }
        val body = der(raw.copyOfRange(0, 32)) + der(raw.copyOfRange(32, 64))
        val signature = byteArrayOf(0x30, body.size.toByte()) + body
        val key = WebPush.publicKey(WebPush.unb64(header.substringAfter(", k=")))
        assertTrue(Signature.getInstance("SHA256withECDSA").run { initVerify(key); update(signed(header).encodeToByteArray()); verify(signature) }, header)
    }

    /** PushSender.topic. */
    private fun pushTopic(id: String) = WebPush.b64(MessageDigest.getInstance("SHA-256").digest(id.encodeToByteArray())).take(32)

    private fun writePush() {
        val random = SecureRandom()
        fun bytes(size: Int) = ByteArray(size).also(random::nextBytes)
        fun raw(keys: java.security.KeyPair) = WebPush.raw(keys.public as ECPublicKey) to WebPush.raw(keys.private as ECPrivateKey)
        val vapid = WebPush.newKeys()
        val vectors = buildJsonObject {
            put("note", "Every key here is a THROWAWAY made for this fixture by WordPerch's Kotlin code (push/WebPush.kt); the RFC 8291 " +
                "example is the RFC's own. Made by CryptoVectorsTest; the `rust` section by the wordperch-crypto crate. See docs/contributing/rust.md.")
            putJsonArray("messages") {
                val rfc = WebPush.unb64("V2hlbiBJIGdyb3cgdXAsIEkgd2FudCB0byBiZSBhIHdhdGVybWVsb24")
                addJsonObject {
                    put("use", "RFC 8291 appendix A")
                    put("plaintext", WebPush.b64(rfc))
                    put("uaPublic", "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4")
                    put("uaPrivate", "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94")
                    put("auth", "BTBZMqHH6r4Tts7J_aSIgg")
                    put("senderPublic", "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8")
                    put("senderPrivate", "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw")
                    put("salt", "DGv6ra1nlYgDCS1FRnbzlw")
                    put("body", WebPush.b64(WebPush.encrypt(rfc, WebPush.unb64("BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4"),
                        WebPush.unb64("BTBZMqHH6r4Tts7J_aSIgg"), WebPush.keys(WebPush.unb64("BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8"),
                        WebPush.unb64("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw")), WebPush.unb64("DGv6ra1nlYgDCS1FRnbzlw"))))
                }
                val test = pushJson.encodeToString(PushMessage.serializer(), PushMessage("test-1700000000", "test", "Alerts work on Pixel 8",
                    "News from your server will arrive here, even while WordPerch is closed.", null, 1_700_000_000))
                for ((use, plain) in listOf(
                    "a test message" to test.encodeToByteArray(),
                    "empty" to ByteArray(0),
                    "the largest message" to bytes(WebPush.MAX_PLAINTEXT),
                    "text that isn't ASCII" to "Dune ist da ✓ — „neu“".encodeToByteArray(),
                )) addJsonObject {
                    val (uaPublic, uaPrivate) = raw(WebPush.newKeys())
                    val sender = WebPush.newKeys()
                    val (senderPublic, senderPrivate) = raw(sender)
                    val auth = bytes(16); val salt = bytes(16)
                    put("use", use); put("plaintext", WebPush.b64(plain))
                    put("uaPublic", WebPush.b64(uaPublic)); put("uaPrivate", WebPush.b64(uaPrivate)); put("auth", WebPush.b64(auth))
                    put("senderPublic", WebPush.b64(senderPublic)); put("senderPrivate", WebPush.b64(senderPrivate)); put("salt", WebPush.b64(salt))
                    put("body", WebPush.b64(WebPush.encrypt(plain, uaPublic, auth, sender, salt)))
                }
            }
            putJsonArray("contentKeys") {
                addJsonObject {
                    val shared = bytes(32); val auth = bytes(16); val salt = bytes(16)
                    val ua = WebPush.raw(WebPush.newKeys().public as ECPublicKey); val sender = WebPush.raw(WebPush.newKeys().public as ECPublicKey)
                    val (cek, nonce) = WebPush.contentKeys(shared, auth, ua, sender, salt)
                    put("shared", WebPush.b64(shared)); put("auth", WebPush.b64(auth)); put("uaPublic", WebPush.b64(ua))
                    put("asPublic", WebPush.b64(sender)); put("salt", WebPush.b64(salt)); put("cek", WebPush.b64(cek)); put("nonce", WebPush.b64(nonce))
                }
            }
            putJsonObject("vapid") {
                val (public, private) = raw(vapid)
                put("public", WebPush.b64(public)); put("private", WebPush.b64(private))
                putJsonArray("tokens") {
                    for ((audience, subject, now) in listOf(
                        Triple("https://fcm.googleapis.com", "mailto:wordperch@localhost", 1_700_000_000L),
                        Triple("http://192.168.1.20:8080", "https://books.example.org", 0L),
                        Triple("https://push.example:4443", "mailto:\"Owner\" <owner@example.org>\u0001", 1_765_000_000L),
                    )) addJsonObject {
                        put("audience", audience); put("subject", subject); put("now", now.toString())
                        put("header", WebPush.vapid(vapid, audience, subject, now))
                    }
                }
            }
            putJsonArray("topics") {
                for (id in listOf("test-1700000000", "inbox-1700000123", "book:7f9c", "", "ünïcödé ✓"))
                    addJsonObject { put("id", id); put("topic", pushTopic(id)) }
            }
            putJsonArray("publicKeys") {
                val good = WebPush.raw(WebPush.newKeys().public as ECPublicKey)
                val p = hex.parseHex("ffffffff00000001000000000000000000000000ffffffffffffffffffffffff")
                fun key(bytes: ByteArray) = addJsonObject { put("key", WebPush.b64(bytes)); put("valid", runCatching { WebPush.publicKey(bytes) }.isSuccess) }
                key(good)
                key(good.copyOf().also { it[64] = (it[64].toInt() xor 1).toByte() })
                key(good.copyOf().also { it[0] = 2 })
                key(good.copyOf(64))
                key(byteArrayOf(4) + p + good.copyOfRange(33, 65))
                key(byteArrayOf(4) + ByteArray(32) + good.copyOfRange(33, 65))
                key(ByteArray(65).also { it[0] = 4 })
            }
            putJsonArray("decodings") {
                for (text in listOf("AQ", "AQ==", " AQ \n", "AR", "A", "A+", "A/", "-_8", "AQ=A", "", "\u2003AQ\u2003", "AQ\u001f"))
                    addJsonObject { put("text", text); put("hex", runCatching { WebPush.unb64(text) }.getOrNull()?.let(hex::formatHex)) }
            }
            putJsonArray("pushMessages") {
                for (message in listOf(
                    PushMessage("test-1700000000", "test", "Alerts work on Pixel", "News from your server will arrive here, even while WordPerch is closed.", null, 1_700_000_000),
                    PushMessage("book-7f9c", "book", "“Dune” is in your library", "Frank Herbert \"quoted\" \\ \u0007", "7f9c", 1_700_000_001),
                    PushMessage("inbox-1700000002", "inbox", "4 new things in your Inbox", "</script> ✓", null, 1_700_000_002),
                )) addJsonObject { put("json", pushJson.encodeToString(PushMessage.serializer(), message)) }
            }
        }
        Files.createDirectories(pushFixture.parent)
        Files.writeString(pushFixture, Json { prettyPrint = true; prettyPrintIndent = "  " }.encodeToString(JsonObject.serializer(), vectors) + "\n")
    }

    // Checks

    private fun checkAead(aead: Aead, entries: JsonArray) {
        assertTrue(entries.isNotEmpty())
        for (entry in entries.map { it.jsonObject }) {
            val plain = aead.decrypt(unb64.decode(entry.text("ciphertext")), entry.text("aad").encodeToByteArray())
            assertContentEquals(unb64.decode(entry.text("plaintext")), plain, entry.text("use"))
            assertEquals(aad(entry.text("use"), entry.getValue("context").jsonObject), entry.text("aad"), entry.text("use"))
        }
    }

    /** Puts the recorded rows in a fresh database and opens each secret through [CredentialVault] itself. */
    private fun checkVault(aead: Aead, vault: JsonObject) {
        val principal = vault.text("principal")
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.transaction { db ->
            val source = installSource(db, 1, "http://127.0.0.1:9", null)
            db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,?,?,?,X'00',1)").use {
                it.setString(1, principal); it.setString(2, source.id); it.setString(3, "1"); it.setString(4, "Reader"); it.executeUpdate()
            }
            db.prepareStatement("INSERT INTO reader_vault_key VALUES(?,?,0)").use {
                it.setString(1, principal); it.setBytes(2, unb64.decode(vault.text("wrappedKey"))); it.executeUpdate()
            }
            for (secret in vault.getValue("secrets").jsonArray.map { it.jsonObject }) {
                val slot = assertNotNullSlot(secret)
                db.prepareStatement("""
                    INSERT INTO reader_credential(handle,principal_id,kind,provider,method,ciphertext,state,created_at,updated_at)
                    VALUES(?,?,?,?,?,?,'linked',0,0)
                """).use {
                    it.setString(1, secret.text("handle")); it.setString(2, principal); it.setString(3, slot.kind)
                    it.setString(4, slot.provider); it.setString(5, slot.method); it.setBytes(6, unb64.decode(secret.text("ciphertext")))
                    it.executeUpdate()
                }
            }
        }
        assertContentEquals(unb64.decode(vault.text("dataKey")),
            aead.decrypt(unb64.decode(vault.text("wrappedKey")), "wordperch.vault-key/v1/$principal".encodeToByteArray()))
        val credentials = CredentialVault(store, { aead })
        for (secret in vault.getValue("secrets").jsonArray.map { it.jsonObject }) {
            assertEquals(secret.text("secret"), credentials.peek(principal, assertNotNullSlot(secret))?.reveal())
        }
    }

    private fun assertNotNullSlot(secret: JsonObject): VaultSlot =
        VaultSlot.of(secret.text("kind"), secret.text("provider")) ?: fail("unknown slot ${secret.text("kind")}/${secret.text("provider")}")

    private fun checkRotation(rotation: JsonObject, keyset: String = rotation.text("keyset")) {
        val aead = TinkProtoKeysetFormat.parseKeyset(unb64.decode(keyset), InsecureSecretKeyAccess.get(), config)
            .getPrimitive(config, Aead::class.java)
        for (entry in rotation.getValue("ciphertexts").jsonArray.map { it.jsonObject }) {
            val sealed = unb64.decode(entry.text("ciphertext"))
            val aad = entry.text("aad").encodeToByteArray()
            if (entry.getValue("opens").jsonPrimitive.boolean) {
                assertContentEquals(unb64.decode(entry.text("plaintext")), aead.decrypt(sealed, aad), entry.text("key"))
            } else {
                assertFailsWith<GeneralSecurityException>(entry.text("key")) { aead.decrypt(sealed, aad) }
            }
        }
    }

    private fun checkLegacy(legacy: JsonObject) {
        val aead = TinkProtoKeysetFormat.parseKeyset(unb64.decode(legacy.text("keyset")), InsecureSecretKeyAccess.get(), config)
            .getPrimitive(config, Aead::class.java)
        assertContentEquals(unb64.decode(legacy.text("plaintext")),
            aead.decrypt(unb64.decode(legacy.text("ciphertext")), legacy.text("aad").encodeToByteArray()))
    }

    private fun checkDigests(vectors: JsonObject) {
        for (entry in vectors.getValue("verifiers").jsonArray.map { it.jsonObject })
            assertEquals(entry.text("sha256"), hex.formatHex(verifier(entry.text("token"))), entry.text("use"))
        for (entry in vectors.getValue("webhookSignatures").jsonArray.map { it.jsonObject })
            assertEquals(entry.text("signature"), WebhookTarget.signature(entry.text("secret").encodeToByteArray(), entry.text("timestamp"), entry.text("body")))
        for (entry in vectors.getValue("pluginKeyIds").jsonArray.map { it.jsonObject })
            assertEquals(entry.text("keyId"), PluginSignatures.keyId(unb64.decode(entry.text("publicKey"))))
        for (entry in vectors.getValue("pkceChallenges").jsonArray.map { it.jsonObject })
            assertEquals(entry.text("challenge"), pkce(entry.text("verifier")))
        for (entry in vectors.getValue("turnTokenDigests").jsonArray.map { it.jsonObject })
            assertEquals(entry.text("digest"), turnDigest(entry.text("token")))
        for (entry in vectors.getValue("automationFolders").jsonArray.map { it.jsonObject })
            assertEquals(entry.text("folder"), automationFolder(entry.text("principal")))
    }

    // The associated data each use of the installation key builds, as the Kotlin sources build it.

    private fun aad(use: String, context: JsonObject): String {
        fun c(name: String) = context.text(name)
        return when (use) {
            // CredentialVault.keyContext
            "vault-key" -> "wordperch.vault-key/v1/${c("principal")}"
            // AutomationService.context
            "automation-secret" -> "wordperch.automation-secret/v1/${c("principal")}/${c("automation")}"
            // LibrarySource.memberLinkContext
            "library-member-link" -> memberLinkContext(c("connection")).decodeToString()
            // ProviderSessions.context, sealed through Library's TokenSeal
            "oidc-refresh-token" -> "wordperch.oidc-refresh/${c("signIn")}"
            // IdentitySetup.SECRET_CONTEXT
            "oidc-client-secret" -> "wordperch.server-secret/v1/oidc.client_secret"
            // Library.vapidKeys
            "push-vapid-private-key" -> "wordperch.push.vapid"
            // Library.scope: a reader's Kavita key sealed in library_reader.key_ciphertext before the vault
            "kavita-key" -> "${c("connection")}/${c("reader")}/${c("upstream")}"
            // Library.cursorContext
            "catalog-cursor" -> "catalog/${c("connection")}/${c("reader")}/${c("holder")}/${c("query")}"
            else -> fail("unknown use $use")
        }
    }

    // Derivations whose Kotlin functions are private, written out as the sources write them.

    /** OpenIdConnect.authorization: the PKCE S256 challenge. */
    private fun pkce(verifier: String) = Base64.getUrlEncoder().withoutPadding()
        .encodeToString(MessageDigest.getInstance("SHA-256").digest(verifier.toByteArray(Charsets.US_ASCII)))

    /** TurnTokens.digest: the in-memory key of a turn token. */
    private fun turnDigest(token: String) = hex.formatHex(MessageDigest.getInstance("SHA-256").digest(token.encodeToByteArray()))

    /** Targets.kt MarkdownTarget.folder: a reader's own folder under the automation root. */
    private fun automationFolder(principal: String) =
        hex.formatHex(MessageDigest.getInstance("SHA-256").digest(principal.encodeToByteArray())).take(16)

    // Writing the Kotlin vectors

    private fun keyFile(contents: ByteArray): Path {
        val path = directory.newFolder().toPath().resolve("throwaway.tink")
        Files.write(path, contents)
        Files.setPosixFilePermissions(path, PosixFilePermissions.fromString("rw-------"))
        return path
    }

    @OptIn(ExperimentalSerializationApi::class)
    private fun write() {
        val random = SecureRandom()
        fun bytes(size: Int) = ByteArray(size).also(random::nextBytes)
        val keyPath = directory.newFolder().toPath().resolve("throwaway.tink")
        initializeKey(keyPath)
        val aead = readKey(keyPath)

        fun JsonObjectBuilder.sealed(use: String, plain: ByteArray, context: Map<String, String>) {
            val aad = aad(use, JsonObject(context.mapValues { kotlinx.serialization.json.JsonPrimitive(it.value) }))
            put("use", use)
            putJsonObject("context") { context.forEach { (k, v) -> put(k, v) } }
            put("aad", aad)
            put("plaintext", b64.encodeToString(plain))
            put("ciphertext", b64.encodeToString(aead.encrypt(plain, aad.encodeToByteArray())))
        }

        val session = secretToken()
        val vectors = buildJsonObject {
            put("note", "Every key here is a THROWAWAY made for this fixture by WordPerch's Kotlin code. None was ever used by an " +
                "installation. Made by CryptoVectorsTest; the `rust` section by the wordperch-crypto crate. See docs/contributing/rust.md.")
            put("keyset", b64.encodeToString(Files.readAllBytes(keyPath)))
            putJsonArray("aead") {
                addJsonObject { sealed("vault-key", bytes(32), mapOf("principal" to "reader-a")) }
                addJsonObject { sealed("automation-secret", ("whsec_" + secretToken()).encodeToByteArray(),
                    mapOf("principal" to "reader-a", "automation" to "6f1c2a8e-3d47-4b1e-9a55-0c2f7e9b1d33")) }
                addJsonObject { sealed("library-member-link", "{\"key\":\"synthetic\"}".encodeToByteArray(), mapOf("connection" to "member-k2")) }
                addJsonObject { sealed("oidc-refresh-token", "synthetic-refresh-token".encodeToByteArray(), mapOf("signIn" to "sign-in-7")) }
                addJsonObject { sealed("oidc-client-secret", "synthetic client secret ✓".encodeToByteArray(), emptyMap()) }
                addJsonObject { sealed("push-vapid-private-key", bytes(32), emptyMap()) }
                addJsonObject { sealed("kavita-key", "synthetic-kavita-key".encodeToByteArray(),
                    mapOf("connection" to "c0a8f5e2-1111-4222-8333-944455556666", "reader" to "reader-a", "upstream" to "12")) }
                addJsonObject { sealed("catalog-cursor", "2:1700000900".encodeToByteArray(), mapOf("connection" to "c0a8f5e2-1111-4222-8333-944455556666",
                    "reader" to "reader-a", "holder" to hex.formatHex(verifier(session)), "query" to "series=4&sort=title")) }
                addJsonObject { sealed("catalog-cursor", ByteArray(0), mapOf("connection" to "c0a8f5e2-1111-4222-8333-944455556666",
                    "reader" to "reader-a", "holder" to "app", "query" to "")) }
            }
            put("vault", vaultVectors(aead, "reader-a"))
            put("rotation", rotation(random))
            put("legacy", legacy(random))
            putJsonArray("verifiers") {
                for ((use, token) in listOf(
                    "reader or owner session" to session,
                    "API key" to "wpk_" + secretToken(),
                    "agent token" to "wpa_" + secretToken(),
                    "reading app password" to "synthetic app password",
                    "display pairing code" to "BCDF2345",
                    "empty" to "",
                    "not ASCII" to "Pässwörd ✓",
                )) addJsonObject { put("use", use); put("token", token); put("sha256", hex.formatHex(verifier(token))) }
            }
            putJsonArray("turnTokenDigests") {
                val token = "wpt_" + secretToken()
                addJsonObject { put("token", token); put("digest", turnDigest(token)) }
            }
            putJsonArray("webhookSignatures") {
                for (body in listOf("{\"id\":\"evt-1\",\"kind\":\"book.finished\"}", "")) addJsonObject {
                    val secret = "whsec_" + secretToken()
                    put("secret", secret); put("timestamp", "1700000000"); put("body", body)
                    put("signature", WebhookTarget.signature(secret.encodeToByteArray(), "1700000000", body))
                }
            }
            putJsonArray("pkceChallenges") {
                // RFC 7636 appendix B, then one made by the server's own token generator.
                for (verifier in listOf("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk", secretToken()))
                    addJsonObject { put("verifier", verifier); put("challenge", pkce(verifier)) }
            }
            putJsonArray("pluginKeyIds") {
                val key = bytes(32)
                addJsonObject { put("publicKey", b64.encodeToString(key)); put("keyId", PluginSignatures.keyId(key)) }
            }
            putJsonArray("automationFolders") {
                for (principal in listOf("reader-a", "owner")) addJsonObject { put("principal", principal); put("folder", automationFolder(principal)) }
            }
        }
        Files.createDirectories(fixture.parent)
        Files.writeString(fixture, Json { prettyPrint = true; prettyPrintIndent = "  " }.encodeToString(JsonObject.serializer(), vectors) + "\n")
    }

    /** A reader's data key wrapped and two secrets sealed by [CredentialVault.link] itself, read back from the database. */
    private fun vaultVectors(aead: Aead, principal: String): JsonObject {
        val root = directory.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.transaction { db ->
            val source = installSource(db, 1, "http://127.0.0.1:9", null)
            db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,?,'1','Reader',X'00',1)").use {
                it.setString(1, principal); it.setString(2, source.id); it.executeUpdate()
            }
        }
        val vault = CredentialVault(store, { aead })
        val secrets = listOf(VaultSlot.OPENROUTER to "sk-or-v1-synthetic-" + "5eed".repeat(12), VaultSlot.KAVITA to "synthetic-kavita-auth-key")
        for ((slot, secret) in secrets) vault.link(principal, slot, secret)
        return store.dataSource.connection.use { db ->
            val wrapped = db.prepareStatement("SELECT wrapped_key FROM reader_vault_key WHERE principal_id=?").use {
                it.setString(1, principal); it.executeQuery().use { r -> r.next(); r.getBytes(1) }
            }
            buildJsonObject {
                put("principal", principal)
                put("wrappedKey", b64.encodeToString(wrapped))
                put("dataKey", b64.encodeToString(aead.decrypt(wrapped, "wordperch.vault-key/v1/$principal".encodeToByteArray())))
                putJsonArray("secrets") {
                    for ((slot, secret) in secrets) db.prepareStatement("SELECT handle,ciphertext FROM reader_credential WHERE principal_id=? AND kind=? AND provider=?").use {
                        it.setString(1, principal); it.setString(2, slot.kind); it.setString(3, slot.provider)
                        it.executeQuery().use { r ->
                            r.next()
                            addJsonObject {
                                put("handle", r.getString(1)); put("kind", slot.kind); put("provider", slot.provider)
                                put("secret", secret); put("ciphertext", b64.encodeToString(r.getBytes(2)))
                            }
                        }
                    }
                }
            }
        }
    }

    /**
     * A rotated keyset: a TINK primary, a raw (NO_PREFIX) key, a CRUNCHY AES-128 key and a disabled TINK key, with a
     * ciphertext from each. Only the disabled key's must fail to open.
     */
    private fun rotation(random: SecureRandom): JsonObject {
        fun params(size: Int, variant: AesGcmParameters.Variant) =
            AesGcmParameters.builder().setKeySizeBytes(size).setIvSizeBytes(12).setTagSizeBytes(16).setVariant(variant).build()
        val keys = listOf(
            Triple("tink-primary", params(32, AesGcmParameters.Variant.TINK), KeyStatus.ENABLED),
            Triple("raw", params(32, AesGcmParameters.Variant.NO_PREFIX), KeyStatus.ENABLED),
            Triple("crunchy-aes128", params(16, AesGcmParameters.Variant.CRUNCHY), KeyStatus.ENABLED),
            Triple("tink-disabled", params(32, AesGcmParameters.Variant.TINK), KeyStatus.DISABLED),
        )
        val builder = KeysetHandle.newBuilder().setConfiguration(config)
        for ((index, key) in keys.withIndex()) {
            val entry = KeysetHandle.generateEntryFromParameters(key.second).withRandomId().setStatus(key.third)
            builder.addEntry(if (index == 0) entry.makePrimary() else entry)
        }
        val handle = builder.build()
        return buildJsonObject {
            put("keyset", b64.encodeToString(TinkProtoKeysetFormat.serializeKeyset(handle, InsecureSecretKeyAccess.get(), config)))
            putJsonArray("ciphertexts") {
                for (index in keys.indices) {
                    val entry = handle.getAt(index)
                    val alone = KeysetHandle.newBuilder().setConfiguration(config)
                        .addEntry(KeysetHandle.importKey(entry.key).withFixedId(entry.id).makePrimary()).build()
                        .getPrimitive(config, Aead::class.java)
                    val plain = ByteArray(1 + index * 7).also(random::nextBytes)
                    val aad = "rotation/${keys[index].first}"
                    addJsonObject {
                        put("key", keys[index].first); put("keyId", entry.id.toUInt().toLong()); put("aad", aad)
                        put("plaintext", b64.encodeToString(plain))
                        put("ciphertext", b64.encodeToString(alone.encrypt(plain, aad.encodeToByteArray())))
                        put("opens", keys[index].third == KeyStatus.ENABLED)
                    }
                }
            }
        }
    }

    /**
     * Tink reads a LEGACY output prefix on an AES-GCM key as CRUNCHY: a `0x00` byte and the key ID. Kotlin never writes
     * one, but a keyset could hold one, so the fixture has a CRUNCHY key relabelled LEGACY and a ciphertext it opens.
     */
    private fun legacy(random: SecureRandom): JsonObject {
        val params = AesGcmParameters.builder().setKeySizeBytes(32).setIvSizeBytes(12).setTagSizeBytes(16)
            .setVariant(AesGcmParameters.Variant.CRUNCHY).build()
        val handle = KeysetHandle.generateNew(params, config)
        val plain = ByteArray(24).also(random::nextBytes)
        val aad = "legacy"
        val sealed = handle.getPrimitive(config, Aead::class.java).encrypt(plain, aad.encodeToByteArray())
        val proto = Keyset.parseFrom(TinkProtoKeysetFormat.serializeKeyset(handle, InsecureSecretKeyAccess.get(), config),
            ExtensionRegistryLite.getEmptyRegistry())
        val relabelled = proto.toBuilder().setKey(0, proto.getKey(0).toBuilder().setOutputPrefixType(OutputPrefixType.LEGACY)).build()
        return buildJsonObject {
            put("keyset", b64.encodeToString(relabelled.toByteArray()))
            put("aad", aad); put("plaintext", b64.encodeToString(plain)); put("ciphertext", b64.encodeToString(sealed))
        }
    }

    private fun JsonObject.text(name: String) = getValue(name).jsonPrimitive.content

    private companion object {
        /** A session, a quiz key and proof, an X-Ray offer, and the escapes JSON needs. */
        val SEAL_FIELDS = listOf(emptyList(), listOf(""), listOf("reader-1", "reader", "0f".repeat(32)),
            listOf("key", "3", "8c4f0b52-9a3e-4d1f-a1a7-3b7f0b6e0c11", ""), listOf("synthetic/lantern-small:free", "book-1", "Mara"),
            listOf("quote \" back \\ nul \u0000 tab \t nl \n", "é", "📚", "\u2028"))
    }
}
