package wordperch.ui.catalog.preview

/** Fictional embedded book records. Covers follow the order of the two six-jacket atlases. */
internal data class SampleBook(
    val title: String, val author: String, val genre: String, val year: Int,
    val summary: String, val excerpt: String,
)

internal val sampleBooks = listOf(
    SampleBook(BOOK, "Mae Linden", "Mystery", 2024,
        "At the last crossing before high tide, a mapmaker’s daughter must decide who can be trusted with a key.",
        PASSAGE),
    SampleBook("The Last Light", "Mae Linden", "Mystery", 2022,
        "When the lighthouse falls silent, a keeper returns to the island where her father disappeared.",
        "At first light, the lighthouse was a thin white mark against a sea of blue."),
    SampleBook("Orchard", "Ada Wren", "Fiction", 2021,
        "A family returns to its abandoned orchard for one final harvest. Each tree holds a different memory.",
        "The last pomegranate hung above the wall, just out of reach."),
    SampleBook("A World of Tides", "Cal West", "Natural history", 2023,
        "From the pull of the Moon to the shape of a bay, discover how water sets the rhythm of life on shore.",
        "As the Moon pulls on the ocean, the level of the water changes."),
    SampleBook("The Orchid House", "Inez Hart", "Historical fiction", 2020,
        "A botanist inherits a glasshouse and a collection of letters hidden in its walls.",
        "Inside the glasshouse, a single orchid opened."),
    SampleBook("After Rain", "Jo Park", "Romance", 2025,
        "Two strangers on the last tram follow a trail of photographs through a rain-soaked city.",
        "From the tram, the towers dissolved into violet rain."),
    SampleBook("The Watchmaker", "R. L. Meyers", "Fantasy", 2019,
        "A clock that stopped at midnight draws its maker into the secrets of an old neighbourhood.",
        "The brass dial turned to midnight, but the minute hand stayed still."),
    SampleBook("Night Orchard", "Ella Finch", "Fiction", 2024,
        "Two sisters return to the orange groves to settle an inheritance before the fruit falls.",
        "Under a black sky, every orange seemed to hold a drop of sunlight."),
    SampleBook("Altitude", "Owen Beck", "Memoir", 2021,
        "An expedition guide retraces the route of his first climb with a notebook full of unfinished questions.",
        "Beyond the ridge, the wind had erased every trace of the morning party."),
    SampleBook("Velvet Hours", "Simone March", "Historical fiction", 2025,
        "A pianist in Paris hears a melody only her sister knew, years after their last performance.",
        "It was the third note that made her put down her glass."),
    SampleBook("The Blue Room", "Lena Park", "Mystery", 2018,
        "An architect finds a room missing from every floor plan in the archive.",
        "A pale yellow chair stood in the blue room, facing the door."),
    SampleBook("Lemon Season", "Tess Mora", "Travel", 2023,
        "A summer in a hillside village unfolds through recipes passed from one kitchen to the next.",
        "At six the market smelled of lemons and the first bread of the day."),
    SampleBook("Thin Air", "Neil Reid", "Thriller", 2022,
        "A mountain rescue team follows a distress signal from a valley cut off by fog.",
        "The birds broke through the mist a moment before the radio crackled."),
)

/** Sample import order, newest first. The same order feeds Home and Library. */
internal val recentBooks = listOf(0, 1, 7, 8, 9, 4, 5, 6, 3, 2, 10, 11, 12)
