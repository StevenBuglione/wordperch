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

// Keep the Kotlin server and connector buildable without the old client sources.
include(":apps:connector")
if (!providers.gradleProperty("wordperch.serverOnly").orNull.toBoolean()) {
    include(":apps:android", ":apps:web-kmp", ":apps:personal")
    include(":ui:tokens", ":ui:kit", ":ui:screens", ":ui:catalog")
}

// Shared logic, API access and JVM Intelligence contracts.
include(":shared:core", ":shared:client", ":shared:intelligence")

// The Kotlin server and the plugin runtime.
include(":services:server", ":services:plugin-host")
include(":plugins:api", ":plugins:open-library", ":plugins:kavita", ":plugins:library-protocol", ":plugins:kit")
include(":plugins:testing:greeter-v1", ":plugins:testing:greeter-v2", ":plugins:testing:broken", ":plugins:testing:library-contract", ":plugins:testing:hook-recorder", ":plugins:testing:view-lab", ":plugins:testing:boundary-lab")
// The AI provider and modality contract suite (#71).
include(":plugins:testing:provider-contract")

// Plugins scaffolded by tools/plugin-kit/new (#110).
include(":plugins:samples:hello-library")
include(":plugins:samples:hello-provider")
include(":plugins:samples:hello-assistant")
