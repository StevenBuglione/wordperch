// The plugin API: the stable contract between WordPerch and its plugins.
plugins {
    id("wordperch.jvm")
    alias(libs.plugins.kotlin.serialization)
    `java-test-fixtures`
}

dependencies {
    api(libs.kotlinx.json)
    // The provider contract suite and its fake provider, for every provider's own tests (#96, #71).
    testFixturesApi(kotlin("test-junit"))
    testFixturesApi(libs.kotlinx.coroutines)
}
