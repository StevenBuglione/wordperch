// The WordPerch app in a browser: the same Compose screens as the phone, tablet and TV apps,
// compiled to WebAssembly. The server serves the built files at /reader/ (WORDPERCH_WEB_DIR).
//
//   ./gradlew :apps:web-kmp:wasmJsBrowserDistribution    # build/dist/wasmJs/productionExecutable
import org.jetbrains.kotlin.gradle.ExperimentalWasmDsl
import java.util.zip.GZIPOutputStream

plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("org.jetbrains.compose")
    id("org.jetbrains.kotlin.plugin.compose")
}

kotlin {
    @OptIn(ExperimentalWasmDsl::class)
    wasmJs {
        outputModuleName.set("wordperch")
        browser {
            commonWebpackConfig { outputFileName = "wordperch.js" }
        }
        binaries.executable()
    }
    sourceSets {
        wasmJsMain.dependencies {
            implementation(project(":ui:screens"))
            implementation(libs.compose.runtime)
            implementation(libs.compose.foundation)
            implementation(libs.compose.ui)
        }
    }
}

// The server sends these .gz copies to browsers that accept gzip: the wasm shrinks to about a third.
tasks.named("wasmJsBrowserDistribution") {
    doLast {
        outputs.files.asFileTree.matching { include("**/*.wasm", "**/*.js", "**/*.ttf") }.forEach { file ->
            GZIPOutputStream(file.resolveSibling(file.name + ".gz").outputStream()).use { out -> file.inputStream().use { it.copyTo(out) } }
        }
    }
}
