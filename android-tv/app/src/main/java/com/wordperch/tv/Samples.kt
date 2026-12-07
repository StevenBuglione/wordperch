package com.wordperch.tv

internal val sampleBooks = listOf(
    Entry("sample:atlas", "The Night Atlas", "Amelia Vale", "An illustrated journey through the night sky."),
    Entry("sample:shore", "The Listening Shore", "Lena Calder", "A field guide to coastal sound."),
    Entry("sample:orchard", "The Orchard Year", "Robin Mercer", "Notes on tending a small orchard through four seasons."),
    Entry("sample:lines", "Between the Lines", "Ellis Rowan", "A collection about memory, maps, and the stories we keep."),
)

internal val sampleNotes = listOf(
    Entry("sample:note1", "The Night Atlas", "Chapter 2 · Finding north",
        "Follow the two outer stars of the Big Dipper up to Polaris. Make a small sketch with the pointer stars, then compare it to what I can see from the porch."),
    Entry("sample:note2", "The Listening Shore", "Chapter 1 · Low tide",
        "The opening description makes the beach sound empty. Start listening for the separate rhythms before looking for their source."),
)

internal val sampleTree = Scene("sample:tree", "The Vale family", "Example board", "tree", listOf(
    Node("mara", "Mara Vale", "Parent of Rowan and Sylvie."),
    Node("rowan", "Rowan Vale", "Child of Mara. Parent of Theo.", "mara"),
    Node("sylvie", "Sylvie Vale", "Child of Mara.", "mara"),
    Node("theo", "Theo Vale", "Child of Rowan.", "rowan"),
))

internal val sampleGuide = Scene("sample:guide", "Find north by starlight", "From The Night Atlas · Chapter 2 notes", "guide", listOf(
    Node("dipper", "Find the Big Dipper", "Look for four stars that form the bowl and three that form a bent handle."),
    Node("pointers", "Use the pointer stars", "Trace a line upward from the two outer stars on the bowl’s edge."),
    Node("polaris", "Find Polaris", "Look for a bright star about five times the gap between the two pointer stars."),
))
