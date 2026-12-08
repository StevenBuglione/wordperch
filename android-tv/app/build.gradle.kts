import java.util.Base64

plugins {
    id("com.android.application") version "8.10.1"
    id("org.jetbrains.kotlin.android") version "2.1.21"
    id("org.jetbrains.kotlin.plugin.compose") version "2.1.21"
}

val pilotCa = providers.gradleProperty("wordperchPilotCa")
    .map { Base64.getEncoder().encodeToString(file(it).readBytes()) }
    .orElse("")
val pilotUrl = providers.gradleProperty("wordperchPilotUrl").orElse("")

val sharedTvUi = tasks.register<Sync>("bundleSharedTvUi") {
    from(rootProject.file("../docs/tv-redesign/pen")) {
        include("browse.js", "browse.css", "preview.css", "tv-detail.js", "tv-reader.js", "tv-live.js", "fonts/**")
    }
    into(layout.buildDirectory.dir("generated/shared-tv-assets"))
}

tasks.named("preBuild").configure { dependsOn(sharedTvUi) }

android {
    namespace = "com.wordperch.tv"
    compileSdk = 36
    defaultConfig {
        applicationId = "com.wordperch.tv"
        minSdk = 26
        targetSdk = 35
        versionCode = 9
        versionName = "0.2.5"
    }
    sourceSets["main"].assets.srcDir(sharedTvUi.map { it.destinationDir })
    buildFeatures {
        compose = true
        buildConfig = true
    }
    buildTypes {
        debug {
            val address = pilotUrl.get()
            require(address.isEmpty() || address == "https://library.wordperch.internal/wordperch") {
                "The private pilot CA is scoped to the Wordperch pilot hostname."
            }
            buildConfigField("String", "PILOT_GATEWAY", "\"$address\"")
            buildConfigField("String", "PILOT_CA", "\"${pilotCa.get()}\"")
        }
        release {
            buildConfigField("String", "PILOT_GATEWAY", "\"\"")
            buildConfigField("String", "PILOT_CA", "\"\"")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
kotlin { jvmToolchain(17) }

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.05.01"))
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.compose.animation:animation")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.tv:tv-material:1.0.1")
    testImplementation("junit:junit:4.13.2")
}
