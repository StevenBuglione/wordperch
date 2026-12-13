package wordperch.intelligence

import java.net.URI
import java.security.KeyFactory
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.Signature
import java.security.spec.PKCS8EncodedKeySpec
import java.security.spec.X509EncodedKeySpec
import kotlinx.serialization.Serializable

/** Private material stays in the runtime. No serialization, logging or account attributes. */
class DeviceKey private constructor(private val pair: KeyPair) {
    val publicKey = encode(pair.public.encoded)
    fun sign(statement: String): String = Signature.getInstance("Ed25519").run {
        initSign(pair.private)
        update(bytes("proof", statement))
        encode(sign())
    }

    fun sealTo(store: (ByteArray) -> Unit) {
        val material = bytes(publicKey, encode(pair.private.encoded))
        try { store(material) } finally { material.fill(0) }
    }

    companion object {
        fun generate() = DeviceKey(KeyPairGenerator.getInstance("Ed25519").generateKeyPair())
        fun restore(material: ByteArray): DeviceKey {
            require(material.size in 1..512)
            val input = java.io.DataInputStream(material.inputStream())
            fun next(): String = input.readNBytes(input.readInt().also { require(it in 1..256) }).decodeToString()
            require(next() == "wordperch-device-v1")
            val factory = KeyFactory.getInstance("Ed25519")
            val key = DeviceKey(KeyPair(factory.generatePublic(X509EncodedKeySpec(decode(next()))),
                factory.generatePrivate(PKCS8EncodedKeySpec(decode(next())))))
            require(input.available() == 0 && verifies(key.publicKey, "check", key.sign("check")))
            return key
        }

        fun verifies(publicKey: String, statement: String, proof: String): Boolean = try {
            Signature.getInstance("Ed25519").run {
                initVerify(KeyFactory.getInstance("Ed25519").generatePublic(X509EncodedKeySpec(decode(publicKey))))
                update(bytes("proof", statement))
                verify(decode(proof))
            }
        } catch (_: Exception) { false }
    }
}

@Serializable
data class PairOffer(val code: String, val origin: String, val installation: String, val reader: String, val expires: Long) {
    override fun toString() = "PairOffer(redacted)"
    fun enrollment(key: String, kind: String = "demo"): String {
        val base = digest("enroll", code, checkedOrigin(origin), installation, reader, expires.toString(), key)
        return if (kind == "demo") base else digest("trial-enroll", kind, base)
    }
    fun confirmation(key: String, kind: String = "demo"): String =
        digest("confirm", enrollment(key, kind)).take(10).chunked(5).joinToString(" ")
}

@Serializable
data class Enrollment(val code: String, val publicKey: String, val signature: String, val kind: String = "demo") {
    override fun toString() = "Enrollment(redacted)"
}

@Serializable
data class RuntimeEvent(
    val device: String, val challenge: String, val action: String, val signature: String,
    val plan: String = "", val result: String = "",
) {
    override fun toString() = "RuntimeEvent(redacted)"
    fun statement(binding: Binding) = digest("event", binding.fingerprint(), device, challenge, action, plan, result)
}

@Serializable
data class PendingTask(
    val id: String, val binding: String, val initiator: String, val session: String, val recipe: String,
    val model: String, val destination: String, val billing: String, val revision: String,
    val passage: String, val context: String, val expires: Long, val nonce: String,
) {
    fun fingerprint() = digest("task", id, binding, initiator, session, recipe, model, destination, billing,
        revision, passage, context, expires.toString(), nonce)
    override fun toString() = "PendingTask(redacted)"
}

@Serializable
data class RuntimeReply(
    val status: String, val challenge: String? = null, val binding: Binding? = null,
    val task: PendingTask? = null, val dispatch: String? = null,
) {
    override fun toString() = "RuntimeReply(redacted)"
}

/** A release may narrow this list further. Configuration can never add a remote destination. */
object Qualification {
    const val recipe = "explain-v1"
    const val fixtureModel = "wordperch-fixture"
    const val fixtureText = "Mara left the old iron key with Jory by the river."
    const val fixtureAnswer = "Mara left Jory with the iron key by the river."
    fun approved(task: PendingTask): Boolean = task.recipe == recipe && task.model == fixtureModel &&
        task.destination == "synthetic" && task.billing == "none" && task.passage == fixtureText &&
        task.context == "demo" && task.revision == "1"
}

/** The enrollment kind separates the network-free fixture from an explicitly authorized
 * desktop experiment. Neither enrollment grants general access to a model or to book text. */
object PlanTrial {
    const val live = "chatgpt-lab"
    const val fixture = "chatgpt-fixture"
    fun supported(kind: String) = kind == live || kind == fixture
    fun origin(origin: String) = runCatching {
        val uri = URI(checkedOrigin(origin))
        uri.host == "127.0.0.1" && uri.scheme == "http" && uri.port in 1..65535 && uri.rawPath.isEmpty()
    }.getOrDefault(false)
    fun destination(kind: String) = if (kind == live) "openai" else "synthetic"
    fun billing(kind: String) = if (kind == live) "chatgpt-plan" else "none"

    // Cross-device trials are network-free. An initiator accompanies the signed
    // fingerprint all the way to the independent approval window.
    fun companion(value: String) = value.matches(Regex("(TV|Reader) [0-9]{6}"))

    fun accepts(task: PendingTask, kind: String, revision: String, models: Set<String>): Boolean =
        supported(kind) && (task.initiator == "Reader" || kind == fixture && companion(task.initiator)) &&
            task.recipe == Qualification.recipe &&
            task.model in models && task.destination == destination(kind) && task.billing == billing(kind) &&
            task.revision == revision && task.passage == Qualification.fixtureText && task.context == kind

    fun validLabel(label: String): Boolean = label.length in 1..100 && label == label.trim() &&
        label.all { it.isLetterOrDigit() || it in " ._-+():/" } && "://" !in label && label.any(Char::isLetter)

    // This recipe has one known source. Match who left what with whom and
    // where. A bag of matching words also accepts "Mara took it from Jory".
    // No result from this exercise qualifies arbitrary prose or other books.
    private const val KEY = "the (?:old )?(?:iron )?key"
    private const val PLACE = "(?:by|beside|near) the river"
    private const val CUSTODY = "Mara left (?:Jory with $KEY|$KEY (?:with Jory|in Jory['’]s care))"
    private const val OUTCOME = "(?:,? (?:so |meaning |which means )Jory (?:now )?has (?:it|$KEY)(?: now| afterward)?)?"
    private val supported = Regex("(?:$CUSTODY $PLACE|$PLACE,? $CUSTODY)$OUTCOME[.]?", RegexOption.IGNORE_CASE)

    fun validAnswer(text: String): Boolean = text.length in 10..360 &&
        text.all { it.code in 32..126 || it == '’' } && supported.matches(text)
}

@Serializable
data class RuntimeLookup(val id: String) {
    override fun toString() = "RuntimeLookup(redacted)"
}
