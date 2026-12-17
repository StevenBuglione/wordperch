// Kotlin targets for the retained API client and shared contract fixtures.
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
    }
    sourceSets.commonTest.dependencies {
        implementation(kotlin("test"))
    }
}
