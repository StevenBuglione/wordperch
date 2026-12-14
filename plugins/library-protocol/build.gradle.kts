// The WordPerch Library Protocol client: a built-in LibraryProvider for any library server that speaks
// contracts/library/v1.openapi.json (docs/v2.0/platform/library-protocol.md).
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

// A library's developers run the conformance suite against their own server with
// `-PlibraryUrl=<base URL>`; see docs/v2.0/platform/library-protocol.md#conformance.
tasks.test {
    providers.gradleProperty("libraryUrl").orNull?.let { systemProperty("wordperch.library.url", it) }
}
