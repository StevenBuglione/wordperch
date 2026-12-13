pluginManagement {
    includeBuild("build-logic")
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

plugins {
    // Lets a fresh machine fetch the JDK 17 toolchain the build asks for.
    id("org.gradle.toolchains.foojay-resolver-convention") version "1.0.0"
}

rootProject.name = "wordperch"

dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}

// Shared Kotlin logic used by the server, the web reader and the native apps.
include(":shared:core")

// The server and its plugin runtime.
include(":services:server")
include(":services:plugin-host")

// The plugin API, the only WordPerch code a plugin compiles against.
include(":plugin:api")

// Plugins maintained with WordPerch, and the fixtures the plugin runtime's tests load.
include(":plugins:open-library")
include(":plugins:testing:greeter-v1")
include(":plugins:testing:greeter-v2")
include(":plugins:testing:broken")

// The API client the native apps share, and the Compose design kit and screens.
include(":shared:client")
include(":ui:tokens")
include(":ui:kit")
include(":ui:screens")
include(":ui:catalog")

// The Android app: phone, tablet and Android TV.
include(":apps:android")

// The same app in a browser (Compose for Web, WebAssembly), served by the server at /reader/.
include(":apps:web-kmp")

// Personal runtime and JVM-only device proofs. Neither is a second web UI.
include(":shared:intelligence")
include(":apps:connector")
