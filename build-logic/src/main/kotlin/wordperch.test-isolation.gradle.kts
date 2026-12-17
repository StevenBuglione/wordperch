// Automated tests never use a real account (#163). Every test JVM starts in a fresh home of its own
// under build/test-home, with no AI provider keys, no provider profile overrides and no route to the
// desktop keyring. It also carries the wordperch.test flag, so the live labs refuse to start. The
// root build applies this to every project, including those that use none of the other conventions.
// There is deliberately no switch to turn it off: live labs run outside the test tasks.

import java.nio.file.Files
import java.nio.file.attribute.PosixFilePermissions

tasks.withType<Test>().configureEach {
    val home = layout.buildDirectory.dir("test-home/$name").get().asFile
    // Variables that point a provider CLI at a profile, or carry a key or session, and the keyring's bus.
    val sealed = setOf(
        "CODEX_HOME", "CLAUDE_CONFIG_DIR", "GEMINI_CLI_HOME", "OPENCODE_CONFIG", "OPENCODE_CONFIG_DIR",
        "ANTHROPIC_API_KEY", "OPENAI_API_KEY", "OPENROUTER_API_KEY", "GEMINI_API_KEY", "GOOGLE_API_KEY",
        "DBUS_SESSION_BUS_ADDRESS",
    )
    val suffixes = listOf("_API_KEY", "_AUTH_TOKEN", "_OAUTH_TOKEN", "_ACCESS_TOKEN")
    doFirst {
        home.deleteRecursively()
        val folders = mapOf(
            "HOME" to home,
            "XDG_CONFIG_HOME" to home.resolve(".config"),
            "XDG_STATE_HOME" to home.resolve(".local/state"),
            "XDG_DATA_HOME" to home.resolve(".local/share"),
            "XDG_CACHE_HOME" to home.resolve(".cache"),
            "XDG_RUNTIME_DIR" to home.resolve("run"),
        )
        for (folder in folders.values) check(folder.mkdirs() || folder.isDirectory) { "Could not create $folder" }
        // Programs refuse a home or runtime directory anyone else can read.
        for (folder in listOf(home, home.resolve("run"))) {
            Files.setPosixFilePermissions(folder.toPath(), PosixFilePermissions.fromString("rwx------"))
        }
        environment.keys.removeAll { name -> name in sealed || suffixes.any(name::endsWith) }
        for ((variable, folder) in folders) environment(variable, folder.absolutePath)
        environment("WORDPERCH_TEST", "1")
        environment("WORDPERCH_TEST_HOME", home.absolutePath)
        systemProperty("user.home", home.absolutePath)
        systemProperty("wordperch.test", "true")
        systemProperty("wordperch.test.home", home.absolutePath)
        // Temporary files too: the SQLite driver unpacks its native library on every JVM start and tests create
        // folders that outlive them. In the shared /tmp they built up by tens of gigabytes; here the next run wipes them.
        val tmp = home.resolve("tmp")
        check(tmp.mkdirs() || tmp.isDirectory) { "Could not create $tmp" }
        systemProperty("java.io.tmpdir", tmp.absolutePath)
    }
}
