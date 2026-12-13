// Loads, upgrades and unloads plugins while the server runs.
plugins {
    id("wordperch.jvm")
    alias(libs.plugins.kotlin.serialization)
}

dependencies {
    api(project(":plugins:api"))
    implementation(libs.kotlinx.coroutines)
    testImplementation(libs.kotlinx.coroutines.test)
}

// The tests load real plugin JARs built from the fixture projects.
val fixtures = listOf("greeter-v1", "greeter-v2", "broken")
val fixtureJars = fixtures.associateWith { name ->
    configurations.create("fixture-$name") {
        isCanBeConsumed = false
        isTransitive = false
    }.also { dependencies.add(it.name, project(":plugins:testing:$name")) }
}

tasks.test {
    for ((name, configuration) in fixtureJars) {
        inputs.files(configuration)
        jvmArgumentProviders += CommandLineArgumentProvider { listOf("-Dfixture.$name=${configuration.singleFile}") }
    }
}
