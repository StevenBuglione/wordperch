// The WordPerch app screens, shared by Android (phone, tablet, TV), iPhone, iPad and the web.
plugins {
    id("wordperch.compose")
    alias(libs.plugins.kotlin.serialization)
}

// Keep the version available offline in every Compose client, including Wasm.
val appVersion = providers.fileContents(rootProject.layout.projectDirectory.file("gradle/wordperch-version.txt"))
    .asText.map { it.trim() }
// The household build number (#45): `-PwordperchBuild` for Android and the web, Xcode's CURRENT_PROJECT_VERSION for
// iPhone and iPad (Xcode passes its build settings to the Gradle phase). 0 is a development build.
val appBuild = providers.gradleProperty("wordperchBuild").orElse(providers.environmentVariable("CURRENT_PROJECT_VERSION")).orElse("0")
val generateAppVersion by tasks.registering {
    val output = layout.buildDirectory.dir("generated/wordperchVersion")
    inputs.property("appVersion", appVersion)
    inputs.property("appBuild", appBuild)
    outputs.dir(output)
    doLast {
        val build = appBuild.get().trim()
        require(build.matches(Regex("[0-9]{1,9}"))) { "The build number must be a whole number" }
        val number = appVersion.get()
        require(number.matches(Regex("""[0-9]+\.[0-9]+\.[0-9]+""")))
        val label = if (number.startsWith("0.")) "$number Beta" else number
        val file = output.get().file("wordperch/ui/screens/AppVersion.kt").asFile
        file.parentFile.mkdirs()
        file.writeText("package wordperch.ui.screens\n\ninternal const val AppVersion = \"$label\"\n\n" +
            "/** The household build number this app was built with; 0 for a development build. */\n" +
            "internal const val AppBuild = ${build.toInt()}\n")
    }
}

kotlin {
    // iPhone and iPad link the screens as one static framework, built by Xcode's build phase.
    listOf(iosArm64(), iosSimulatorArm64()).forEach { target ->
        target.binaries.framework {
            baseName = "WordPerchUI"
            isStatic = true
        }
    }
    sourceSets {
        commonMain { kotlin.srcDir(generateAppVersion) }
        commonMain.dependencies {
            api(project(":ui:kit"))
            api(project(":shared:client"))
            implementation(libs.compose.components.resources)
        }
        commonTest.dependencies {
            implementation(libs.ktor.client.mock)
            implementation(libs.kotlinx.coroutines.test)
        }
    }
}

// DeviceBundleTest (#105) reads the store builds' build files and sources, so a change to any of them reruns it.
tasks.named<Test>("desktopTest") {
    val root = rootProject.layout.projectDirectory
    inputs.files(root.file("gradle/libs.versions.toml"), fileTree(root) { include("apps/android/**/*.kts", "ui/**/build.gradle.kts", "shared/**/build.gradle.kts") ; exclude("**/build/**") })
        .withPropertyName("storeBuildFiles").withPathSensitivity(PathSensitivity.RELATIVE)
    inputs.files(fileTree(root.dir("apps/android/src")) { exclude("**/build/**") }, fileTree(root.dir("apps/ios")) { exclude("**/build/**", "**/*.xcodeproj/**") },
        fileTree(root.dir("ui")) { include("*/src/**") }, fileTree(root.dir("shared/core/src")), fileTree(root.dir("shared/client/src")))
        .withPropertyName("storeBuildSources").withPathSensitivity(PathSensitivity.RELATIVE)
}
