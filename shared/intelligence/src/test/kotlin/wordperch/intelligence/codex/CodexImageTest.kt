package wordperch.intelligence.codex

import wordperch.intelligence.sandbox.SandboxRefused
import wordperch.intelligence.sandbox.Tar
import wordperch.intelligence.sandbox.TarEntry
import java.io.ByteArrayOutputStream
import java.util.zip.GZIPOutputStream
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertFailsWith

/** Codex's release archive, unpacked for its image (#170), with synthetic archives only. */
class CodexImageTest {
    private fun gzip(bytes: ByteArray) = ByteArrayOutputStream().also { out -> GZIPOutputStream(out).use { it.write(bytes) } }.toByteArray()
    private val program = "\u007fELF synthetic Codex".encodeToByteArray()

    @Test fun theArchivesOneProgramGoesInUnchanged() {
        val archive = gzip(Tar.write(listOf(TarEntry("codex-x86_64-unknown-linux-musl", program, 0x1ed))))
        assertContentEquals(program, CodexImage.unpack(archive))
    }

    @Test fun anythingElseInTheArchiveIsRefused() {
        val two = gzip(Tar.write(listOf(TarEntry("codex-x86_64-unknown-linux-musl", program, 0x1ed), TarEntry("codex-extra", program, 0x1ed))))
        val other = gzip(Tar.write(listOf(TarEntry("install.sh", program, 0x1ed))))
        for (archive in listOf(two, other, program)) assertFailsWith<SandboxRefused> { CodexImage.unpack(archive) }
    }
}
