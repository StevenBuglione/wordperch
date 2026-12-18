package wordperch.server

import io.ktor.serialization.kotlinx.json.DefaultJson
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import wordperch.plugin.api.SettingSpec
import wordperch.plugin.api.SettingType
import wordperch.plugin.api.ViewLimits
import wordperch.plugin.api.ViewNode
import wordperch.plugin.api.problems
import wordperch.plugin.host.PluginInfo
import wordperch.plugin.host.PluginStatus
import wordperch.plugin.host.SettingInfo
import wordperch.server.plugins.ListingEntry
import wordperch.server.plugins.Listing
import wordperch.server.plugins.PluginList
import wordperch.server.plugins.PluginProblem
import wordperch.server.plugins.PluginRegistries
import wordperch.server.plugins.PluginSignatures
import wordperch.server.plugins.PluginViewOut
import wordperch.server.plugins.ReaderPluginOut
import wordperch.server.plugins.ReaderPlugins
import wordperch.server.plugins.RegistryKeyOut
import wordperch.server.plugins.RegistryList
import wordperch.server.plugins.RegistryOut
import wordperch.server.plugins.Suggestion
import wordperch.server.plugins.SuggestionFields
import wordperch.server.plugins.Suggestions
import java.nio.file.Files
import java.nio.file.Path
import java.security.KeyFactory
import java.security.MessageDigest
import java.security.Signature
import java.security.spec.EdECPrivateKeySpec
import java.security.spec.NamedParameterSpec
import java.util.Base64
import java.util.HexFormat
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The plugin vectors for the Rust plugin host (#269, M9 slice 0): what Kotlin writes, for the WebAssembly host to match
 * byte for byte. `tests/fixtures/plugins/views.json` holds view trees as the routes send them and the problems the server
 * finds in them; `wire.json` the admin, registry, reader and suggestion shapes, version order and the rows' JSON;
 * `tests/fixtures/crypto/plugin-signatures.json` what the JDK's ed25519 accepts. Every input is synthetic and
 * deterministic. Each test fails when its file is not what Kotlin answers now; run it with
 * `-Pwordperch.test.writePluginVectors=true` to write the files again.
 *
 * Responses go through Ktor's `json()`, whose [DefaultJson] encodes default values (`encodeDefaults = true`): a text
 * part's `"style":"BODY"` and a section's `"footnote":null` are always written.
 */
class PluginVectorsTest {
    private val root = Path.of(System.getProperty("wordperch.projectRoot"))
    private val hex = HexFormat.of()
    private val b64 = Base64.getEncoder()

    @Test fun `view trees encode and check as Kotlin does`() {
        val vectors = buildJsonObject {
            putJsonObject("limits") {
                put("parts", ViewLimits.PARTS); put("depth", ViewLimits.DEPTH); put("children", ViewLimits.CHILDREN)
                put("text", ViewLimits.TEXT); put("label", ViewLimits.LABEL)
            }
            putJsonArray("trees") {
                for ((name, actions, node) in PluginViewTrees.cases()) addJsonObject {
                    put("name", name)
                    putJsonArray("actions") { actions.forEach { add(JsonPrimitive(it)) } }
                    put("json", DefaultJson.encodeToString(ViewNode.serializer(), node))
                    putJsonArray("problems") { node.problems(actions).forEach { add(JsonPrimitive(it)) } }
                }
            }
            putJsonArray("viewOut") {
                val node = ViewNode.Section("Greeter", listOf(ViewNode.Text("Hello")))
                add(JsonPrimitive(DefaultJson.encodeToString(PluginViewOut.serializer(), PluginViewOut("fixture.views", "View Lab", "counter", node))))
            }
        }
        check("plugins/views.json", vectors)
    }

    @Test fun `plugin wire shapes, version order and stored JSON match Kotlin`() {
        val vectors = buildJsonObject {
            encoded("pluginInfo", PluginInfo.serializer(), pluginInfos())
            encoded("pluginList", PluginList.serializer(), listOf(PluginList(pluginInfos(), emptyList())))
            encoded("pluginProblem", PluginProblem.serializer(), listOf(PluginProblem("invalid_plugin", "Not a plugin: \"x\" <b>é</b>")))
            encoded("registryList", RegistryList.serializer(), listOf(RegistryList(emptyList(), 0), RegistryList(listOf(registry()), 0)))
            encoded("listing", Listing.serializer(), listOf(Listing(registry(), null, emptyList()), Listing(registry(), "Fixture Registry", listingEntries())))
            encoded("readerPlugins", ReaderPlugins.serializer(), listOf(ReaderPlugins(listOf(
                ReaderPluginOut("fixture.greeter", "Greeter", "1.0.0", "", "Fixture Co", listOf("storage"), true),
                ReaderPluginOut("fixture.hooks", "Hook Recorder", "2.1.0-beta.1", "Records hooks.", "Fixture Co", emptyList(), false),
            ))))
            encoded("suggestions", Suggestions.serializer(), listOf(Suggestions(emptyList()), Suggestions(listOf(
                Suggestion("openlibrary", "openlibrary", SuggestionFields("openlibrary:/works/OL1W", "A Synthetic Book", listOf("Ada Example"),
                    null, 1999, listOf("Fiction", "Synthetic"), "9780000000001", 321, "https://openlibrary.org/works/OL1W")),
                Suggestion("openlibrary", "openlibrary", SuggestionFields("openlibrary:/works/OL2W", null, emptyList(), "Only a description.",
                    null, emptyList(), null, null, null)),
            ))))
            putJsonArray("compareVersions") {
                for ((a, b) in VERSION_PAIRS) addJsonObject {
                    put("a", a); put("b", b); put("order", PluginRegistries.compareVersions(a, b).coerceIn(-1, 1))
                }
            }
            putJsonArray("grantedJson") {
                for (granted in GRANTS) addJsonObject {
                    putJsonArray("granted") { granted.forEach { add(JsonPrimitive(it)) } }
                    // SqlitePluginStateStore.save
                    put("json", Json.encodeToString(granted.sorted()))
                }
            }
            putJsonArray("settingsJson") {
                for (settings in SETTINGS) addJsonObject {
                    putJsonArray("settings") { settings.forEach { (k, v) -> add(buildJsonArray { add(JsonPrimitive(k)); add(JsonPrimitive(v)) }) } }
                    put("json", Json.encodeToString(settings))
                }
            }
        }
        check("plugins/wire.json", vectors)
    }

    /**
     * ed25519 as [PluginSignatures.verify] decides it (R5): a package signature by RFC 8032's first test key, and the
     * cases a stricter verifier may decide differently. `jdkAccepts` is the JDK's answer. `rustAccepts` is what the Rust
     * host's `wordperch_plugins::signing` must answer: the JDK's, except where Rust is stricter by design (a 65-byte
     * signature, a small-order key), as `docs/v2.0/platform/plugin-publishing.md` records.
     */
    @Test fun `plugin signatures verify as the JDK decides`() {
        val seed = hex.parseHex(RFC8032_SEED)
        val public = hex.parseHex(RFC8032_PUBLIC)
        val other = hex.parseHex(RFC8032_PUBLIC_2)
        val pkg = "A synthetic WordPerch plugin package, for signature vectors only.".encodeToByteArray()
        val sha256 = hex.formatHex(MessageDigest.getInstance("SHA-256").digest(pkg))
        val signature = sign(seed, PluginSignatures.message(sha256))
        val flipped = signature.copyOf().also { it[10] = (it[10].toInt() xor 0x01).toByte() }
        val identity = ByteArray(32).also { it[0] = 1 }
        val orderTwo = hex.parseHex("ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f")
        val vectors = buildJsonObject {
            put("note", "Test-only: RFC 8032's published test keys, never a registry's. Nothing here signs a real package.")
            put("domain", PluginSignatures.DOMAIN)
            put("privateSeed", RFC8032_SEED)
            put("publicKey", b64.encodeToString(public))
            put("keyId", PluginSignatures.keyId(public))
            put("package", b64.encodeToString(pkg))
            put("sha256", sha256)
            put("message", PluginSignatures.message(sha256).decodeToString())
            putJsonArray("cases") {
                case("valid", public, sha256, signature)
                case("another key", other, sha256, signature)
                case("a flipped bit in the signature", public, sha256, flipped)
                case("another package digest", public, sha256.replaceRange(0, 1, if (sha256[0] == '0') "1" else "0"), signature)
                case("the digest in capitals", public, sha256.uppercase(), signature)
                case("a 63-byte signature", public, sha256, signature.copyOf(63))
                case("a 65-byte signature", public, sha256, signature + byteArrayOf(0), rustAccepts = false)
                case("a non-canonical S (S + L)", public, sha256, signature.copyOfRange(0, 32) + addOrder(signature.copyOfRange(32, 64)))
                case("the identity as key, R = identity, S = 0", identity, sha256, identity + ByteArray(32), rustAccepts = false)
                case("a point of order 2 as key, R = identity, S = 0", orderTwo, sha256, identity + ByteArray(32))
                case("a 31-byte key", public.copyOf(31), sha256, signature)
            }
        }
        assertTrue(PluginSignatures.verify(public, sha256, signature), "RFC 8032's seed and public key belong together")
        check("crypto/plugin-signatures.json", vectors)
    }

    /** One case; [rustAccepts] is false only where the Rust host refuses what the JDK accepts (R5). */
    private fun kotlinx.serialization.json.JsonArrayBuilder.case(
        name: String, key: ByteArray, sha256: String, signature: ByteArray, rustAccepts: Boolean? = null,
    ) {
        val jdk = PluginSignatures.verify(key, sha256, signature)
        addJsonObject {
            put("name", name); put("publicKey", b64.encodeToString(key)); put("sha256", sha256)
            put("signature", b64.encodeToString(signature)); put("jdkAccepts", jdk); put("rustAccepts", rustAccepts ?: jdk)
        }
    }

    private fun sign(seed: ByteArray, message: ByteArray): ByteArray {
        val key = KeyFactory.getInstance("Ed25519").generatePrivate(EdECPrivateKeySpec(NamedParameterSpec.ED25519, seed))
        return Signature.getInstance("Ed25519").run { initSign(key); update(message); sign() }
    }

    /** [s], a little-endian scalar, plus the group order L: the same value mod L, written non-canonically. */
    private fun addOrder(s: ByteArray): ByteArray {
        val order = hex.parseHex("edd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010")
        var carry = 0
        return ByteArray(32) { i -> (s[i].toInt().and(0xff) + order[i].toInt().and(0xff) + carry).let { carry = it shr 8; it.toByte() } }
    }

    private fun <T> JsonObjectBuilder.encoded(name: String, serializer: KSerializer<T>, values: List<T>) {
        put(name, JsonArray(values.map { JsonPrimitive(DefaultJson.encodeToString(serializer, it)) }))
    }

    private fun pluginInfos() = listOf(
        PluginInfo("fixture.views", "View Lab", "1.0.0", "", "", PluginStatus.ACTIVE, file = "view-lab.jar"),
        PluginInfo("fixture.greeter", "Greeter", "1.0.0", "Says hello.", "Fixture Co", PluginStatus.NEEDS_SETTINGS,
            problem = "Set Greeting first.", file = "fixture.greeter.jar", sha256 = "ab".repeat(32),
            permissions = listOf("storage", "network:*.example.org"), granted = listOf("storage"),
            settings = listOf(
                SettingInfo(SettingSpec("greeting", "Greeting"), isSet = false),
                SettingInfo(SettingSpec("token", "Token", SettingType.SECRET, required = true, help = "From the service."), isSet = true),
                SettingInfo(SettingSpec("loud", "Loud", SettingType.BOOLEAN), isSet = true, value = "true"),
            )),
        PluginInfo("broken", "broken", "0.0.0", "", "", PluginStatus.INVALID, problem = "Not a plugin JAR: no manifest", file = "broken.jar"),
    )

    private fun registry() = RegistryOut("AbCdEfGhIjKl", "Fixture Registry", "https://registry.example.org/index.json",
        listOf(RegistryKeyOut("0123456789abcdef", 1_766_000_000)), 1_766_000_000)

    private fun listingEntries() = listOf(
        ListingEntry("fixture.greeter", "Greeter", "1.1.0", "Says hello.", "Fixture Co", listOf("storage"), emptyList(),
            "0123456789abcdef", true, "1.0.0", "update", null),
        ListingEntry("fixture.old", "Old", "1.0.0", "", "Fixture Co", emptyList(), emptyList(), "0123456789abcdef", false, null,
            "unavailable", "Made for plugin API 1.0 and later; this server has 2.0."),
    )

    private fun check(name: String, vectors: JsonElement) {
        val file = root.resolve("tests/fixtures/$name")
        val bytes = (IntelligenceVectors.render(vectors, "") + "\n").encodeToByteArray()
        if (System.getProperty("wordperch.test.writePluginVectors") == "true") {
            Files.createDirectories(file.parent)
            Files.write(file, bytes)
        }
        assertTrue(Files.exists(file) && Files.readAllBytes(file).contentEquals(bytes),
            "tests/fixtures/$name is not what Kotlin answers now: run this test with -Pwordperch.test.writePluginVectors=true")
    }

    private companion object {
        const val RFC8032_SEED = "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60"
        const val RFC8032_PUBLIC = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"
        const val RFC8032_PUBLIC_2 = "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c"
        val VERSION_PAIRS = listOf(
            "1.0.0" to "1.0.0", "1.0.1" to "1.0.0", "1.0.0" to "1.0.1", "1.10.0" to "1.9.0", "2.0.0" to "10.0.0",
            "1.0.0-beta.1" to "1.0.0", "1.0.0" to "1.0.0-rc.1", "1.0.0-alpha" to "1.0.0-beta", "1.0.0-rc.10" to "1.0.0-rc.9",
            "1.0" to "1.0.0", "1.0.0.1" to "1.0.0", "1.x.0" to "1.0.0", "1.0.0-a-b" to "1.0.0-a", "" to "0.0.0",
        )
        val GRANTS = listOf(
            emptySet(), setOf("storage"),
            setOf("storage", "network:openlibrary.org", "library:read", "events:book.finished", "network:*.example.org", "text:read"),
            setOf("network:b.example.org", "network:B.example.org", "network:a-b.example.org", "network:a.example.org"),
        )
        val SETTINGS = listOf(
            linkedMapOf(),
            linkedMapOf("token" to "s3cr3t", "greeting" to "Hello"),
            linkedMapOf("text" to "quote \" backslash \\ slash / tab \t newline \n bell \u0007 del \u007f",
                "unicode" to "é ü 漢字 📚    ", "html" to "<script>&amp;</script>", "empty" to ""),
        )
    }
}
