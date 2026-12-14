package wordperch.server.library

import wordperch.plugin.api.library.LibraryProvider
import wordperch.plugins.kavita.Kavita
import wordperch.plugins.kavita.KavitaLibraryProvider
import wordperch.plugins.kavita.kavitaTrust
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
     * A provider for a library beside the first, reached through the owner's link, or null when [provider] can't be one.
     * A library with accounts of its own isn't shared through one person's account: everyone's progress and grants
     * there would become theirs (docs/v2.0/platform/credential-vault.md). So Kavita isn't offered here; #133's folders
     * are the first library that is.
     */
    @Suppress("UNUSED_PARAMETER")
    fun shared(provider: String, base: URI): LibraryProvider? = null

    /** Trust for a library served with the owner's own certificate authority. */
    fun trust(caPath: Path?): SSLContext? = kavitaTrust(caPath)
}
