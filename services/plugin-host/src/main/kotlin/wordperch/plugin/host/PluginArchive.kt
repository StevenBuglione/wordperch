package wordperch.plugin.host

import kotlinx.serialization.json.Json
import wordperch.plugin.api.PluginManifest
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import java.util.HexFormat
import java.util.jar.JarFile

/** A plugin JAR read without running any of its code. */
class PluginArchive private constructor(val file: Path, val manifest: PluginManifest, val sha256: String) {
    companion object {
        const val MAX_BYTES = 64L * 1024 * 1024
        private const val MAX_MANIFEST = 64 * 1024
        private val json = Json { ignoreUnknownKeys = true }

        /** Reads and checks [file]. Throws [InvalidPlugin] with a reason an owner can act on. */
        fun read(file: Path): PluginArchive {
            val size = Files.size(file)
            if (size > MAX_BYTES) throw InvalidPlugin("The plugin is larger than 64 MiB.")
            val manifest = try {
                JarFile(file.toFile(), false).use { jar ->
                    val entry = jar.getJarEntry(PluginManifest.PATH)
                        ?: throw InvalidPlugin("The JAR has no ${PluginManifest.PATH}.")
                    val bytes = jar.getInputStream(entry).use { it.readNBytes(MAX_MANIFEST + 1) }
                    if (bytes.size > MAX_MANIFEST) throw InvalidPlugin("The manifest is larger than 64 KiB.")
                    json.decodeFromString<PluginManifest>(bytes.decodeToString())
                }
            } catch (invalid: InvalidPlugin) {
                throw invalid
            } catch (error: Exception) {
                throw InvalidPlugin("The file is not a readable plugin JAR (${error.javaClass.simpleName}).")
            }
            val problems = manifest.problems()
            if (problems.isNotEmpty()) throw InvalidPlugin(problems.joinToString("; "))
            return PluginArchive(file, manifest, sha256(file))
        }

        fun sha256(file: Path): String {
            val digest = MessageDigest.getInstance("SHA-256")
            Files.newInputStream(file).use { input ->
                val buffer = ByteArray(64 * 1024)
                while (true) {
                    val read = input.read(buffer)
                    if (read < 0) break
                    digest.update(buffer, 0, read)
                }
            }
            return HexFormat.of().formatHex(digest.digest())
        }
    }
}

class InvalidPlugin(message: String) : RuntimeException(message)
