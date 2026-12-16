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

    // Only the debug preview contains the existing platform account runtime.
    val repo = providers.gradleProperty("wordperchRoot").orNull?.let(::file)
        ?: rootDir.resolve("../../..")
    sourceSets.named("debug") {
        for (source in listOf("accounts/src/main", "accounts/src/android",
            "intelligence/src/binding", "core/src/commonMain")) {
            java.srcDir(repo.resolve("shared/$source/kotlin"))
        }
    }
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
            // In-place upgrade checks use a disposable installation and opt in explicitly.
            if (!providers.gradleProperty("readerUpgradeTest").isPresent) {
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
