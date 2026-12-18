plugins {
    id("com.android.application")
    id("dev.flutter.flutter-gradle-plugin")
    alias(wp.plugins.kotlin.serialization)
}

android {
    namespace = "com.wordperch.app"
    compileSdk = 37
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "com.wordperch.app"
        minSdk = 26
        targetSdk = 36
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    // Only the debug preview contains the platform account runtime (src/debug/kotlin).
    // Release and profile builds get the empty stand-in instead.
    sourceSets.matching { it.name == "release" || it.name == "profile" }.configureEach {
        java.srcDir("src/noPreview/java")
    }
    // Flutter selects the app and engine. JNI plugins may still package all three ABIs.
    providers.gradleProperty("wordperchAbi").orNull?.let { abi ->
        val supported = setOf("armeabi-v7a", "arm64-v8a", "x86_64")
        require(abi in supported)
        packaging.jniLibs.excludes.addAll((supported - abi).map { "**/$it/*.so" })
    }
    packaging.resources.excludes += setOf("META-INF/INDEX.LIST", "META-INF/*.kotlin_module",
        "META-INF/versions/9/OSGI-INF/MANIFEST.MF")

    buildTypes {
        debug {
            // The phone emulator check (flutter-native emulator-release-id) runs a disposable debug build
            // under the released application ID, and opts in explicitly.
            if (!providers.gradleProperty("wordperchReleasedId").isPresent) {
                applicationIdSuffix = ".preview"
            }
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}

dependencies {
    debugImplementation(wp.nimbus.oauth)
    debugImplementation(wp.okhttp)
    debugImplementation(wp.kotlinx.coroutines)
    debugImplementation(wp.kotlinx.json)
}
