// The library provider contract tests, the synthetic library they run against, and the WordPerch Library Protocol's
// reference server and schema checker. Every LibraryProvider runs LibraryProviderContract: the in-memory fake here,
// Kavita against a fake Kavita in :plugins:kavita, and the protocol client against LibraryProtocolServer in
// :plugins:library-protocol.
plugins {
    id("wordperch.jvm")
}

dependencies {
    api(project(":plugins:api"))
    api(kotlin("test-junit"))
    api(libs.kotlinx.coroutines)
    api(libs.kotlinx.json)
}

// The kit carries the protocol's OpenAPI document so LibraryProtocolSchema can check traffic wherever it runs.
tasks.processResources {
    from(rootProject.file("contracts/library/v1.openapi.json")) { into("wordperch/library") }
}
