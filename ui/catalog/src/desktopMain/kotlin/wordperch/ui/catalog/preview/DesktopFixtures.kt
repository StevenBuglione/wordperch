package wordperch.ui.catalog.preview

internal fun fixtureBytes(name: String): ByteArray =
    checkNotNull(Conversation::class.java.getResourceAsStream("/$name")).use { it.readBytes() }
