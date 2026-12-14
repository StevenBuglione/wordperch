// The plugin developer kit's checks (#110): the manifest validator behind tools/plugin-kit/check, and the helper each
// scaffolded plugin's ManifestTest calls. Plugin authors use it from tests only; it is never packaged into a plugin.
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
    // tools/plugin-kit/check passes paths relative to where it was run.
    workingDir = rootProject.projectDir
}

tasks.test {
    // The kit's own tests read the templates, the schema and the samples.
    systemProperty("wordperch.root", rootProject.projectDir.absolutePath)
}
