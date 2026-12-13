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
    implementation(project(":shared:intelligence"))
    implementation(libs.kotlinx.json)
    implementation(libs.nimbus.oauth)
}

dependencyLocking { lockAllConfigurations() }

// Account adapters run only on a reader's own device.
kotlin.sourceSets.main {
    kotlin.srcDir("../../shared/accounts/src/main/kotlin")
    kotlin.srcDir("../../shared/study/src/commonMain/kotlin/wordperch/study/providers")
}
