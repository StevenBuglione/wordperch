// The WordPerch design kit in Compose: shared components sized per device from ui:tokens.
plugins {
    id("wordperch.compose")
}

kotlin {
    sourceSets.commonMain.dependencies {
        api(project(":ui:tokens"))
        api(libs.compose.components.resources)
        api(libs.backdrop)
    }
}

// Compose expects one resource root per source set. Only the kit uses private wall assets.
val prepareKitResources by tasks.registering(Sync::class) {
    from(layout.projectDirectory.dir("src/commonMain/composeResources"))
    from(rootProject.layout.projectDirectory.dir("shared/i18n/kit"))
    into(layout.buildDirectory.dir("generated/kitResources"))
}

compose.resources {
    customDirectory("commonMain", layout.dir(prepareKitResources.map { it.destinationDir }))
    packageOfResClass = "wordperch.ui.kit.resources"
    publicResClass = false
}
