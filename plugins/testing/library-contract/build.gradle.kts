// The library provider contract tests and the synthetic library they run against. Every LibraryProvider runs
// LibraryProviderContract: the in-memory fake here, and Kavita against a fake Kavita in :plugins:kavita.
plugins {
    id("wordperch.jvm")
}

dependencies {
    api(project(":plugins:api"))
    api(kotlin("test-junit"))
    api(libs.kotlinx.coroutines)
    testImplementation(libs.kotlinx.json)
}
