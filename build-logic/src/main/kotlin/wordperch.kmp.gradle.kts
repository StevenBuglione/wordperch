// A Kotlin Multiplatform library shared by the native apps: Android (phone, tablet, TV),
// iPhone and iPad, plus a desktop JVM target that renders the kit and screens in tests, and a
// WebAssembly target the browser app (apps/web-kmp) runs.
import org.jetbrains.kotlin.gradle.ExperimentalWasmDsl
import org.jetbrains.kotlin.gradle.dsl.KotlinMultiplatformExtension

plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("com.android.kotlin.multiplatform.library")
    id("wordperch.test-isolation")
}

kotlin {
    jvmToolchain(17)
    jvm("desktop")
    iosArm64()
    iosSimulatorArm64()
    // Common tests already run on the desktop JVM; running them again needs a browser, so they stay off here.
    @OptIn(ExperimentalWasmDsl::class)
    wasmJs { browser { testTask { enabled = false } } }
    android {
        namespace = "wordperch." + project.path.removePrefix(":").replace(':', '.').replace('-', '_')
        compileSdk { version = release(37) { minorApiLevel = 2 } }
        minSdk = 26
        // Compose resources (the kit's fonts) ship as Android assets.
        androidResources { enable = true }
    }
    sourceSets.commonTest.dependencies {
        implementation(kotlin("test"))
    }
}
