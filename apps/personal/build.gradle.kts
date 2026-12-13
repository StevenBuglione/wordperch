plugins {
    id("org.jetbrains.kotlin.multiplatform")
    id("org.jetbrains.compose")
    id("org.jetbrains.kotlin.plugin.compose")
}

kotlin {
    jvmToolchain(17)
    jvm("desktop")
    sourceSets.named("desktopMain").dependencies {
        implementation(project(":ui:kit"))
        implementation(project(":apps:connector"))
        implementation(compose.desktop.currentOs)
    }
    sourceSets.named("desktopTest").dependencies {
        implementation(libs.compose.ui.test)
        implementation(kotlin("test-junit"))
    }
}

tasks.named<Test>("desktopTest") {
    javaLauncher.set(javaToolchains.launcherFor { languageVersion.set(JavaLanguageVersion.of(21)) })
    systemProperty("java.awt.headless", "true")
    systemProperty("wp.preview", layout.buildDirectory.dir("review").get().asFile.absolutePath)
}

// Keep artifact paths intact. AndroidX and JetBrains can publish distinct same-named jars.
tasks.register("desktopClasspath") {
    val compilation = kotlin.jvm("desktop").compilations["main"]
    val files = compilation.output.allOutputs + compilation.runtimeDependencyFiles!!
    dependsOn(files)
    val target = layout.buildDirectory.file("desktop.classpath")
    doLast { target.get().asFile.writeText(files.asPath) }
}
