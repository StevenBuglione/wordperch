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
    implementation(libs.jsoup)
    implementation(libs.commons.compress)
    implementation(project(":shared:core"))
    implementation(libs.ktor.content)
    implementation(libs.ktor.json)
    implementation(libs.ktor.errors)
    implementation(libs.ktor.rate.limit)
    implementation(libs.ktor.partial.content)
    implementation(libs.kotlinx.json)
    implementation(libs.sqlite)
    implementation(libs.flyway)
    runtimeOnly(libs.logback)
    testImplementation(kotlin("test"))
    testImplementation(libs.ktor.test)
    testImplementation(libs.db.scheduler)
}

dependencyLocking {
    lockAllConfigurations()
}

tasks.test {
    systemProperty("wordperch.projectRoot", rootProject.projectDir.absolutePath)
    systemProperty("wordperch.testClassPath", sourceSets.test.get().runtimeClasspath.asPath)
    inputs.property("readingLoadSeconds", providers.environmentVariable("WORDPERCH_READING_LOAD_SECONDS").orElse(""))
    val readingLoadReport = providers.environmentVariable("WORDPERCH_READING_LOAD_REPORT")
    outputs.upToDateWhen { !readingLoadReport.isPresent }
}
