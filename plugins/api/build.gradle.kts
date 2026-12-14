// The plugin API: the stable contract between WordPerch and its plugins.
plugins {
    id("wordperch.jvm")
    alias(libs.plugins.kotlin.serialization)
    `java-test-fixtures`
}

dependencies {
    api(libs.kotlinx.json)
    // The reading assistant contract, for every assistant's own tests. The AI provider contract is in
    // :plugins:testing:provider-contract (#71).
    testFixturesApi(kotlin("test-junit"))
    testFixturesApi(libs.kotlinx.coroutines)
    testImplementation(project(":plugins:testing:provider-contract"))
}
