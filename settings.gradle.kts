pluginManagement {
    repositories {
        mavenCentral()
        gradlePluginPortal()
    }
}

rootProject.name = "wordperch"

dependencyResolutionManagement {
    repositories {
        mavenCentral()
    }
}

include(":shared:core")
include(":services:server")
