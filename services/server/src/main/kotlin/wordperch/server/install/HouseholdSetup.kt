package wordperch.server.install

import java.sql.Connection
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.server.library.ReaderFailure
import wordperch.server.library.activeSource

/** What connecting a library found, kept for the setup's Preview step (#76). Names only: no keys or addresses. */
@Serializable
internal data class SetupFound(val libraries: List<String> = emptyList(), val books: Int = 0, val titles: List<String> = emptyList())

/** One setup step and where it stands: done, skipped or todo. */
@Serializable
internal data class SetupStep(val id: String, val state: String)

/**
 * The household's setup (#76), for the owner: each step's state, the first step still to do, what the library
 * showed when it was connected, and whether Admin should still offer "Finish setting up".
 */
@Serializable
internal data class SetupProgress(
    val steps: List<SetupStep>,
    val next: String? = null,
    val found: SetupFound? = null,
    val readers: Int = 0,
    val invitations: Int = 0,
    val dismissed: Boolean = false,
    val finished: Boolean = false,
)

/** Skip a step, mark one done, or take a skipped one back up; or say setup is finished ("dismiss"). */
@Serializable
internal data class SetupChange(val step: String? = null, val action: String)

/**
 * Where the household's first-run setup stands (#76). The steps are Owner, Library, Preview, Invite and Read. Most
 * are done when the server's own data says so: a claimed owner, a connected library, an invitation or a second
 * reader, a book some reader opened. Preview is done once the owner moves past it. What the owner skipped, and
 * whether they've said they're done, is kept in `server_setting`.
 */
internal object HouseholdSetup {
    val STEPS = listOf("owner", "library", "preview", "invite", "read")
    private const val CHOICES = "setup_progress"
    private const val FOUND = "setup_found"
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }

    @Serializable
    private data class Choices(val skipped: Set<String> = emptySet(), val seen: Set<String> = emptySet(), val dismissed: Boolean = false)

    private fun setting(db: Connection, name: String): String? =
        db.prepareStatement("SELECT value FROM server_setting WHERE name=?").use { q ->
            q.setString(1, name)
            q.executeQuery().use { if (it.next()) it.getString(1) else null }
        }

    private fun put(db: Connection, name: String, value: String) =
        db.prepareStatement("INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value").use {
            it.setString(1, name)
            it.setString(2, value)
            it.executeUpdate()
        }

    private fun count(db: Connection, sql: String): Int = db.createStatement().use { s -> s.executeQuery(sql).use { if (it.next()) it.getInt(1) else 0 } }

    private fun choices(db: Connection): Choices = setting(db, CHOICES)?.let { runCatching { json.decodeFromString<Choices>(it) }.getOrNull() } ?: Choices()

    /** Keeps what connecting the library found; a reconnect replaces it. */
    fun recordFound(db: Connection, found: SetupFound) = put(db, FOUND, json.encodeToString(SetupFound.serializer(), found))

    fun progress(db: Connection): SetupProgress {
        val choices = choices(db)
        val library = activeSource(db) != null
        val readers = count(db, "SELECT count(*) FROM library_reader")
        val invitations = count(db, "SELECT count(*) FROM reader_invitation")
        val done = mapOf(
            "owner" to true,
            "library" to library,
            "preview" to (library && "preview" in choices.seen),
            "invite" to (invitations > 0 || readers > 1),
            // A book some reader opened: the library confirmed they may read it.
            "read" to (count(db, "SELECT count(*) FROM offline_access") > 0),
        )
        // Preview, Invite and Read need a library: while Library is skipped, they wait with it.
        val waiting = !library && "library" in choices.skipped
        val steps = STEPS.map { id ->
            SetupStep(id, when {
                done.getValue(id) -> "done"
                id in choices.skipped || (waiting && id != "owner") -> "skipped"
                else -> "todo"
            })
        }
        val found = if (library) setting(db, FOUND)?.let { runCatching { json.decodeFromString<SetupFound>(it) }.getOrNull() } else null
        return SetupProgress(steps, steps.firstOrNull { it.state == "todo" }?.id, found, readers, invitations, choices.dismissed,
            finished = steps.all { it.state == "done" })
    }

    fun change(db: Connection, change: SetupChange): SetupProgress {
        var c = choices(db)
        c = when (change.action) {
            "dismiss" -> c.copy(dismissed = true)
            "skip", "done", "resume" -> {
                val step = change.step?.takeIf { it in STEPS && it != "owner" } ?: throw ReaderFailure("invalid_setup_change")
                when (change.action) {
                    "skip" -> c.copy(skipped = c.skipped + step)
                    // Only Preview is done by being seen; the others are done by what they make.
                    "done" -> if (step == "preview") c.copy(seen = c.seen + step, skipped = c.skipped - step) else throw ReaderFailure("invalid_setup_change")
                    else -> c.copy(skipped = c.skipped - step, dismissed = false)
                }
            }
            else -> throw ReaderFailure("invalid_setup_change")
        }
        put(db, CHOICES, json.encodeToString(Choices.serializer(), c))
        return progress(db)
    }
}
