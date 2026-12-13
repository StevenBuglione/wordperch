package wordperch.intelligence

import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import java.net.URI
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64
import kotlinx.serialization.Serializable

private val random = SecureRandom()
internal fun encode(bytes: ByteArray) = Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)
internal fun decode(s: String): ByteArray {
    require(s.length in 1..256)
    return Base64.getUrlDecoder().decode(s).also { require(encode(it) == s) }
}
fun nonce(): String = encode(ByteArray(32).also(random::nextBytes))

// Length-prefix every value. No map ordering, locale, JSON number or delimiter ambiguity.
internal fun bytes(vararg fields: String): ByteArray {
    val buffer = ByteArrayOutputStream()
    DataOutputStream(buffer).use { out ->
        for (item in listOf("wordperch-device-v1") + fields) {
            val value = item.encodeToByteArray(throwOnInvalidSequence = true)
            out.writeInt(value.size)
            out.write(value)
        }
    }
    return buffer.toByteArray()
}

fun digest(vararg fields: String): String =
    encode(MessageDigest.getInstance("SHA-256").digest(bytes(*fields)))

fun checkedOrigin(text: String): String {
    val uri = URI(text)
    require(uri.host != null && uri.userInfo == null && uri.fragment == null && uri.query == null)
    require(uri.scheme == "https" || (uri.scheme == "http" && uri.host == "127.0.0.1"))
    require(uri.port == -1 || uri.port in 1..65535)
    require(uri.rawPath.matches(Regex("(/[a-zA-Z0-9_-]+)*")))
    return text
}

@Serializable
data class Binding(val origin: String, val installation: String, val reader: String, val device: String, val key: String) {
    override fun toString() = "Binding(redacted)"
    fun fingerprint() = digest("binding", checkedOrigin(origin), installation, reader, device, key)
}
