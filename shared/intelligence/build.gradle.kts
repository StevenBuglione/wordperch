plugins {
    id("wordperch.jvm")
    `java-test-fixtures`
    alias(libs.plugins.kotlin.serialization)
}

dependencies {
    implementation(libs.kotlinx.json)
    // The in-memory container engine, shared with the server's Claude tests (#175).
    testFixturesImplementation(libs.kotlinx.json)
}

dependencyLocking { lockAllConfigurations() }

kotlin.sourceSets.main { kotlin.srcDir("src/binding/kotlin") }

// The live labs' shared lookup and refusal, and the guard that tests cannot reach a real sign-in (#163). Test classes only.
kotlin.sourceSets.test {
    kotlin.srcDir(rootDir.resolve("shared/lab/src/main/kotlin"))
    kotlin.srcDir(rootDir.resolve("shared/lab/src/test/kotlin"))
}

// Tests cannot find a container engine by themselves (their runtime folder is sealed), so the live sandbox checks
// run only when the sockets are named: -Pwordperch.test.engines=/run/user/<uid>/podman/podman.sock,... (#154).
tasks.test {
    providers.gradleProperty("wordperch.test.engines").orNull?.let { systemProperty("wordperch.test.engines", it) }
    // A static build of tools/dev/opencode/egress for the proxy checks; without it they use the lab's local image.
    providers.gradleProperty("wordperch.test.egress").orNull?.let { systemProperty("wordperch.test.egress", it) }
}
