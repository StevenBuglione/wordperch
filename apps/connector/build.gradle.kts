plugins {
    id("wordperch.jvm")
    alias(libs.plugins.kotlin.serialization)
    application
    id("wordperch.lab")
}

application {
    mainClass = "wordperch.connector.MainKt"
    applicationName = "wordperch-connector"
}

dependencies {
    implementation(project(":shared:core"))
    implementation(project(":shared:intelligence"))
    implementation(libs.kotlinx.json)
    implementation(libs.nimbus.oauth)
}

dependencyLocking { lockAllConfigurations() }

// Account adapters run only on a reader's own device.
kotlin.sourceSets.main {
    kotlin.srcDir("../../shared/accounts/src/main/kotlin")
}

kotlin.sourceSets.test {
    kotlin.srcDir("../../shared/accounts/src/test/kotlin")
}

// The live labs' shared lookup and refusal, and the guard that tests cannot reach a real sign-in (#163). Test classes only.
kotlin.sourceSets.test {
    kotlin.srcDir(rootDir.resolve("shared/lab/src/main/kotlin"))
    kotlin.srcDir(rootDir.resolve("shared/lab/src/test/kotlin"))
}
