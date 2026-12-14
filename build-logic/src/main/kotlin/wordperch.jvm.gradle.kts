// A Kotlin/JVM module of the WordPerch server side.
plugins {
    id("org.jetbrains.kotlin.jvm")
    id("wordperch.test-isolation")
}

kotlin {
    jvmToolchain(17)
    compilerOptions {
        allWarningsAsErrors.set(false)
        freeCompilerArgs.add("-Xjsr305=strict")
    }
}

dependencies {
    "testImplementation"(kotlin("test"))
}

tasks.withType<Test>().configureEach {
    useJUnit()
}
