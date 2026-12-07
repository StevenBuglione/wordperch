plugins {
    alias(libs.plugins.kotlin.multiplatform)
}

kotlin {
    jvmToolchain(17)
    jvm()
    js {
        outputModuleName.set("wordperch-reader-core")
        useEsModules()
        browser()
        generateTypeScriptDefinitions()
        binaries.executable()
    }
    sourceSets {
        jvmTest.dependencies {
            implementation(libs.kotlinx.json)
        }
        commonTest.dependencies {
            implementation(kotlin("test"))
        }
    }
}

tasks.named<ProcessResources>("jvmTestProcessResources") {
    from(rootProject.file("fixtures/v2/reading.json"))
}
