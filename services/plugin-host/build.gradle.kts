// Loads, upgrades and unloads plugins while the server runs.
plugins {
    id("wordperch.jvm")
    alias(libs.plugins.kotlin.serialization)
}

dependencies {
    api(project(":plugins:api"))
    implementation(libs.kotlinx.coroutines)
    // The Wasm plugin spike (#94): off unless PluginHost.Options.wasmPlugins is set.
    implementation(libs.chicory.runtime)
    implementation(libs.chicory.compiler)
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(project(":plugins:testing:library-contract"))
    testImplementation(project(":plugins:samples:hello-library"))
}

// The tests load real plugin JARs built from the fixture projects.
// The plugin kit's samples (#110) are installed here too, as an owner would install them.
val fixtures = listOf("greeter-v1", "greeter-v2", "broken", "hook-recorder", "view-lab", "boundary-lab").associateWith { ":plugins:testing:$it" } +
    listOf("hello-library", "hello-provider", "hello-assistant").associateWith { ":plugins:samples:$it" }
val fixtureJars = fixtures.mapValues { (name, path) ->
    configurations.create("fixture-$name") {
        isCanBeConsumed = false
        isTransitive = false
    }.also { dependencies.add(it.name, project(path)) }
}

tasks.test {
    for ((name, configuration) in fixtureJars) {
        inputs.files(configuration)
        jvmArgumentProviders += CommandLineArgumentProvider { listOf("-Dfixture.$name=${configuration.singleFile}") }
    }
}

// The Rust guest of the Wasm spike, built by plugins/wasm-samples/hello-library/build and committed as a binary.
tasks.test {
    val guest = rootProject.layout.projectDirectory.file("plugins/wasm-samples/hello-library/hello_library.wasm")
    inputs.file(guest).withPropertyName("wasmGuest").withPathSensitivity(PathSensitivity.NONE)
    systemProperty("wasm.hello-library", guest.asFile.absolutePath)
}
