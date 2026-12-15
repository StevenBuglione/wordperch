// The WordPerch app in a browser: the same Compose screens as the phone, tablet and TV apps,
// compiled to WebAssembly. The server serves the built files at /reader/ (WORDPERCH_WEB_DIR).
//
//   ./gradlew :apps:web-kmp:verifyWebDistribution    # build/dist/wasmJs/productionExecutable
import org.jetbrains.kotlin.gradle.ExperimentalWasmDsl
import java.util.zip.GZIPOutputStream

plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("org.jetbrains.compose")
    id("org.jetbrains.kotlin.plugin.compose")
}

// A separate local executable keeps experimental voice out of the distributed reader.
val voiceLab = providers.gradleProperty("wordperchVoiceLab").orNull == "true"
val approval = providers.gradleProperty("wordperchApproval").orNull == "true"
// A separate, synthetic-only build of the catalog. Never overlay the shipping reader or its cache.
val reviewCovers = setOf("river-gate.jpg", "more-jackets.jpg", "audio-review.jpg", "library-review.jpg")
val designReview = providers.gradleProperty("wordperchDesignReview").orNull == "true"
require(listOf(voiceLab, approval, designReview).count { it } <= 1)
if (designReview) layout.buildDirectory.set(layout.projectDirectory.dir("build/designReview"))
if (voiceLab) layout.buildDirectory.set(layout.projectDirectory.dir("build/voiceLab"))
if (approval) layout.buildDirectory.set(layout.projectDirectory.dir("build/approval"))

// Binaryen's optimisation of the production Wasm. Kotlin's default runs five full pipelines (-O3 -O3 --gufa -O3
// --type-merging -O3 -Oz), about 12 minutes on the workstation and nearly all of a household build. One -O2 pass takes
// about 30 seconds; the reader is about 8% larger compressed (4.0 MB against 3.7 MB). `-Pwordperch.wasmOpt=full` keeps
// Kotlin's default for a production release.
val fullWasmOpt = providers.gradleProperty("wordperch.wasmOpt").orNull == "full"
if (!fullWasmOpt) tasks.withType<org.jetbrains.kotlin.gradle.targets.wasm.binaryen.BinaryenExec>().configureEach {
    binaryenArguments.set(listOf(
        "--enable-gc", "--enable-reference-types", "--enable-exception-handling", "--enable-bulk-memory",
        "--enable-stack-switching", "--enable-multivalue", "--enable-nontrapping-float-to-int",
        "--no-inline=kotlin.wasm.internal.throwValue", "--no-inline=kotlin.wasm.internal.getKotlinException",
        "--no-inline=kotlin.wasm.internal.jsToKotlinStringAdapter",
        "--inline-functions-with-loops", "--traps-never-happen", "--fast-math", "--closed-world", "--type-ssa", "-O2",
    ))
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
        if (voiceLab) wasmJsMain.get().kotlin.setSrcDirs(listOf("src/voiceLab/kotlin"))
        if (approval) wasmJsMain.get().kotlin.setSrcDirs(listOf("src/approval/kotlin"))
        if (designReview) {
            val catalog = rootProject.file("ui/catalog/src/desktopMain")
            wasmJsMain.get().apply {
                kotlin.setSrcDirs(listOf("src/designReview/kotlin", catalog.resolve("kotlin/wordperch/ui/catalog/preview")))
                kotlin.exclude("**/DesktopFixtures.kt", "**/RenderReview.kt")
                resources.srcDirs("src/designReview/resources", catalog.resolve("resources"))
                val shippingHost = project.file("src/wasmJsMain/resources")
                resources.exclude { it.file.startsWith(shippingHost) }
                resources.include("composeResources/**", "index.html", "review.js")
                resources.include(reviewCovers)
                dependencies { implementation(libs.compose.components.resources) }
            }
        }
        wasmJsMain.dependencies {
            implementation(project(":ui:screens"))
            implementation(libs.compose.runtime)
            implementation(libs.compose.foundation)
            implementation(libs.compose.ui)
        }
    }
}

// WebKit 329421 / CMP-10986. In a JS tail call from Kotlin/Wasm to Skia/Wasm,
// Safari can pass zero for floating point arguments. A try block keeps this
// bridge frame alive, including after webpack minifies the production bundle.
// Only touch the unpacked build copy. Recheck on a Skiko or compiler upgrade.
tasks.matching { it.name == "unpackSkikoRuntimeForWasmJs" }.configureEach {
    val bridge = layout.buildDirectory.file("compose/skiko-wasmJs-runtime/skiko.mjs")
    doLast {
        val file = bridge.get().asFile
        val source = file.readText()
        val wrapper = Regex("""(?m)^export let (\w+) = \(\.\.\.a\) => (\(\1 = loadedWasm\._\["\1"\]\)\(\.\.\.a\))$""")
        val count = wrapper.findAll(source).count()
        check(count > 0 && count == source.lineSequence().count { it.startsWith("export let ") && "loadedWasm._[" in it }) {
            "Skiko wrapper format changed. Review the WebKit 329421 workaround."
        }
        file.writeText(wrapper.replace(source) { match ->
            val (symbol, call) = match.destructured
            """export let $symbol = (...a) => { try { return $call } catch (error) { throw error } }"""
        })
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

// Validate the directory that Docker and the local server serve at /reader/.
tasks.register("verifyWebDistribution") {
    group = "verification"
    description = "Build and verify the production Compose browser distribution."
    dependsOn("wasmJsBrowserDistribution")
    val distribution = layout.buildDirectory.dir("dist/wasmJs/productionExecutable")
    inputs.dir(distribution)
    doLast {
        val root = distribution.get().asFile
        val index = root.resolve("index.html").readText()
        val loader = root.resolve("wordperch.js")
        if (designReview) {
            check(root.resolve("review.js").length() > 0 && "review.js" in index && loader.length() > 0)
            check(!root.resolve("sw.js").exists() && !root.resolve("manifest.webmanifest").exists())
            val images = root.listFiles().orEmpty().filter { it.extension in setOf("jpg", "jpeg", "webp", "png") }
            check(images.map { it.name }.toSet() == reviewCovers) { "The review must contain only sample covers" }
            for (face in listOf("inter", "newsreader")) {
                check(root.resolve("composeResources/wordperch.ui.kit.resources/font/$face.ttf").length() > 0)
            }
        } else {
            val worker = root.resolve("sw.js")
            for (script in listOf(loader, worker)) {
                check(script.length() > 0 && script.name in index) { "Missing or unreferenced script: ${script.name}" }
            }
            val manifest = root.resolve("manifest.webmanifest")
            check(manifest.name in index && manifest.isFile)
            for (asset in listOf("tab-16", "tab-32", "apple-touch-icon", "app-192", "app-512", "maskable-512")) {
                val path = "brand/$asset.png"
                check(root.resolve(path).length() > 0 && (path in index || path in manifest.readText())) { "Missing web icon: $path" }
            }
        }
        val wasm = root.listFiles().orEmpty().filter { it.extension == "wasm" }
        check(wasm.isNotEmpty()) { "No WebAssembly modules in $root" }
        val bundle = loader.readText()
        check(("wpReview" in bundle) == approval)
        check(("wpVoice" in bundle) == voiceLab)
        val calls = Regex("""=loadedWasm\._\.\w+\)\(\.\.\.""").findAll(bundle).count()
        val guarded = Regex("""try\{return\(\w+=loadedWasm\._\.\w+\)\(\.\.\.""").findAll(bundle).count()
        check(calls > 0 && guarded == calls) {
            "Only $guarded of $calls Skiko calls protected against WebKit 329421. Review generated JavaScript."
        }
        for (module in wasm) {
            val header = module.inputStream().use { it.readNBytes(8) }
            check(header.contentEquals(byteArrayOf(0, 97, 115, 109, 1, 0, 0, 0))) { "Invalid WebAssembly module: ${module.name}" }
        }
        for (asset in wasm + loader) {
            val compressed = asset.resolveSibling(asset.name + ".gz")
            check(compressed.length() > 0) { "Missing compressed web asset: ${compressed.name}" }
        }
    }
}
