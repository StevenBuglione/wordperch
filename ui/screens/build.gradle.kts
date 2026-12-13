// The WordPerch app screens, shared by Android (phone, tablet, TV), iPhone, iPad and the web.
plugins {
    id("wordperch.compose")
    alias(libs.plugins.kotlin.serialization)
}

// Keep the version available offline in every Compose client, including Wasm.
val appVersion = providers.fileContents(rootProject.layout.projectDirectory.file("gradle/wordperch-version.txt"))
    .asText.map { it.trim() }
val generateAppVersion by tasks.registering {
    val output = layout.buildDirectory.dir("generated/wordperchVersion")
    inputs.property("appVersion", appVersion)
    outputs.dir(output)
    doLast {
        val number = appVersion.get()
        require(number.matches(Regex("""[0-9]+\.[0-9]+\.[0-9]+""")))
        val label = if (number.startsWith("0.")) "$number Beta" else number
        val file = output.get().file("wordperch/ui/screens/AppVersion.kt").asFile
        file.parentFile.mkdirs()
        file.writeText("package wordperch.ui.screens\n\ninternal const val AppVersion = \"$label\"\n")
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
