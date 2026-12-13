plugins {
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.kotlin.serialization)
    application
}

kotlin {
    jvmToolchain(17)
    sourceSets.main { kotlin.srcDir("../../shared/study/src/commonMain/kotlin") }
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
    implementation(libs.openui.lang)
    implementation(libs.commons.compress)
    implementation(project(":shared:core"))
    implementation(project(":shared:intelligence"))
    implementation(project(":services:plugin-host"))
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

// The plugin tests install real plugin JARs built from the fixture projects.
val pluginFixtures = listOf("greeter-v1", "greeter-v2").associateWith { name ->
    configurations.create("fixture-$name") {
        isCanBeConsumed = false
        isTransitive = false
    }.also { dependencies.add(it.name, project(":plugins:testing:$name")) }
}

tasks.test {
    for ((name, configuration) in pluginFixtures) {
        inputs.files(configuration)
        jvmArgumentProviders += CommandLineArgumentProvider { listOf("-Dfixture.$name=${configuration.singleFile}") }
    }
    systemProperty("wordperch.projectRoot", rootProject.projectDir.absolutePath)
    val testClassPath = sourceSets.test.get().runtimeClasspath
    jvmArgumentProviders += CommandLineArgumentProvider { listOf("-Dwordperch.testClassPath=${testClassPath.asPath}") }
    val testLocalModel = providers.environmentVariable("WP_TEST_PINNED_OLLAMA").orElse("0")
    inputs.property("testLocalModel", testLocalModel)
    val evaluateExplain = providers.environmentVariable("WP_TEST_EXPLAIN_QUALITY").orElse("0")
    inputs.property("evaluateExplain", evaluateExplain)
    outputs.upToDateWhen { evaluateExplain.get() != "1" }
    outputs.upToDateWhen { testLocalModel.get() != "1" }
    inputs.property("readingLoadSeconds", providers.environmentVariable("WORDPERCH_READING_LOAD_SECONDS").orElse(""))
    val readingLoadReport = providers.environmentVariable("WORDPERCH_READING_LOAD_REPORT")
    outputs.upToDateWhen { !readingLoadReport.isPresent }
}

version = "2.0.0"

tasks.jar {
    manifest { attributes("Implementation-Version" to project.version) }
}

// Keep a running development stack's classpath intact when refreshing the private UI preview.
tasks.register<Sync>("installPlayground") {
    group = "distribution"
    with(distributions.main.get().contents)
    into(layout.buildDirectory.dir("playground/wordperch"))
}
