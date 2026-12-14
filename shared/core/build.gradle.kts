import org.jetbrains.kotlin.gradle.ExperimentalWasmDsl

plugins {
    id("wordperch.kmp")
    alias(libs.plugins.kotlin.serialization)
}

// Both the server and the clients must agree on UTF-16 positions. Compile the
// same small fixture into both test targets without shipping it in the app.
// The study quality pack (#64) is compiled in the same way, so every target scores it identically.
val readingVectors = rootProject.file("tests/fixtures/reading.json")
val qualityPack = rootProject.file("tests/fixtures/study-quality.json")
val fixtureSources = layout.buildDirectory.dir("generated/reading-test")
val generateReadingFixture by tasks.registering {
    inputs.file(readingVectors)
    inputs.file(qualityPack)
    outputs.dir(fixtureSources)
    doLast {
        fun literal(file: File) = file.readText().replace("\\", "\\\\").replace("\"", "\\\"")
            .replace("$", "\\$").replace("\n", "\\n").replace("\r", "\\r")
        fixtureSources.get().file("ReadingFixture.kt").asFile.writeText(
            "package wordperch.reader\ninternal const val readingFixture = \"${literal(readingVectors)}\"\n"
        )
        fixtureSources.get().file("QualityFixture.kt").asFile.writeText(
            "package wordperch.study\ninternal const val qualityFixture = \"${literal(qualityPack)}\"\n"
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
