package wordperch.server

import wordperch.server.assistant.*
import wordperch.server.content.*
import wordperch.server.display.*
import wordperch.server.http.*
import wordperch.server.install.*
import wordperch.server.legacy.*
import wordperch.server.library.*
import wordperch.server.metadata.*
import wordperch.server.ops.*
import wordperch.server.providers.*
import wordperch.server.reading.*
import wordperch.server.study.*
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import java.nio.file.Files
import java.nio.file.attribute.PosixFilePermission
import java.security.GeneralSecurityException
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertFailsWith

class LibrarySecretsTest {
    @get:Rule
    val directory = TemporaryFolder()

    @Test
    fun sealedKeysRequireTheInstallationKeyAndTheOriginalLink() {
        val path = directory.root.toPath().resolve("library.tink")
        initializeKey(path)
        val secret = "fixture-account-key".encodeToByteArray()
        val scope = "one-installation/reader/42".encodeToByteArray()
        val sealed = readKey(path).encrypt(secret, scope)
        assertContentEquals(secret, readKey(path).decrypt(sealed, scope))
        assertFailsWith<GeneralSecurityException> {
            readKey(path).decrypt(sealed, "one-installation/other-reader/43".encodeToByteArray())
        }
        Files.setPosixFilePermissions(path, Files.getPosixFilePermissions(path) + PosixFilePermission.GROUP_READ)
        assertFailsWith<IllegalArgumentException> { readKey(path) }
    }
}
