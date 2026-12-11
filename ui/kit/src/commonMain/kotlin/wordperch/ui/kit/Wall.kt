package wordperch.ui.kit

import org.jetbrains.compose.resources.ExperimentalResourceApi
import wordperch.ui.kit.resources.Res

/**
 * The sign-in wall's covers built into this app (files/wall, filled by tools/dev/wall.py), or none
 * when the build has no wall. Reading them needs no server.
 */
@OptIn(ExperimentalResourceApi::class)
suspend fun bundledWall(): List<ByteArray> {
    val index = try {
        Res.readBytes("files/wall/index.txt").decodeToString()
    } catch (_: Exception) {
        return emptyList()
    }
    return index.lines().map { it.trim() }.filter { it.matches(Regex("[0-9]{2}\\.jpg")) }.mapNotNull { name ->
        try { Res.readBytes("files/wall/$name") } catch (_: Exception) { null }
    }
}
