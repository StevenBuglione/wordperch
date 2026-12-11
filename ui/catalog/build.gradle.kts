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
        named("desktopMain").dependencies {
            implementation(project(":ui:screens"))
            implementation(compose.desktop.currentOs)
            implementation(libs.ktor.client.mock)
            implementation(libs.kotlinx.json)
            implementation(libs.compose.ui.test)
        }
    }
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
