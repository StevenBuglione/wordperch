plugins {
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.kotlin.serialization)
    application
}

kotlin {
    jvmToolchain(17)
}

application {
    mainClass = "wordperch.server.MainKt"
    applicationName = "wordperch"
}

dependencies {
    implementation(libs.ktor.netty)
    implementation(libs.ktor.client)
    implementation(libs.tink)
    implementation(libs.ktor.content)
    implementation(libs.ktor.json)
    implementation(libs.ktor.errors)
    implementation(libs.kotlinx.json)
    implementation(libs.sqlite)
    implementation(libs.flyway)
    runtimeOnly(libs.logback)
    testImplementation(kotlin("test"))
    testImplementation(libs.ktor.test)
}

dependencyLocking {
    lockAllConfigurations()
}
