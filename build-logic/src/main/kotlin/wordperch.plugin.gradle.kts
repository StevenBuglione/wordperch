// A WordPerch plugin, packaged as one JAR the server can load while it runs.
//
// The host provides the plugin API and the Kotlin, coroutines and serialization runtimes, so a
// plugin compiles against them without bundling them. Any other library it depends on with
// `implementation` is copied into the JAR.
plugins {
    id("wordperch.jvm")
    id("org.jetbrains.kotlin.plugin.serialization")
}

val catalog = extensions.getByType<VersionCatalogsExtension>().named("libs")

dependencies {
    "compileOnly"(project(":plugins:api"))
    "compileOnly"(catalog.findLibrary("kotlinx-coroutines").get())
    "testImplementation"(project(":plugins:api"))
}

val provided = listOf("kotlin-stdlib", "annotations-", "kotlinx-coroutines", "kotlinx-serialization", "api.jar")
val bundled = configurations.named("runtimeClasspath").map { classpath ->
    classpath.filter { file -> provided.none { file.name.startsWith(it) } }
}

tasks.named<Jar>("jar") {
    from(bundled.map { files -> files.map { if (it.isDirectory) it else zipTree(it) } })
    duplicatesStrategy = DuplicatesStrategy.EXCLUDE
    exclude("META-INF/*.SF", "META-INF/*.DSA", "META-INF/*.RSA", "META-INF/versions/9/module-info.class", "module-info.class")
    doFirst {
        val manifest = source.files.any { it.invariantSeparatorsPath.endsWith("META-INF/wordperch/plugin.json") }
        check(manifest) { "A plugin needs src/main/resources/META-INF/wordperch/plugin.json." }
    }
}
