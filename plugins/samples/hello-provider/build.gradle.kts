// Hello Provider: a WordPerch AI provider plugin, scaffolded by tools/plugin-kit/new (#110). Start with AGENTS.md.
plugins {
    id("wordperch.plugin")
}

dependencies {
    // The AI provider contract suite.
    testImplementation(testFixtures(project(":plugins:api")))
    // The kit's manifest check, which ManifestTest runs.
    testImplementation(project(":plugins:kit"))
}
