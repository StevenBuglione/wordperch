// The AI provider contract suite (#96, #71): the checks every provider and every modality provider passes before core
// registers it, the fake provider and the modality stand-ins they run against. OpenRouter, Ollama and the other
// built-in providers run it in :services:server, the JAR samples (scaffolded by the retired Java plugin kit) in their own
// tests, and the fake and stand-ins here.
plugins {
    id("wordperch.jvm")
}

dependencies {
    api(project(":plugins:api"))
    api(kotlin("test-junit"))
    api(libs.kotlinx.coroutines)
    // The suite reads what a provider logs through SLF4J, so a key or code that reaches a log fails the check.
    implementation(libs.logback)
}
