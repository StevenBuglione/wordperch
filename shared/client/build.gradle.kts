// The typed WordPerch API client the native apps share: session, catalog, reading and plugin views.
plugins {
    id("wordperch.kmp")
    alias(libs.plugins.kotlin.serialization)
}

kotlin {
    sourceSets {
        commonMain { kotlin.srcDir("../study/src/commonMain/kotlin") }
        commonMain.dependencies {
            api(libs.ktor.client.core)
            implementation(libs.ktor.client.content)
            implementation(libs.ktor.client.json)
            api(libs.kotlinx.json)
            api(libs.kotlinx.coroutines)
        }
        androidMain.dependencies { implementation(libs.ktor.client.okhttp) }
        iosMain.dependencies { implementation(libs.ktor.client.darwin) }
        named("desktopMain").dependencies { implementation(libs.ktor.client.java) }
        // The browser's own fetch, which keeps the session cookies itself.
        wasmJsMain.dependencies { implementation(libs.ktor.client.js) }
        commonTest.dependencies {
            implementation(libs.ktor.client.mock)
            implementation(libs.kotlinx.coroutines.test)
        }
    }
}
