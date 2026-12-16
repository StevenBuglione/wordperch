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
        applicationId = "com.wordperch.app"
        minSdk = 26
        targetSdk = 36
        versionCode = providers.gradleProperty("wordperchBuild").orNull?.toInt() ?: 200
        versionName = providers.fileContents(rootProject.layout.projectDirectory.file("gradle/wordperch-version.txt")).asText.get().trim()
    }
    buildFeatures { compose = true; buildConfig = true }
    buildTypes {
        // Debug builds may reach a development server over plain HTTP; release builds are HTTPS only.
        debug { manifestPlaceholders["cleartext"] = "true" }
        release {
            manifestPlaceholders["cleartext"] = "false"
            isMinifyEnabled = false
        }
        // Private in-place upgrades for a TV originally paired with this workstation's debug build.
        // The store build remains separate and HTTPS-only. Never distribute this variant publicly.
        create("household") {
            initWith(getByName("release"))
            matchingFallbacks += "release"
            signingConfig = signingConfigs.getByName("debug")
            isDebuggable = false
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
    implementation(libs.compose.ui)
    testImplementation(kotlin("test-junit"))
}

android.sourceSets.named("main") {
    kotlin.srcDir("../../shared/accounts/src/main/kotlin")
    kotlin.srcDir("../../shared/accounts/src/android/kotlin")
    kotlin.srcDir("../../shared/intelligence/src/binding/kotlin")
}

android.sourceSets.named("androidTest") {
    kotlin.srcDir("../../shared/accounts/src/test/kotlin")
}
