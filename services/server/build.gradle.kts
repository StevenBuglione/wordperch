plugins {
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.kotlin.serialization)
    application
    id("wordperch.lab")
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
    implementation(libs.openui.lang)
    implementation(project(":shared:core"))
    implementation(project(":shared:intelligence"))
    implementation(project(":services:plugin-host"))
    implementation(project(":plugins:kavita"))
    testImplementation(project(":plugins:testing:library-contract"))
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
    // The vault tests capture every log event to prove no secret is written.
    testImplementation(libs.logback)
    testImplementation(libs.ktor.test)
    testImplementation(testFixtures(project(":plugins:api")))
    testImplementation(testFixtures(project(":shared:intelligence")))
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

version = providers.fileContents(rootProject.layout.projectDirectory.file("gradle/wordperch-version.txt")).asText.get().trim()

tasks.jar {
    manifest { attributes("Implementation-Version" to project.version) }
}

// Keep a running development stack's classpath intact when refreshing the private UI preview.
tasks.register<Sync>("installPlayground") {
    group = "distribution"
    with(distributions.main.get().contents)
    into(layout.buildDirectory.dir("playground/wordperch"))
}

// The live labs' shared lookup and refusal, and the guard that tests cannot reach a real sign-in (#163). Test classes only.
kotlin.sourceSets.test {
    kotlin.srcDir(rootDir.resolve("shared/lab/src/main/kotlin"))
    kotlin.srcDir(rootDir.resolve("shared/lab/src/test/kotlin"))
}
