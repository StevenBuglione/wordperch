package wordperch.server.plugins

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.plugin.api.Access
import wordperch.plugin.api.Caller
import wordperch.plugin.api.PluginApi
import wordperch.plugin.api.PluginManifest
import wordperch.plugin.host.InvalidPlugin
import wordperch.plugin.host.PluginArchive
import wordperch.plugin.host.PluginHost
import wordperch.plugin.host.PluginInfo
import wordperch.plugin.host.PluginStatus
import wordperch.server.install.Store
import java.io.ByteArrayOutputStream
import java.net.InetAddress
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.nio.file.Files
import java.security.KeyFactory
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.Signature
import java.security.spec.X509EncodedKeySpec
import java.sql.Connection
import java.time.Duration
import java.time.Instant
import java.util.Base64
import java.util.HexFormat

/**
 * Signed plugin packages (#95). A registry signs the SHA-256 digest of each package with ed25519; the server checks the
 * signature against keys the owner added for that registry, or WordPerch's own shipped keys, before anything is
 * installed. The signed message is [DOMAIN] followed by the digest in lowercase hex, so a signature made for a package
 * can't be reused for anything else.
 */
internal object PluginSignatures {
    const val DOMAIN = "wordperch-plugin-package-v1:"

    /** DER prefix that turns a raw 32-byte ed25519 public key into an X.509 SubjectPublicKeyInfo. */
    private val X509_PREFIX = HexFormat.of().parseHex("302a300506032b6570032100")

    fun message(sha256: String): ByteArray = (DOMAIN + sha256.lowercase()).encodeToByteArray()

    /** A short, stable name for a key: the first 16 hex characters of its SHA-256. */
    fun keyId(raw: ByteArray): String = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(raw)).take(16)

    /** A key as the owner pastes it: 32 bytes in base64. Null when it isn't one. */
    fun decodeKey(text: String): ByteArray? = runCatching { Base64.getDecoder().decode(text.trim()) }.getOrNull()?.takeIf { it.size == 32 }

    fun verify(raw: ByteArray, sha256: String, signature: ByteArray): Boolean = runCatching {
        val key = KeyFactory.getInstance("Ed25519").generatePublic(X509EncodedKeySpec(X509_PREFIX + raw))
        Signature.getInstance("Ed25519").run {
            initVerify(key)
            update(message(sha256))
            verify(signature)
        }
    }.getOrDefault(false)
}

/**
 * WordPerch's own registry keys, trusted for packages from any registry the owner adds. Empty until WordPerch runs a
 * registry: then its public key ships here, base64 like the keys owners paste.
 */
internal val DEFAULT_REGISTRY_KEYS: List<String> = emptyList()

/** A refusal an owner or reader can act on, with the HTTP status it is answered with. */
internal class RegistryFailure(val code: String, val status: Int, detail: String) : RuntimeException(detail)

/** The owner's plugin registries, their listings, installs from them, and each reader's choice to use what was approved. */
internal class PluginRegistries(
    private val store: Store,
    private val host: PluginHost,
    private val http: HttpClient = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10))
        .followRedirects(HttpClient.Redirect.NEVER).build(),
    private val allowLoopbackHttp: Boolean = host.allowsLoopbackHttp,
    private val now: () -> Long = { Instant.now().epochSecond },
) {
    private val json = Json { ignoreUnknownKeys = true }
    private val random = SecureRandom()

    fun registries(): RegistryList = store.transaction { db ->
        val keys = db.prepareStatement("SELECT registry_id, key_id, added_at FROM plugin_registry_key ORDER BY added_at, key_id").use { s ->
            s.executeQuery().use { rows ->
                buildList { while (rows.next()) add(rows.getString(1) to RegistryKeyOut(rows.getString(2), rows.getLong(3))) }
            }
        }.groupBy({ it.first }, { it.second })
        val list = db.prepareStatement("SELECT id, label, url, added_at FROM plugin_registry ORDER BY added_at, id").use { s ->
            s.executeQuery().use { rows ->
                buildList { while (rows.next()) add(RegistryOut(rows.getString(1), rows.getString(2), rows.getString(3), keys[rows.getString(1)].orEmpty(), rows.getLong(4))) }
            }
        }
        RegistryList(list, DEFAULT_REGISTRY_KEYS.size)
    }

    fun add(input: RegistryInput): RegistryOut {
        val label = input.label.trim()
        if (label.isEmpty() || label.length > 60 || label.any { it.isISOControl() }) throw RegistryFailure("invalid_registry", 422, "Name the registry in 1 to 60 characters.")
        val url = input.url.trim()
        if (url.length > 2000 || !allowedAddress(url)) throw RegistryFailure("invalid_registry", 422, "The index address must start with https://.")
        if (input.publicKeys.isEmpty() || input.publicKeys.size > 5) throw RegistryFailure("invalid_registry", 422, "Add one to five public keys.")
        val keys = input.publicKeys.map { PluginSignatures.decodeKey(it) ?: throw RegistryFailure("invalid_registry_key", 422, "A public key is 32 bytes of ed25519, in base64.") }
        val id = token()
        val at = now()
        return store.transaction { db ->
            val taken = db.prepareStatement("SELECT 1 FROM plugin_registry WHERE url=?").use { it.setString(1, url); it.executeQuery().use { r -> r.next() } }
            if (taken) throw RegistryFailure("registry_exists", 409, "That registry is already added.")
            db.prepareStatement("INSERT INTO plugin_registry(id,label,url,added_at) VALUES(?,?,?,?)").use {
                it.setString(1, id); it.setString(2, label); it.setString(3, url); it.setLong(4, at); it.executeUpdate()
            }
            for (raw in keys.distinctBy { PluginSignatures.keyId(it) }) {
                db.prepareStatement("INSERT INTO plugin_registry_key(registry_id,key_id,public_key,added_at) VALUES(?,?,?,?)").use {
                    it.setString(1, id); it.setString(2, PluginSignatures.keyId(raw)); it.setBytes(3, raw); it.setLong(4, at); it.executeUpdate()
                }
            }
            RegistryOut(id, label, url, keys.map { PluginSignatures.keyId(it) }.distinct().map { RegistryKeyOut(it, at) }, at)
        }
    }

    /** Forgets a registry and its keys. Plugins installed from it keep running; they can't be updated from it. */
    fun remove(id: String): Boolean = store.transaction { db ->
        db.prepareStatement("DELETE FROM plugin_registry WHERE id=?").use { it.setString(1, id); it.executeUpdate() } > 0
    }

    /** What a registry lists now, with whether each package may be installed here and why not. */
    fun listing(id: String): Listing {
        val (registry, keys) = registry(id)
        val index = fetchIndex(registry.url)
        val installed = host.list().associateBy { it.id }
        val origins = installs()
        return Listing(registry, index.name?.take(80), index.plugins.map { entry ->
            val check = assess(entry, keys, installed[entry.id], origins[entry.id], registry.id)
            ListingEntry(
                id = entry.id, name = entry.name.take(60), version = entry.version, description = entry.description.take(400),
                publisher = entry.publisher.take(80), permissions = entry.permissions,
                newPermissions = installed[entry.id]?.let { entry.permissions - it.granted.toSet() } ?: emptyList(),
                signedBy = check.signedBy, compatible = check.compatible, installed = installed[entry.id]?.version,
                action = check.action, problem = check.problem,
            )
        })
    }

    /**
     * Installs or updates [request]'s package after checking it end to end, and approves exactly the permissions the
     * owner saw. Nothing runs before every check has passed.
     */
    fun install(id: String, request: InstallRequest): PluginInfo {
        val (registry, keys) = registry(id)
        val index = fetchIndex(registry.url)
        val entry = index.plugins.firstOrNull { it.id == request.plugin && it.version == request.version }
            ?: throw RegistryFailure("registry_plugin_not_found", 404, "The registry no longer lists that version.")
        if (request.permissions.toSet() != entry.permissions.toSet()) {
            throw RegistryFailure("permissions_changed", 409, "The plugin now asks for different permissions. Review them again.")
        }
        val current = host.info(entry.id)
        val check = assess(entry, keys, current, installs()[entry.id], registry.id)
        if (check.action !in setOf("install", "update")) {
            throw RegistryFailure(check.code ?: "plugin_installed", if (check.code == "package_unsigned" || check.code == "plugin_api_mismatch" ||
                check.code == "invalid_listing") 422 else 409, check.problem ?: "That version is already installed.")
        }
        val bytes = fetch(resolve(registry.url, entry.pkg.url), minOf(entry.pkg.size, PluginArchive.MAX_BYTES))
        val digest = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes))
        if (!MessageDigest.isEqual(digest.encodeToByteArray(), entry.pkg.sha256.lowercase().encodeToByteArray())) {
            throw RegistryFailure("package_tampered", 422, "The download doesn't match the digest the registry signed. Nothing was installed.")
        }
        val manifest = readManifest(bytes)
        if (manifest.id != entry.id || manifest.version != entry.version || manifest.permissions.toSet() != entry.permissions.toSet()) {
            throw RegistryFailure("package_mismatch", 422, "The package says something different from its listing. Nothing was installed.")
        }
        val installed = host.install(bytes)
        val approved = host.approve(installed.id, manifest.permissions)
        store.transaction { db ->
            db.prepareStatement("""INSERT INTO plugin_registry_install(plugin_id,registry_id,registry_url,version,sha256,key_id,publisher,permissions_json,approved_at)
                VALUES(?,?,?,?,?,?,?,?,?) ON CONFLICT(plugin_id) DO UPDATE SET registry_id=excluded.registry_id, registry_url=excluded.registry_url,
                version=excluded.version, sha256=excluded.sha256, key_id=excluded.key_id, publisher=excluded.publisher,
                permissions_json=excluded.permissions_json, approved_at=excluded.approved_at""").use {
                it.setString(1, entry.id); it.setString(2, registry.id); it.setString(3, registry.url); it.setString(4, entry.version)
                it.setString(5, digest); it.setString(6, check.signedBy); it.setString(7, entry.publisher.take(80))
                it.setString(8, Json.encodeToString(manifest.permissions.sorted())); it.setLong(9, now()); it.executeUpdate()
            }
        }
        return approved
    }

    /** Called after the owner uninstalls a plugin: its origin goes, and readers' choices go only with its data. */
    fun uninstalled(pluginId: String, deleteData: Boolean) = store.transaction { db ->
        db.prepareStatement("DELETE FROM plugin_registry_install WHERE plugin_id=?").use { it.setString(1, pluginId); it.executeUpdate() }
        if (deleteData) db.prepareStatement("DELETE FROM plugin_reader_choice WHERE plugin_id=?").use { it.setString(1, pluginId); it.executeUpdate() }
        Unit
    }

    /** Plugins from a registry that the owner approved and that run now, with whether [reader] turned each on. */
    fun forReader(reader: String): ReaderPlugins {
        val origins = installs()
        val on = choices(reader)
        return ReaderPlugins(host.list().filter { it.id in origins && it.status == PluginStatus.ACTIVE }.map {
            ReaderPluginOut(it.id, it.name, it.version, it.description, origins.getValue(it.id).publisher, it.granted, it.id in on)
        })
    }

    fun choose(reader: String, pluginId: String, on: Boolean): ReaderPluginOut {
        val plugin = forReader(reader).plugins.firstOrNull { it.id == pluginId }
            ?: throw RegistryFailure("plugin_not_found", 404, "That plugin isn't available.")
        store.transaction { db ->
            if (on) db.prepareStatement("INSERT INTO plugin_reader_choice(principal_id,plugin_id,turned_on_at) VALUES(?,?,?) ON CONFLICT DO NOTHING").use {
                it.setString(1, reader); it.setString(2, pluginId); it.setLong(3, now()); it.executeUpdate()
            } else db.prepareStatement("DELETE FROM plugin_reader_choice WHERE principal_id=? AND plugin_id=?").use {
                it.setString(1, reader); it.setString(2, pluginId); it.executeUpdate()
            }
        }
        return plugin.copy(on = on)
    }

    /**
     * Which plugins may serve [caller]: everything the owner installed directly, and of the plugins from a registry, only
     * those the reader turned on. The owner, who isn't a reader, sees registry plugins' owner surfaces.
     */
    fun gate(caller: Caller): (String) -> Boolean {
        val origins = installs().keys
        if (origins.isEmpty() || caller.role == Access.OWNER) return { true }
        val on = caller.readerId?.let(::choices) ?: emptySet()
        return { id -> id !in origins || id in on }
    }

    private fun installs(): Map<String, Origin> = store.transaction { db ->
        db.prepareStatement("SELECT plugin_id, registry_id, publisher FROM plugin_registry_install").use { s ->
            s.executeQuery().use { rows -> buildMap { while (rows.next()) put(rows.getString(1), Origin(rows.getString(2), rows.getString(3))) } }
        }
    }

    private fun choices(reader: String): Set<String> = store.transaction { db -> choices(db, reader) }

    private fun registry(id: String): Pair<RegistryOut, Map<String, ByteArray>> {
        val registry = registries().registries.firstOrNull { it.id == id } ?: throw RegistryFailure("registry_not_found", 404, "That registry isn't added.")
        val keys = store.transaction { db -> db.prepareStatement("SELECT key_id, public_key FROM plugin_registry_key WHERE registry_id=?").use { s ->
            s.setString(1, id)
            s.executeQuery().use { rows -> buildMap { while (rows.next()) put(rows.getString(1), rows.getBytes(2)) } }
        } }
        val shipped = DEFAULT_REGISTRY_KEYS.mapNotNull(PluginSignatures::decodeKey).associateBy(PluginSignatures::keyId)
        return registry to (shipped + keys)
    }

    private class Check(val action: String, val signedBy: String?, val compatible: Boolean, val code: String?, val problem: String?)

    /** Whether [entry] can be installed here: signature, fields, API range, and what is already installed. */
    private fun assess(entry: RegistryEntry, keys: Map<String, ByteArray>, installed: PluginInfo?, origin: Origin?, registry: String): Check {
        val signedBy = entry.signature?.takeIf { sig ->
            val raw = keys[sig.key] ?: return@takeIf false
            val bytes = runCatching { Base64.getDecoder().decode(sig.ed25519) }.getOrNull() ?: return@takeIf false
            SHA256.matches(entry.pkg.sha256) && PluginSignatures.verify(raw, entry.pkg.sha256, bytes)
        }?.key
        val compatible = compatible(entry.pluginApi)
        fun refuse(code: String, problem: String) = Check("unavailable", signedBy, compatible, code, problem)
        val fields = PluginManifest(id = entry.id, name = entry.name, version = entry.version, api = PluginApi.MAJOR, main = "registry.Entry",
            description = entry.description, author = entry.publisher, permissions = entry.permissions).problems()
        if (fields.isNotEmpty() || entry.publisher.isBlank() || !SHA256.matches(entry.pkg.sha256) || entry.pkg.size <= 0) {
            return refuse("invalid_listing", "The listing is incomplete: ${fields.firstOrNull() ?: "it needs a publisher, a digest and a size"}.")
        }
        if (signedBy == null) return refuse("package_unsigned", "Not signed by a key you trust for this registry.")
        if (!compatible) return refuse("plugin_api_mismatch", "Made for plugin API ${entry.pluginApi.min}${entry.pluginApi.max?.let { " to $it" } ?: " and later"}; this server has ${PluginApi.MAJOR}.${PluginApi.MINOR}.")
        if (installed == null) return Check("install", signedBy, true, null, null)
        if (origin == null || origin.registry != registry) {
            return refuse("plugin_id_taken", if (origin == null) "A plugin you installed another way already uses this id." else "Installed from another registry.")
        }
        val order = compareVersions(entry.version, installed.version)
        return when {
            order < 0 -> refuse("plugin_downgrade", "Older than the installed ${installed.version}.")
            order > 0 -> Check("update", signedBy, true, null, null)
            installed.sha256 != null && !installed.sha256.equals(entry.pkg.sha256, ignoreCase = true) ->
                refuse("package_changed", "The registry lists a different package for the installed version.")
            else -> Check("installed", signedBy, true, "plugin_installed", null)
        }
    }

    private fun compatible(range: ApiRange): Boolean {
        val current = PluginApi.MAJOR to PluginApi.MINOR
        val min = parseApi(range.min) ?: return false
        val max = range.max?.let { parseApi(it) ?: return false }
        fun le(a: Pair<Int, Int>, b: Pair<Int, Int>) = a.first < b.first || (a.first == b.first && a.second <= b.second)
        return min.first == PluginApi.MAJOR && le(min, current) && (max == null || le(current, max))
    }

    private fun parseApi(text: String): Pair<Int, Int>? =
        Regex("(\\d{1,4})\\.(\\d{1,4})").matchEntire(text)?.destructured?.let { (a, b) -> a.toInt() to b.toInt() }

    private fun fetchIndex(url: String): RegistryIndex {
        val text = fetch(url, MAX_INDEX).decodeToString()
        val index = try { json.decodeFromString<RegistryIndex>(text) } catch (_: Exception) {
            throw RegistryFailure("invalid_registry_index", 502, "The registry's index isn't readable.")
        }
        if (index.format != FORMAT) throw RegistryFailure("invalid_registry_index", 502, "The registry's index is in a format this server doesn't know.")
        if (index.plugins.size > 500) throw RegistryFailure("invalid_registry_index", 502, "The registry lists more than 500 packages.")
        return index
    }

    private fun readManifest(bytes: ByteArray): PluginManifest {
        val temp = Files.createTempFile("wordperch-registry-", ".jar")
        try {
            Files.write(temp, bytes)
            return PluginArchive.read(temp).manifest
        } catch (invalid: InvalidPlugin) {
            throw RegistryFailure("invalid_plugin", 422, invalid.message ?: "Not a valid plugin.")
        } finally {
            Files.deleteIfExists(temp)
        }
    }

    private fun fetch(url: String, max: Long): ByteArray {
        if (!allowedAddress(url)) throw RegistryFailure("invalid_registry", 422, "Registry addresses must start with https://.")
        val response = try {
            http.send(HttpRequest.newBuilder(URI(url)).timeout(Duration.ofSeconds(30)).header("Accept", "application/json, application/java-archive")
                .GET().build(), HttpResponse.BodyHandlers.ofInputStream())
        } catch (_: Exception) {
            throw RegistryFailure("registry_unreachable", 502, "The registry didn't answer.")
        }
        response.body().use { input ->
            if (response.statusCode() != 200) throw RegistryFailure("registry_unreachable", 502, "The registry answered ${response.statusCode()}.")
            val out = ByteArrayOutputStream()
            val buffer = ByteArray(64 * 1024)
            while (true) {
                val read = input.read(buffer)
                if (read < 0) break
                out.write(buffer, 0, read)
                if (out.size() > max) throw RegistryFailure("registry_too_large", 502, "The registry sent more than it listed.")
            }
            return out.toByteArray()
        }
    }

    /** https anywhere; plain http only to loopback, and only in tests. */
    private fun allowedAddress(url: String): Boolean {
        val uri = runCatching { URI(url) }.getOrNull() ?: return false
        if (uri.host.isNullOrEmpty() || uri.userInfo != null) return false
        return when (uri.scheme) {
            "https" -> true
            "http" -> allowLoopbackHttp && runCatching { InetAddress.getByName(uri.host).isLoopbackAddress }.getOrDefault(false)
            else -> false
        }
    }

    private fun resolve(index: String, pkg: String): String = runCatching { URI(index).resolve(pkg).toString() }
        .getOrElse { throw RegistryFailure("invalid_listing", 422, "The package address isn't valid.") }

    private fun token(): String = ByteArray(9).also(random::nextBytes).let { Base64.getUrlEncoder().withoutPadding().encodeToString(it) }

    private data class Origin(val registry: String, val publisher: String)

    companion object {
        const val FORMAT = "wordperch-registry-1"
        private const val MAX_INDEX = 1L * 1024 * 1024
        private val SHA256 = Regex("[0-9a-fA-F]{64}")

        fun choices(db: Connection, reader: String): Set<String> =
            db.prepareStatement("SELECT plugin_id FROM plugin_reader_choice WHERE principal_id=?").use { s ->
                s.setString(1, reader)
                s.executeQuery().use { rows -> buildSet { while (rows.next()) add(rows.getString(1)) } }
            }

        /** Semantic version order; a prerelease sorts before its release. */
        fun compareVersions(a: String, b: String): Int {
            fun parts(v: String) = v.substringBefore('-').split('.').map { it.toIntOrNull() ?: 0 }
            for ((x, y) in parts(a).zip(parts(b))) if (x != y) return x.compareTo(y)
            val pa = a.substringAfter('-', ""); val pb = b.substringAfter('-', "")
            return when {
                pa == pb -> 0
                pa.isEmpty() -> 1
                pb.isEmpty() -> -1
                else -> pa.compareTo(pb)
            }
        }
    }
}

// The index a registry serves (format wordperch-registry-1). Unknown fields are ignored so registries can add more.
@Serializable internal data class RegistryIndex(val format: String, val name: String? = null, val plugins: List<RegistryEntry> = emptyList())
@Serializable internal data class RegistryEntry(
    val id: String, val name: String, val version: String, val description: String = "", val publisher: String = "",
    val pluginApi: ApiRange, val permissions: List<String> = emptyList(),
    @SerialName("package") val pkg: RegistryPackage, val signature: RegistrySignature? = null,
)
@Serializable internal data class ApiRange(val min: String, val max: String? = null)
@Serializable internal data class RegistryPackage(val url: String, val sha256: String, val size: Long)
@Serializable internal data class RegistrySignature(val key: String, val ed25519: String)

// What the owner's Admin and each reader's Settings see.
@Serializable internal data class RegistryKeyOut(val id: String, val addedAt: Long)
@Serializable internal data class RegistryOut(val id: String, val label: String, val url: String, val keys: List<RegistryKeyOut>, val addedAt: Long)
@Serializable internal data class RegistryList(val registries: List<RegistryOut>, val defaultKeys: Int)
@Serializable internal data class RegistryInput(val label: String, val url: String, val publicKeys: List<String>)
@Serializable internal data class ListingEntry(
    val id: String, val name: String, val version: String, val description: String, val publisher: String,
    val permissions: List<String>, val newPermissions: List<String>, val signedBy: String?, val compatible: Boolean,
    val installed: String?, val action: String, val problem: String?,
)
@Serializable internal data class Listing(val registry: RegistryOut, val name: String?, val plugins: List<ListingEntry>)
@Serializable internal data class InstallRequest(val plugin: String, val version: String, val permissions: List<String>)
@Serializable internal data class ReaderPluginOut(
    val id: String, val name: String, val version: String, val description: String, val publisher: String,
    val permissions: List<String>, val on: Boolean,
)
@Serializable internal data class ReaderPlugins(val plugins: List<ReaderPluginOut>)
@Serializable internal data class ReaderPluginChange(val on: Boolean)
