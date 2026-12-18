// The retired Java plugin system's kit checks (#110): the JAR manifest validator and the helper each JAR sample's
// ManifestTest calls. Since #269 the plugin kit makes WebAssembly plugins and tools/plugin-kit/check runs
// `wordperch-plugin check`; this module stays for the JAR samples and the rollback until M10 removes them.
plugins {
    id("wordperch.jvm")
    alias(libs.plugins.kotlin.serialization)
    application
}

dependencies {
    api(project(":plugins:api"))
    implementation(libs.kotlinx.json)
}

application {
    mainClass.set("wordperch.plugin.kit.CheckKt")
}

tasks.named<JavaExec>("run") {
    // Paths are relative to the repository root.
    workingDir = rootProject.projectDir
}

tasks.test {
    // The kit's own tests read the view schema and the JAR samples.
    systemProperty("wordperch.root", rootProject.projectDir.absolutePath)
}
