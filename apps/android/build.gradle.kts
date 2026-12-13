// The WordPerch Android app: one build for phones, tablets and Android TV (Google TV).
// The screens live in :ui:screens; this module only hosts them and supplies the platform.
plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose.compiler)
    alias(libs.plugins.kotlin.serialization)
}

android {
    namespace = "com.wordperch.app"
    // API 37.1: the minor SDK release Compose 1.13 is built against.
    compileSdk { version = release(37) { minorApiLevel = 2 } }
    defaultConfig {
        // Distinct from the 1.x TV shell (com.wordperch.tv) so both install side by side until cutover.
        applicationId = "com.wordperch.app"
        minSdk = 26
        targetSdk = 36
        versionCode = 200
        versionName = "2.0.0"
    }
    buildFeatures { compose = true; buildConfig = true }
    buildTypes {
        // Debug builds may reach a development server over plain HTTP; release builds are HTTPS only.
        debug { manifestPlaceholders["cleartext"] = "true" }
        release {
            manifestPlaceholders["cleartext"] = "false"
            isMinifyEnabled = false
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    packaging { resources.excludes += setOf("META-INF/INDEX.LIST", "META-INF/*.kotlin_module", "META-INF/versions/9/OSGI-INF/MANIFEST.MF") }
}

kotlin { jvmToolchain(17) }

dependencies {
    implementation(project(":ui:screens"))
    implementation(libs.nimbus.oauth)
    implementation(libs.okhttp)
    implementation(libs.androidx.activity.compose)
    testImplementation(kotlin("test-junit"))
}

android.sourceSets.named("main") {
    kotlin.srcDir("../../shared/accounts/src/main/kotlin")
    kotlin.srcDir("../../shared/intelligence/src/binding/kotlin")
}
