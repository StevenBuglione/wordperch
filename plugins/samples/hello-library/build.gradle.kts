// Hello Library: a WordPerch library plugin, scaffolded by tools/plugin-kit/new (#110). Start with AGENTS.md.
plugins {
    id("wordperch.plugin")
}

dependencies {
    // The library contract suite and the synthetic library it checks against.
    testImplementation(project(":plugins:testing:library-contract"))
    // The kit's manifest check, which ManifestTest runs.
    testImplementation(project(":plugins:kit"))
}
