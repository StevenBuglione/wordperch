package wordperch.intelligence.sandbox

import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest

/**
 * The image that prepares a reader's new volume (#175): only `tools/dev/opencode/prepare` at `/bin/sh`, built
 * `FROM scratch`. That program is not a shell. It runs the sandbox's one fixed ownership step
 * ([Sandbox.PREPARE_COMMAND]) and refuses anything else, so [AgentRuntime.volume] needs no downloaded image.
 */
object PrepareImage {
    const val LABEL = "dev.wordperch.prepare.sha256"

    fun build(runtime: AgentRuntime, binary: Path): String = build(runtime, Files.readAllBytes(binary))

    fun build(runtime: AgentRuntime, bytes: ByteArray): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
        return runtime.buildImage("localhost/wordperch-prepare:${digest.take(16)}",
            listOf(TarEntry("bin", null, 0x1ed), TarEntry("bin/sh", bytes, 0x1ed), TarEntry("profile", null, 0x1ed)),
            "0:0", Sandbox.PREPARE_ENTRYPOINT.take(1), mapOf(LABEL to digest))
    }

    /**
     * Builds it from the static build that ships with the server for the engine's architecture
     * (`wordperch/agent/prepare-linux-<arch>`, beside the egress proxy). Refused when this server was built without it.
     */
    fun bundled(runtime: AgentRuntime, classLoader: ClassLoader = PrepareImage::class.java.classLoader): String {
        val architecture = runtime.ready().facts.architecture
        if (architecture !in setOf("amd64", "arm64")) throw SandboxRefused("The volume helper is not built for $architecture engines")
        val bytes = classLoader.getResourceAsStream("wordperch/agent/prepare-linux-$architecture")?.use { it.readBytes() }
            ?: throw SandboxRefused("This server was built without the volume helper")
        return build(runtime, bytes)
    }
}
