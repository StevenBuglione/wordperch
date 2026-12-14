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

    /** Trust for a library served with the owner's own certificate authority. */
    fun trust(caPath: Path?): SSLContext? = kavitaTrust(caPath)
}
