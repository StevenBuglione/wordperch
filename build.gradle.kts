import org.jetbrains.kotlin.gradle.targets.wasm.npm.WasmNpmExtension
import org.jetbrains.kotlin.gradle.targets.wasm.nodejs.WasmNodeJsRootPlugin

plugins {
    base
    alias(libs.plugins.kotlin.multiplatform) apply false
    alias(libs.plugins.kotlin.jvm) apply false
    alias(libs.plugins.kotlin.serialization) apply false
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.android.kmp.library) apply false
    alias(libs.plugins.compose.multiplatform) apply false
    alias(libs.plugins.compose.compiler) apply false
    alias(libs.plugins.compose.hot.reload) apply false
    id("wordperch.test-isolation") apply false
}

// Shared contract tests still run on Wasm without the reader, Compose or Skiko.
// Preserve the full client's locked workspace during the staged cutover.
if (!file("ui/clients.settings.gradle.kts").isFile || providers.gradleProperty("wordperch.serverOnly").orNull.toBoolean()) {
    plugins.withType<WasmNodeJsRootPlugin> {
        extensions.configure<WasmNpmExtension> {
            lockFileDirectory.set(layout.projectDirectory.dir("kotlin-js-store/server"))
        }
    }
}

// Every project's tests run sealed from the real home, keys and keyring, whichever plugins it uses (#163).
subprojects { apply(plugin = "wordperch.test-isolation") }

// Plugins reach the server only through :plugins:api. A module under plugins/ that depends on one under services/
// would let a plugin call core directly, so every build fails until the dependency is removed.
gradle.projectsEvaluated {
    val crossings = subprojects.filter { it.path.startsWith(":plugins:") }.flatMap { plugin ->
        plugin.configurations.flatMap { configuration ->
            configuration.dependencies.withType<ProjectDependency>().map { it.path }
                .filter { it == ":services" || it.startsWith(":services:") }
                .map { "${plugin.path} depends on $it (${configuration.name})" }
        }
    }.distinct()
    check(crossings.isEmpty()) {
        "Plugin modules must not depend on server modules; use :plugins:api instead.\n" + crossings.joinToString("\n")
    }
}
