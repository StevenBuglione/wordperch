plugins {
    id("wordperch.plugin")
}

dependencies {
    testImplementation(libs.kotlinx.coroutines)
}

tasks.test {
    // OpenLibraryVectorsTest checks the vectors for the plugin's WebAssembly rewrite (#269), from recorded responses
    // only; `-Pwordperch.test.writePluginVectors=true` writes them again.
    systemProperty("wordperch.projectRoot", rootProject.projectDir.absolutePath)
    inputs.dir(rootProject.file("tests/fixtures/plugins/openlibrary")).withPropertyName("openLibraryVectors")
        .withPathSensitivity(PathSensitivity.RELATIVE)
    val writePluginVectors = providers.gradleProperty("wordperch.test.writePluginVectors")
    writePluginVectors.orNull?.let { systemProperty("wordperch.test.writePluginVectors", it) }
    outputs.upToDateWhen { !writePluginVectors.isPresent }
}
