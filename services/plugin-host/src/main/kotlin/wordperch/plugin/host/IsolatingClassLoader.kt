package wordperch.plugin.host

import java.net.URLClassLoader
import java.nio.file.Path

/**
 * Loads one plugin JAR. The parent is the JDK's platform loader, so a plugin sees the Java
 * runtime and its own classes but none of the server's: no database driver, no HTTP server, no
 * WordPerch internals. The plugin API and the Kotlin, coroutines and serialization runtimes come
 * from the host, so both sides share one copy of every type that crosses the boundary.
 */
internal class IsolatingClassLoader(
    jar: Path,
    private val host: ClassLoader,
    name: String,
) : URLClassLoader(name, arrayOf(jar.toUri().toURL()), getPlatformClassLoader()) {

    override fun loadClass(name: String, resolve: Boolean): Class<*> {
        if (SHARED.any(name::startsWith)) return host.loadClass(name)
        return super.loadClass(name, resolve)
    }

    companion object {
        val SHARED = listOf("wordperch.plugin.api.", "kotlin.", "kotlinx.coroutines.", "kotlinx.serialization.")

        init {
            registerAsParallelCapable()
        }
    }
}
