package wordperch.connector

import java.nio.channels.FileChannel
import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.nio.file.StandardOpenOption.CREATE
import java.nio.file.StandardOpenOption.WRITE
import java.nio.file.attribute.PosixFileAttributes
import java.nio.file.attribute.PosixFilePermissions
import java.util.Base64
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import wordperch.intelligence.Binding
import wordperch.intelligence.DeviceKey
import wordperch.intelligence.digest
import wordperch.intelligence.nonce

internal fun Vault.seal(link: Binding, key: DeviceKey) = exclusive {
    require(link.key == key.publicKey)
    key.sealTo { replace(digest("key", link.fingerprint()), Base64.getEncoder().encodeToString(it)) }
}

internal fun Vault.restore(link: Binding): DeviceKey = exclusive {
    val bytes = Base64.getDecoder().decode(requireNotNull(read(digest("key", link.fingerprint()))))
    try { DeviceKey.restore(bytes).also { check(it.publicKey == link.key) } } finally { bytes.fill(0) }
}

/**
 * Linux desktop only. libsecret replaces a single item by attribute. The lock contains no
 * credential data. All processes in this user's desktop session serialize read/rotate/write.
 * Missing or locked Secret Service is an error. The demo never constructs this class.
 */
internal class SecretService(private val registrationSlot: String? = null) : Vault {
    private val directory = Path.of(requireNotNull(System.getenv("XDG_RUNTIME_DIR")))
    private val lock = directory.resolve("wordperch-intelligence.lock")

    init {
        val attrs = Files.readAttributes(directory, PosixFileAttributes::class.java, NOFOLLOW_LINKS)
        check(directory.isAbsolute && attrs.isDirectory && attrs.owner().name == System.getProperty("user.name"))
        check(attrs.permissions() == PosixFilePermissions.fromString("rwx------"))
    }

    override fun <T> exclusive(block: () -> T): T = synchronized(monitor) {
        FileChannel.open(lock, CREATE, WRITE, NOFOLLOW_LINKS).use { channel ->
            channel.lock().use { block() }
        }
    }

    override fun read(slot: String): String? = command("lookup", slot)
    override fun replace(slot: String, value: String) {
        require(value.length in 1..MAX && value.all { it.code in 32..126 })
        command("store", slot, value)
        check(read(slot) == value)
    }

    override fun remove(slot: String) {
        command("clear", slot)
        check(read(slot) == null)
    }

    private fun command(action: String, slot: String, value: String? = null): String? {
        require(slot.matches(Regex("[a-zA-Z0-9_-]{43}")))
        val args = mutableListOf("secret-tool", action)
        if (action == "store") {
            val label = when (slot) {
                digest("chatgpt-host-v1") -> "WordPerch ChatGPT host ID"
                registrationSlot -> "WordPerch ChatGPT lab registration"
                else -> "WordPerch Intelligence"
            }
            args += "--label=$label"
        }
        args += listOf("application", "wordperch-intelligence-v1", "slot", slot)
        val child = ProcessBuilder(args).start()
        val pipes = Executors.newFixedThreadPool(3)
        try {
            val output = pipes.submit<ByteArray> { child.inputStream.use { it.readNBytes(MAX + 1) } }
            val error = pipes.submit<Int> { child.errorStream.use { it.read() } }
            val input = pipes.submit {
                child.outputStream.use { stream ->
                    if (value != null) {
                        val bytes = value.encodeToByteArray()
                        try { stream.write(bytes) } finally { bytes.fill(0) }
                    }
                }
            }
            check(child.waitFor(15, TimeUnit.SECONDS))
            input.get(1, TimeUnit.SECONDS)
            val bytes = output.get(1, TimeUnit.SECONDS)
            try {
                check(error.get(1, TimeUnit.SECONDS) == -1 && bytes.size <= MAX)
                if (action == "lookup" && child.exitValue() == 1 && bytes.isEmpty()) return null
                check(child.exitValue() == 0)
                return bytes.decodeToString(throwOnInvalidSequence = true)
            } finally { bytes.fill(0) }
        } finally {
            child.destroyForcibly()
            pipes.shutdownNow()
        }
    }

    companion object {
        private val monitor = Any()
        private const val MAX = 32768
    }
}

/** Check only a newly generated slot. Do not enumerate, read or mutate existing connections. */
internal fun checkStorage() {
    val key = DeviceKey.generate()
    val link = Binding("https://storage.invalid", nonce(), nonce(), nonce(), key.publicKey)
    val slot = digest("key", link.fingerprint())
    val vault = SecretService()
    vault.exclusive { check(vault.read(slot) == null) }
    try {
        vault.seal(link, key)
        val restored = SecretService().restore(link)
        check(DeviceKey.verifies(key.publicKey, "probe", restored.sign("probe")))
        vault.exclusive { vault.replace(slot, nonce()) }
    } finally { vault.exclusive { vault.remove(slot) } }
}
