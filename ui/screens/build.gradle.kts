// The WordPerch app screens, shared by Android (phone, tablet, TV), iPhone, iPad and the web.
plugins {
    id("wordperch.compose")
    alias(libs.plugins.kotlin.serialization)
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
