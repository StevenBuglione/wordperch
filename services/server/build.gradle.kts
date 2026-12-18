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
    // Text PDFs become reading text on the server (#124).
    implementation(libs.pdfbox)
    // Comic archives (#125): 7z (with XZ for its LZMA) and RAR, all pure Java, and WebP pages.
    implementation(libs.commons.compress)
    implementation(libs.xz)
    implementation(libs.junrar)
    implementation(libs.imageio.webp)
    // Google's Brotli decoder, to unpack WOFF2 fonts a reader uploads (#144).
    implementation(libs.brotli.dec)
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
    implementation(libs.ktor.server.websockets)
    implementation(libs.kotlinx.json)
    implementation(libs.sqlite)
    implementation(libs.flyway)
    runtimeOnly(libs.logback)
    testImplementation(kotlin("test"))
    // The vault tests capture every log event to prove no secret is written.
    testImplementation(libs.logback)
    testImplementation(libs.ktor.test)
    testImplementation(testFixtures(project(":plugins:api")))
    testImplementation(project(":plugins:testing:provider-contract"))
    testImplementation(testFixtures(project(":shared:intelligence")))
    // A real MCP client for the /mcp contract tests (#109); the server side is WordPerch's own.
    testImplementation(libs.mcp.client)
    // The apps' own client, for the live voice's handshake and frames (#170).
    testImplementation(project(":shared:client"))
}

dependencyLocking {
    lockAllConfigurations()
}

// The plugin tests install real plugin JARs built from the fixture projects.
val pluginFixtures = listOf("greeter-v1", "greeter-v2", "hook-recorder", "view-lab", "boundary-lab").associateWith { name ->
    configurations.create("fixture-$name") {
        isCanBeConsumed = false
        isTransitive = false
    }.also { dependencies.add(it.name, project(":plugins:testing:$name")) }
}

tasks.test {
    // A failing test prints its whole assertion message, so the main gate's log says why (the benchmark's report is in it).
    testLogging { exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL }
    // ContractCoverageTest reads the contract, which the Rust types now generate: a contract-only change must rerun it.
    inputs.file(rootProject.file("contracts/v2/setup.openapi.json")).withPropertyName("contract").withPathSensitivity(PathSensitivity.RELATIVE)
    // The tests' stand-in Kavita servers are the JDK's HttpServer, which writes a response's headers and body apart with
    // Nagle's algorithm on: each request could then wait ~40 ms for the client's delayed ACK, a delay no real library has.
    systemProperty("sun.net.httpserver.nodelay", "true")
    for ((name, configuration) in pluginFixtures) {
        inputs.files(configuration)
        jvmArgumentProviders += CommandLineArgumentProvider { listOf("-Dfixture.$name=${configuration.singleFile}") }
    }
    systemProperty("wordperch.projectRoot", rootProject.projectDir.absolutePath)
    // CryptoVectorsTest checks the Rust crate's fixture; `-Pwordperch.test.writeCryptoVectors=true` makes its Kotlin part again.
    inputs.dir(rootProject.file("tests/fixtures/crypto")).withPropertyName("cryptoVectors").withPathSensitivity(PathSensitivity.RELATIVE)
    val writeCryptoVectors = providers.gradleProperty("wordperch.test.writeCryptoVectors")
    writeCryptoVectors.orNull?.let { systemProperty("wordperch.test.writeCryptoVectors", it) }
    outputs.upToDateWhen { !writeCryptoVectors.isPresent }
    // Its Web Push part (webpush.json): `-Pwordperch.test.writePushVectors=true` makes the Kotlin part again.
    val writePushVectors = providers.gradleProperty("wordperch.test.writePushVectors")
    writePushVectors.orNull?.let { systemProperty("wordperch.test.writePushVectors", it) }
    outputs.upToDateWhen { !writePushVectors.isPresent }
    // ReadingRuleVectorsTest checks the reading rules' vectors for the Rust server; `-Pwordperch.test.writeReadingRules=true` writes them.
    inputs.dir(rootProject.file("tests/fixtures/reading-rules")).withPropertyName("readingRules").withPathSensitivity(PathSensitivity.RELATIVE)
    val writeReadingRules = providers.gradleProperty("wordperch.test.writeReadingRules")
    writeReadingRules.orNull?.let { systemProperty("wordperch.test.writeReadingRules", it) }
    outputs.upToDateWhen { !writeReadingRules.isPresent }
    // AssistantVectorsTest checks the reader's no-model Intelligence vectors; `-Pwordperch.test.writeAssistantVectors=true` writes them.
    inputs.dir(rootProject.file("tests/fixtures/assistant")).withPropertyName("assistantVectors").withPathSensitivity(PathSensitivity.RELATIVE)
    val writeAssistantVectors = providers.gradleProperty("wordperch.test.writeAssistantVectors")
    writeAssistantVectors.orNull?.let { systemProperty("wordperch.test.writeAssistantVectors", it) }
    outputs.upToDateWhen { !writeAssistantVectors.isPresent }
    // FormatVectorsTest checks the book-format vectors for the Rust server; `-Pwordperch.test.writeFormatVectors=true` writes them.
    for (books in listOf("formats", "ebooks", "comics", "pdf", "fonts"))
        inputs.dir(rootProject.file("tests/fixtures/$books")).withPropertyName("formatVectors-$books").withPathSensitivity(PathSensitivity.RELATIVE)
    val writeFormatVectors = providers.gradleProperty("wordperch.test.writeFormatVectors")
    writeFormatVectors.orNull?.let { systemProperty("wordperch.test.writeFormatVectors", it) }
    outputs.upToDateWhen { !writeFormatVectors.isPresent }
    // OpdsVectorsTest checks the OPDS vectors for the Rust server; `-Pwordperch.test.writeOpdsVectors=true` writes them.
    inputs.dir(rootProject.file("tests/fixtures/opds")).withPropertyName("opdsVectors").withPathSensitivity(PathSensitivity.RELATIVE)
    val writeOpdsVectors = providers.gradleProperty("wordperch.test.writeOpdsVectors")
    writeOpdsVectors.orNull?.let { systemProperty("wordperch.test.writeOpdsVectors", it) }
    outputs.upToDateWhen { !writeOpdsVectors.isPresent }
    // OpenUiVectorsTest checks the OpenUI parser's vectors for the Rust server; `-Pwordperch.test.writeOpenUiVectors=true` writes them.
    inputs.dir(rootProject.file("tests/fixtures/openui")).withPropertyName("openUiVectors").withPathSensitivity(PathSensitivity.RELATIVE)
    val writeOpenUiVectors = providers.gradleProperty("wordperch.test.writeOpenUiVectors")
    writeOpenUiVectors.orNull?.let { systemProperty("wordperch.test.writeOpenUiVectors", it) }
    outputs.upToDateWhen { !writeOpenUiVectors.isPresent }
    // The Intelligence vectors (#268): `-Pwordperch.test.writeIntelligenceVectors=true` writes them again.
    inputs.dir(rootProject.file("tests/fixtures/intelligence")).withPropertyName("intelligenceVectors").withPathSensitivity(PathSensitivity.RELATIVE)
    val writeIntelligenceVectors = providers.gradleProperty("wordperch.test.writeIntelligenceVectors")
    writeIntelligenceVectors.orNull?.let { systemProperty("wordperch.test.writeIntelligenceVectors", it) }
    outputs.upToDateWhen { !writeIntelligenceVectors.isPresent }
    // PluginVectorsTest checks the plugin vectors for the Rust plugin host (#269); `-Pwordperch.test.writePluginVectors=true` writes them.
    inputs.dir(rootProject.file("tests/fixtures/plugins")).withPropertyName("pluginVectors").withPathSensitivity(PathSensitivity.RELATIVE)
    val writePluginVectors = providers.gradleProperty("wordperch.test.writePluginVectors")
    writePluginVectors.orNull?.let { systemProperty("wordperch.test.writePluginVectors", it) }
    outputs.upToDateWhen { !writePluginVectors.isPresent }
    // RouteTreeVectorsTest checks Ktor's routing tree the Rust front door resolves misses against (#270);
    // `-Pwordperch.test.writeRouteTree=true` writes it again.
    inputs.file(rootProject.file("crates/wordperch-http/src/api/fallback/kotlin-routes.txt")).withPropertyName("routeTree").withPathSensitivity(PathSensitivity.RELATIVE)
    val writeRouteTree = providers.gradleProperty("wordperch.test.writeRouteTree")
    writeRouteTree.orNull?.let { systemProperty("wordperch.test.writeRouteTree", it) }
    outputs.upToDateWhen { !writeRouteTree.isPresent }
    // FlywayHistoryFixtureTest checks the store fixtures, schema and history table included (#270);
    // `-Pwordperch.test.writeStoreFixtures=true` (or WORDPERCH_WRITE_STORE_FIXTURES=1) writes them again.
    inputs.dir(rootProject.file("tests/fixtures/store")).withPropertyName("storeFixtures").withPathSensitivity(PathSensitivity.RELATIVE)
    val writeStoreFixtures = providers.gradleProperty("wordperch.test.writeStoreFixtures")
    writeStoreFixtures.orNull?.let { systemProperty("wordperch.test.writeStoreFixtures", it) }
    outputs.upToDateWhen { !writeStoreFixtures.isPresent }
    // ZoneVectorsTest checks the JDK's time-zone vectors for the Rust server (#270); `-Pwordperch.test.writeZoneVectors=true` writes them.
    inputs.dir(rootProject.file("tests/fixtures/time")).withPropertyName("zoneVectors").withPathSensitivity(PathSensitivity.RELATIVE)
    val writeZoneVectors = providers.gradleProperty("wordperch.test.writeZoneVectors")
    writeZoneVectors.orNull?.let { systemProperty("wordperch.test.writeZoneVectors", it) }
    outputs.upToDateWhen { !writeZoneVectors.isPresent }
    // Claude's live parity check (#175) runs only when every part is named: the engine sockets, and static builds of
    // tools/dev/opencode's egress proxy, volume helper and stand-in Claude. It uses no account.
    // OpenCode's live check (#157) also needs the relay, OpenCode's program, its C library and a free-only lab key.
    for (name in listOf("engines", "egress", "prepare", "claude", "launch", "relay", "tools", "opencode", "glibc", "openrouterKey"))
        providers.gradleProperty("wordperch.test.$name").orNull?.let { systemProperty("wordperch.test.$name", it) }
    // OpenCode's program is 274 MB, and its image is built in memory as the server does it.
    if (providers.gradleProperty("wordperch.test.opencode").isPresent) maxHeapSize = "3g"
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

// What this server says about itself (#45): its version, the build number a household release gives it
// (`-PwordperchBuild`, 0 for a development build), and Release Please's changelog for the release-notes page.
val wordperchBuild = providers.gradleProperty("wordperchBuild").orElse("0")
val changelog = rootProject.layout.projectDirectory.file("CHANGELOG.md")
val generateReleaseInfo by tasks.registering {
    val output = layout.buildDirectory.dir("generated/releaseInfo")
    val number = project.version.toString()
    inputs.property("version", number)
    inputs.property("build", wordperchBuild)
    inputs.files(changelog).optional().withPropertyName("changelog")
    outputs.dir(output)
    doLast {
        val build = wordperchBuild.get()
        require(build.matches(Regex("[0-9]{1,9}"))) { "wordperchBuild must be a build number" }
        val folder = output.get().dir("wordperch").asFile
        folder.deleteRecursively()
        folder.mkdirs()
        folder.resolve("release.properties").writeText("version=$number\nbuild=$build\n")
        val notes = changelog.asFile
        if (notes.isFile) notes.copyTo(folder.resolve("CHANGELOG.md"))
    }
}
sourceSets.main { resources.srcDir(generateReleaseInfo) }

// The live labs' shared lookup and refusal, and the guard that tests cannot reach a real sign-in (#163). Test classes only.
kotlin.sourceSets.test {
    kotlin.srcDir(rootDir.resolve("shared/lab/src/main/kotlin"))
    kotlin.srcDir(rootDir.resolve("shared/lab/src/test/kotlin"))
}

// The egress proxy that agent containers reach the internet through (#154, #176). It ships with the server for each
// Linux architecture an engine (or the Linux VM of Docker Desktop or Podman machine) runs, in its own jar on the
// distribution's classpath. It is built here from tools/dev/opencode/egress with the local Go (WORDPERCH_GO or `go` on
// PATH), as a static binary; nothing is downloaded (GOPROXY=off). Without Go the distribution is built without it, and
// agent programs then refuse to start; `-Pwordperch.egress=required` (household releases) fails the build instead.
// Tests never need it: they use stand-ins.
val egressSource = rootDir.resolve("tools/dev/opencode")
val egressOutput = layout.buildDirectory.dir("egress/classes")
val goTool: String? = providers.environmentVariable("WORDPERCH_GO").orNull?.takeIf { File(it).canExecute() }
    ?: System.getenv("PATH").orEmpty().split(File.pathSeparator).map { File(it, "go") }.firstOrNull { it.canExecute() }?.path
val egressRequired = providers.gradleProperty("wordperch.egress").orNull == "required"
// Beside the proxy, the volume helper (#175): a static stand-in for /bin/sh that runs only the sandbox's fixed
// ownership step, so a reader's new volume is prepared without any downloaded image. And Claude's launcher (#175),
// which runs Claude on a copy of a read-only sign-in and hands a refreshed one back to the server. And OpenCode's key
// relay (#157), which holds a reader's OpenRouter key outside OpenCode's container and pins its model and routing. And
// WordPerch's tools (#157), which serve one reader's book to one OpenCode task over MCP.
val egressBinaries = listOf("amd64", "arm64").flatMap { arch -> listOf("egress", "prepare", "claudelaunch", "relay", "tools").map { program ->
    tasks.register<Exec>("${program}Linux${arch.replaceFirstChar(Char::uppercase)}") {
        group = "distribution"
        description = "Builds the agent runtime's $program program for linux/$arch with the local Go."
        val output = egressOutput.map { it.file("wordperch/agent/$program-linux-$arch") }
        val cache = layout.buildDirectory.dir("egress/go")
        inputs.dir(egressSource.resolve(program))
        inputs.file(egressSource.resolve("go.mod"))
        outputs.file(output)
        onlyIf("Go is installed") {
            if (goTool == null && egressRequired) throw GradleException("Go is needed to build the egress proxy (set WORDPERCH_GO or put go on PATH)")
            if (goTool == null) logger.warn("Go not found: the server is built without the egress proxy, so agent programs cannot start.")
            goTool != null
        }
        workingDir(egressSource)
        executable(goTool ?: "go")
        environment("CGO_ENABLED", "0")
        environment("GOOS", "linux")
        environment("GOARCH", arch)
        environment("GOPROXY", "off")
        environment("GOTOOLCHAIN", "local")
        environment("GOFLAGS", "-trimpath -mod=mod -buildvcs=false")
        environment("GOCACHE", cache.get().dir("cache").asFile.path)
        environment("GOPATH", cache.get().dir("path").asFile.path)
        args("build", "-ldflags=-s -w -buildid=", "-o", output.get().asFile.path, "./$program")
    }
} }
val egressJar = tasks.register<Jar>("egressJar") {
    group = "distribution"
    archiveBaseName = "wordperch-egress"
    from(egressOutput)
    dependsOn(egressBinaries)
}
tasks.named<CreateStartScripts>("startScripts") { classpath = classpath!! + files(egressJar) }
distributions.main { contents { into("lib") { from(egressJar) } } }
