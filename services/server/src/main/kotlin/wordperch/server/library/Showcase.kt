package wordperch.server.library

import wordperch.plugin.api.library.Cover
import wordperch.server.frontdoor.KotlinRunner
import wordperch.server.frontdoor.KotlinRunners

import kotlinx.serialization.json.Json
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption.ATOMIC_MOVE
import java.nio.file.StandardCopyOption.REPLACE_EXISTING
import java.security.MessageDigest

/**
 * The covers on the sign-in wall: up to [SLOTS] that readers have already opened, kept on disk so the
 * wall survives a restart. A slot holds an image and its type, and nothing that names the book: the
 * index maps a hash of the book's ID to its slot only so one book never takes two slots.
 *
 * The files are the wall: every call reads `index.json` again, so a wall another process writes (the Rust front
 * door, N5-1) is the one this process lists and serves. With [records] off this process never writes it.
 */
internal class Showcase(
    private val dir: Path,
    private val records: Boolean = KotlinRunners.runs(KotlinRunner.SIGN_IN_WALL),
) {
    private val lock = Any()
    private val json = Json

    fun remember(bookId: String, cover: Cover) {
        if (!records) return
        if (cover.bytes.isEmpty() || cover.bytes.size > MAX_BYTES || !cover.type.startsWith("image/")) return
        val hash = hash(bookId)
        synchronized(lock) {
            val index = load()
            if (hash in index || index.size >= SLOTS) return
            val slot = (0 until SLOTS).first { it !in index.values }
            Files.createDirectories(dir)
            write(dir.resolve("$slot.img"), cover.bytes)
            write(dir.resolve("$slot.type"), cover.type.encodeToByteArray())
            index[hash] = slot
            write(dir.resolve("index.json"), json.encodeToString(index.toMap()).encodeToByteArray())
        }
    }

    /** The filled slots, in order. */
    fun slots(): List<Int> = synchronized(lock) { load().values.sorted() }

    fun cover(slot: Int): Cover? = synchronized(lock) {
        if (slot !in load().values) return null
        val image = dir.resolve("$slot.img")
        val type = dir.resolve("$slot.type")
        if (!Files.isRegularFile(image) || !Files.isRegularFile(type)) return null
        Cover(Files.readString(type), Files.readAllBytes(image))
    }

    private fun load(): MutableMap<String, Int> = try {
        json.decodeFromString<Map<String, Int>>(Files.readString(dir.resolve("index.json")))
            .filterValues { it in 0 until SLOTS }.toMutableMap()
    } catch (_: Exception) {
        mutableMapOf()
    }

    private fun write(target: Path, bytes: ByteArray) {
        val part = Files.createTempFile(dir, ".slot-", ".part")
        Files.write(part, bytes)
        Files.move(part, target, REPLACE_EXISTING, ATOMIC_MOVE)
    }

    private fun hash(id: String): String =
        MessageDigest.getInstance("SHA-256").digest(id.encodeToByteArray()).joinToString("") { "%02x".format(it) }.take(32)

    companion object {
        const val SLOTS = 24
        private const val MAX_BYTES = 2 * 1024 * 1024
    }
}
