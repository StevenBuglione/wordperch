plugins {
    id("wordperch.jvm")
    alias(libs.plugins.kotlin.serialization)
}

dependencies { implementation(libs.kotlinx.json) }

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
}
