// A Kotlin Multiplatform library with Compose UI: the design kit and the screens.
plugins {
    id("wordperch.kmp")
    id("org.jetbrains.compose")
    id("org.jetbrains.kotlin.plugin.compose")
    id("wordperch.test-isolation")
}

val catalog = extensions.getByType<VersionCatalogsExtension>().named("libs")

kotlin {
    sourceSets.commonMain.dependencies {
        implementation(catalog.findLibrary("compose-runtime").get())
        implementation(catalog.findLibrary("compose-foundation").get())
        implementation(catalog.findLibrary("compose-ui").get())
    }
}

// The wasm target's browser tests are off (see wordperch.kmp), so Compose's check that they could
// load Skiko does not apply to these libraries.
tasks.matching { it.name == "checkComposeUiTestConfigurationForWasmJs" }.configureEach { enabled = false }
