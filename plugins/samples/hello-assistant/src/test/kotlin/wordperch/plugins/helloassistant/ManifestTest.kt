package wordperch.plugins.helloassistant

import wordperch.plugin.kit.PluginKit
import kotlin.test.Test

/** plugin.json passes the same check the server and tools/plugin-kit/check apply. */
class ManifestTest {
    @Test fun theManifestPassesTheKitCheck() = PluginKit.assertValid(java.io.File("."))
}
