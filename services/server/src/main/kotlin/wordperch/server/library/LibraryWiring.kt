package wordperch.server.library

import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugins.kavita.Kavita
import wordperch.plugins.kavita.KavitaLibraryProvider
import wordperch.plugins.kavita.kavitaTrust
import kotlinx.serialization.Serializable
import java.net.URI
import java.nio.file.Path
import javax.net.ssl.SSLContext

/**
 * Which library a connection speaks to. This is the only place core names a provider: everything else reaches the
 * library through [LibraryProvider]. Kavita is the one built-in provider today.
 */
internal object LibraryWiring {
    /** The shape of a library credential a reader may paste: a Kavita API key. */
    val KEY_FORMAT: Regex = Kavita.KEY_FORMAT

    fun connect(base: URI, trust: SSLContext?): LibraryProvider = KavitaLibraryProvider(base, trust)

    /** The library's base URL, checked: HTTPS, or HTTP only where the owner allows a private address. */
    fun origin(value: String, allowPrivateHttp: Boolean): URI = Kavita.parse(value, allowPrivateHttp)

    /**
     * The kinds of library the owner can add beside the first (#186). A library with accounts of its own isn't shared
     * through one person's account: everyone's progress and grants there would become theirs
     * (docs/v2.0/platform/credential-vault.md). So Kavita isn't one; #133's folders are the first that is.
     */
    val shared: SharedLibraries = SharedLibraries.NONE

    /** Trust for a library served with the owner's own certificate authority. */
    fun trust(caPath: Path?): SSLContext? = kavitaTrust(caPath)
}

/**
 * A kind of library the owner can add beside the first: its provider's [id], the [name] the owner sees, what its
 * [location] is ("Folder on this server") with an [example], and the label of a [credential] it needs, if any.
 * [accounts]: it has accounts of its own, so the owner can let each reader link theirs.
 */
@Serializable internal data class LibraryKind(
    val id: String, val name: String, val location: String, val example: String, val credential: String? = null,
    val accounts: Boolean = false,
)

/** The libraries this server can open beside the first, and how it opens one. */
internal interface SharedLibraries {
    val kinds: List<LibraryKind>

    /** A provider for the library at [location], or null when [provider] isn't one of [kinds]. */
    fun open(provider: String, location: String): LibraryProvider?

    companion object {
        val NONE = object : SharedLibraries {
            override val kinds = emptyList<LibraryKind>()
            override fun open(provider: String, location: String): LibraryProvider? = null
        }
    }
}
