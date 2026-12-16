package wordperch.connector

import java.nio.file.Path
import java.time.Instant
import java.util.concurrent.TimeUnit
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** Desktop-only entry point. The package launcher supplies the bundled UI and reader port. */
fun main(args: Array<String>) {
    require(args.size == 2)
    launchPersonal(args[1].toInt(), PassageWindow(Path.of(args[0])))
}

/** A single local child receives display data through its private stdin. No credentials, URL,
 * browser callback or file containing the passage. A late, missing or extra reply denies. */
internal class PassageWindow(private val executable: Path) : PassageReview {
    override fun allowOnce(accountNumber: Int, model: String, passage: String, expires: Long): Boolean {
        if (!executable.isAbsolute || Instant.now().epochSecond >= expires) return false
        val request = buildJsonObject {
            put("account", accountNumber)
            put("model", model)
            put("passage", passage)
            put("expires", expires)
        }.toString().toByteArray()
        val child = ProcessBuilder(executable.toString()).redirectError(ProcessBuilder.Redirect.DISCARD)
        child.environment().keys.retainAll(setOf(
            "HOME", "LANG", "LANGUAGE", "LC_ALL", "LC_CTYPE", "DISPLAY", "XAUTHORITY", "WAYLAND_DISPLAY",
            "XDG_RUNTIME_DIR", "XDG_DATA_DIRS", "DBUS_SESSION_BUS_ADDRESS", "XDG_CURRENT_DESKTOP",
            "GDK_SCALE", "GDK_DPI_SCALE", "GTK_THEME", "XDG_SESSION_TYPE",
        ))
        return try {
            val process = child.start()
            try {
                process.outputStream.use { it.write(request) }
                val remaining = expires * 1000 - System.currentTimeMillis()
                remaining > 0 && process.waitFor(remaining, TimeUnit.MILLISECONDS) &&
                    process.exitValue() == 0 && process.inputStream.use { it.readNBytes(12) }
                        .contentEquals("allow-once\n".toByteArray()) &&
                    Instant.now().epochSecond < expires && !Thread.currentThread().isInterrupted
            } finally {
                if (process.isAlive) process.destroyForcibly()
            }
        } catch (_: InterruptedException) {
            Thread.currentThread().interrupt()
            false
        } catch (_: java.io.IOException) {
            false
        }
    }
}
