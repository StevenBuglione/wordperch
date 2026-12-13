// The plugin API: the stable contract between WordPerch and its plugins.
plugins {
    id("wordperch.jvm")
    alias(libs.plugins.kotlin.serialization)
}

dependencies {
    api(libs.kotlinx.json)
}
