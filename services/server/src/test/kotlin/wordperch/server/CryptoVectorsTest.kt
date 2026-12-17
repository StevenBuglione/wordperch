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
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSlot
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import java.security.GeneralSecurityException
import java.security.MessageDigest
import java.security.SecureRandom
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
}
