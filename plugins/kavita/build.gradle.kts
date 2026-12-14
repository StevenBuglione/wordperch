// Kavita as a built-in LibraryProvider: compiled into the server, not loaded as a JAR (docs/v2.0/platform/library-provider.md).
plugins {
    id("wordperch.jvm")
    alias(libs.plugins.kotlin.serialization)
}

dependencies {
    api(project(":plugins:api"))
    implementation(libs.ktor.client)
    implementation(libs.kotlinx.coroutines)
    implementation(libs.kotlinx.json)
    testImplementation(project(":plugins:testing:library-contract"))
}
