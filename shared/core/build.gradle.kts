import org.jetbrains.kotlin.gradle.ExperimentalWasmDsl

plugins {
    id("wordperch.kmp")
    alias(libs.plugins.kotlin.serialization)
}

// Both the server and the clients must agree on UTF-16 positions. Compile the
// same small fixture into both test targets without shipping it in the app.
val readingVectors = rootProject.file("tests/fixtures/reading.json")
val fixtureSources = layout.buildDirectory.dir("generated/reading-test")
val generateReadingFixture by tasks.registering {
    inputs.file(readingVectors)
    outputs.dir(fixtureSources)
    doLast {
        val literal = readingVectors.readText().replace("\\", "\\\\").replace("\"", "\\\"")
            .replace("$", "\\$").replace("\n", "\\n").replace("\r", "\\r")
        fixtureSources.get().file("ReadingFixture.kt").asFile.writeText(
            "package wordperch.reader\ninternal const val readingFixture = \"$literal\"\n"
        )
    }
}

kotlin {
    @OptIn(ExperimentalWasmDsl::class)
    wasmJs { nodejs() }
    sourceSets {
        commonMain.dependencies { api(libs.kotlinx.json) }
        commonTest { kotlin.srcDir(generateReadingFixture) }
    }
}
