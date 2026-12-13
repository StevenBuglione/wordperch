plugins {
    id("wordperch.jvm")
    alias(libs.plugins.kotlin.serialization)
    application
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
