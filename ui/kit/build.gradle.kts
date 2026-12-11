// The WordPerch design kit in Compose: the Pencil kit's components, sized per device from ui:tokens.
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

compose.resources {
    packageOfResClass = "wordperch.ui.kit.resources"
    publicResClass = false
}
