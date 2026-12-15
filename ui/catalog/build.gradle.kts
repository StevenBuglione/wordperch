// Renders the kit and every app screen to PNG on the desktop JVM, against a fake server, so a
// design change can be reviewed without a device: ./gradlew :ui:catalog:render
plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("org.jetbrains.kotlin.plugin.serialization")
    id("org.jetbrains.compose")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.compose.hot-reload")
}

kotlin {
    jvmToolchain(17)
    jvm("desktop")
    sourceSets {
        named("desktopTest").dependencies { implementation(kotlin("test")) }
        named("desktopMain").dependencies {
            implementation(project(":ui:screens"))
            implementation(compose.desktop.currentOs)
            implementation(libs.ktor.client.mock)
            implementation(libs.kotlinx.json)
            implementation(libs.compose.ui.test)
            // Draws the synthetic PDF fixtures' pages for the original-layout scenes (#124).
            implementation(libs.pdfbox)
            // Reads the synthetic right-to-left CBR fixture for the comic scenes (#125).
            implementation(libs.junrar)
        }
    }
}

tasks.withType<Test>().configureEach {
    // Exercise the same glass renderer as the Playground.
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(21)) })
    systemProperty("java.awt.headless", "true")
}

tasks.register<JavaExec>("render") {
    // The glass library is built for Java 21.
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(21)) })
    group = "verification"
    description = "Renders the kit and screens to build/catalog."
    val compilation = kotlin.jvm("desktop").compilations["main"]
    classpath(compilation.output.allOutputs, compilation.runtimeDependencyFiles)
    mainClass.set("wordperch.ui.catalog.RenderKt")
    jvmArgs("-Djava.awt.headless=true")
    val covers = providers.gradleProperty("covers").orElse("")
    args(
        layout.buildDirectory.dir("catalog").get().asFile.absolutePath,
        rootProject.file("design/fixtures/sample.json").absolutePath,
    )
    argumentProviders.add(CommandLineArgumentProvider { listOfNotNull(covers.get().takeIf { it.isNotBlank() }) })
}

// The shelf-to-reader motion record (#75): frame-by-frame journeys at phone, tablet, TV and web, with and
// without Reduce Motion, into build/motion. WP_MOTION_ONLY=phone,tv limits the frames.
tasks.register<JavaExec>("renderMotion") {
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(21)) })
    group = "verification"
    description = "Records the shelf, book and reader transitions frame by frame to build/motion."
    val compilation = kotlin.jvm("desktop").compilations["main"]
    classpath(compilation.output.allOutputs, compilation.runtimeDependencyFiles)
    mainClass.set("wordperch.ui.catalog.MotionRenderKt")
    jvmArgs("-Djava.awt.headless=true")
    args(
        layout.buildDirectory.dir("motion").get().asFile.absolutePath,
        rootProject.file("design/fixtures/sample.json").absolutePath,
    )
}

// The same scenes split across several JVMs at once: ./gradlew :ui:catalog:renderParallel [-Pshards=6]
// Each JVM renders every nth scene (WP_SHARD=i/n). WP_PARITY_ONLY and WP_LIVE work as for render.
abstract class ShardedRender @javax.inject.Inject constructor(private val exec: ExecOperations) : DefaultTask() {
    @get:Classpath abstract val runtime: ConfigurableFileCollection
    @get:Input abstract val shards: Property<Int>
    @get:Input abstract val arguments: ListProperty<String>
    @get:Internal abstract val launcher: Property<JavaLauncher>

    @TaskAction
    fun renderAll() {
        // Resolve everything here: Gradle's providers can't be queried from the threads below.
        val n = shards.get()
        val java = launcher.get().executablePath.asFile.absolutePath
        val files = runtime.files
        val argv = arguments.get()
        val failed = mutableListOf<Pair<Int, Throwable>>()
        (0 until n).map { i ->
            Thread {
                try {
                    exec.javaexec {
                        setExecutable(java)
                        classpath(files)
                        mainClass.set("wordperch.ui.catalog.RenderKt")
                        jvmArgs("-Djava.awt.headless=true", "-Xmx4g")
                        args(argv)
                        environment("WP_SHARD", "$i/$n")
                    }
                } catch (t: Throwable) { synchronized(failed) { failed += i to t } }
            }.also { it.start() }
        }.forEach { it.join() }
        if (failed.isNotEmpty()) {
            val shardsFailed = failed.map { f -> f.first }.sorted()
            throw GradleException("Render shards $shardsFailed of $n failed; see the output above", failed.first().second)
        }
    }
}

tasks.register<ShardedRender>("renderParallel") {
    group = "verification"
    description = "Renders the kit and screens to build/catalog in several JVMs at once."
    val compilation = kotlin.jvm("desktop").compilations["main"]
    dependsOn(compilation.compileTaskProvider)
    runtime.from(compilation.output.allOutputs, compilation.runtimeDependencyFiles)
    // The glass library is built for Java 21.
    launcher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(21)) })
    shards.set(providers.gradleProperty("shards").map(String::toInt)
        .orElse((Runtime.getRuntime().availableProcessors() / 4).coerceIn(1, 6)))
    val covers = providers.gradleProperty("covers").orElse("")
    arguments.set(providers.provider {
        listOf(layout.buildDirectory.dir("catalog").get().asFile.absolutePath,
            rootProject.file("design/fixtures/sample.json").absolutePath) + listOfNotNull(covers.get().takeIf { it.isNotBlank() })
    })
    outputs.upToDateWhen { false }
}

// The Playground: every real screen in a device frame against the sample library, live-reloaded on each edit.
//   ./gradlew :ui:catalog:hotRunDesktop --auto

// The Playground window without live reload: ./gradlew :ui:catalog:playground (restart it to see an edit).
tasks.register<JavaExec>("playground") {
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(21)) })
    group = "application"
    description = "Opens the Playground: real screens in device frames against the sample library."
    val compilation = kotlin.jvm("desktop").compilations["main"]
    classpath(compilation.output.allOutputs, compilation.runtimeDependencyFiles)
    mainClass.set("wordperch.ui.catalog.PlaygroundKt")
    systemProperty("wp.fixture", rootProject.file("design/fixtures/sample.json").absolutePath)
}

// Writes the Playground's classpath, for launching it with a different Java (the JetBrains Runtime's Wayland mode).
tasks.register("playgroundClasspath") {
    val compilation = kotlin.jvm("desktop").compilations["main"]
    dependsOn(compilation.compileTaskProvider)
    val files = compilation.output.allOutputs + compilation.runtimeDependencyFiles!!
    val out = layout.buildDirectory.file("playground.classpath")
    doLast { out.get().asFile.writeText(files.files.joinToString(":")) }
}
