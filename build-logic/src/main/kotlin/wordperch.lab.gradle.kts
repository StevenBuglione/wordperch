// The live labs' own source set, src/lab/kotlin (#168). A lab is a manual entry point that may sign in
// with a real account, so it never compiles or runs with the tests: `test` cannot see `lab`, while a lab
// reuses the module's main code and its test fixtures and helpers. Build the classes on request with
// `:<module>:labClasses`, and run them through the launchers in tools/dev. See provider-lab.md.
plugins {
    id("org.jetbrains.kotlin.jvm")
}

val sourceSets = extensions.getByType<SourceSetContainer>()
sourceSets.create("lab")

kotlin {
    target.compilations.named("lab") {
        associateWith(target.compilations.getByName("main"))
        associateWith(target.compilations.getByName("test"))
    }
}

configurations.named("labImplementation") { extendsFrom(configurations.getByName("testImplementation")) }
configurations.named("labRuntimeOnly") { extendsFrom(configurations.getByName("testRuntimeOnly")) }
