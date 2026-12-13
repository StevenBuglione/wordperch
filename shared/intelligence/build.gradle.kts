plugins {
    id("wordperch.jvm")
    alias(libs.plugins.kotlin.serialization)
}

dependencies { implementation(libs.kotlinx.json) }

dependencyLocking { lockAllConfigurations() }

kotlin.sourceSets.main { kotlin.srcDir("src/binding/kotlin") }
