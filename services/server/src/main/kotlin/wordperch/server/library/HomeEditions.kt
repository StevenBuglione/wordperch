package wordperch.server.library

import wordperch.server.install.Store
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.decodeFromString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.slf4j.LoggerFactory
import java.sql.Connection
import java.time.Clock
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale
import java.util.UUID
import wordperch.server.intelligence.AiTaskProviders

/**
 * One structured answer from the household's pinned local model, for Home (#99). [user] holds library metadata only:
 * themes, genres and, for tagging, a book's title, genres, tags and description. Never a book's text.
 */
internal fun interface HomeModel {
    suspend fun draft(system: String, user: String, format: JsonObject, predict: Int): String
}

/** One themed row of a Home edition: data, which every client draws with the design system's own rows. */
@Serializable internal data class EditionRow(
    val theme: String, val title: String, val why: String, val accent: String, val books: List<String>,
    val lead: Boolean = false, val pinned: Boolean = false,
)

/** The household Home for [day]: its themed rows in order, built from [source] `rules` or `model`. */
@Serializable internal data class Edition(val day: String, val source: String, val rows: List<EditionRow>)

@Serializable private class ModelRow(val id: String, val title: String, val why: String)
@Serializable private class ModelRows(val rows: List<ModelRow>)
@Serializable private class ModelTagged(val i: Int, val tags: List<String>)
@Serializable private class ModelTags(val books: List<ModelTagged>)

/** The owner's Home controls. */
@Serializable internal data class HomeSettings(
    /** Row titles, combined themes, order and book tags from the household's pinned model. */
    val ai: Boolean = false,
    /** The day of the edition Home keeps showing, or null to change daily. */
    val frozen: String? = null,
    /** Themes and dates the owner turned off. */
    val off: Set<String> = emptySet(),
    /** A theme or date that shows every day, first among the themes. */
    val pinned: String? = null,
)

/**
 * The household Home edition (#99, phases 2 and 3): each day's themed rows, from the calendar, the owner's dates and
 * the library's own genres and tags. With the owner's say-so and a pinned local model, the model also tags books from
 * their metadata and writes the rows' titles, combines themes and orders them; core validates every word of it and
 * falls back to the rules when anything is wrong. Readers' Homes narrow an edition to what each may open.
 */
internal class HomeEditions(
    private val store: Store,
    private val clock: Clock,
    private val books: () -> List<CatalogBook>,
    private val model: () -> HomeModel?,
    private val zone: java.time.ZoneId = java.time.ZoneId.systemDefault(),
    /** Whether this process builds editions in the background; off when the front door runs Home editions (S17). */
    private val builds: Boolean = wordperch.server.frontdoor.KotlinRunners.runs(wordperch.server.frontdoor.KotlinRunner.HOME_EDITIONS),
) : AutoCloseable {
    companion object {
        /** Books an edition row offers; each reader's row keeps what they may open of them. */
        const val POOL = 40
        /** Books featured in an edition sort last for this many days. */
        const val ROTATION_DAYS = 14L
        const val TITLE_MAX = 40
        const val WHY_MAX = 80
        const val TAG_BATCH = 8
        const val TAGS_PER_RUN = 64
        const val MAX_COMBINED = 2
        val ACCENTS = setOf("ember", "amber", "pine", "frost", "rose", "bloom", "tide", "ink")
    }

    private val log = LoggerFactory.getLogger(HomeEditions::class.java)
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = true }
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val building = Mutex()
    private val strings = ListSerializer(String.serializer())

    private fun <T> db(block: (Connection) -> T): T = store.dataSource.connection.use(block)

    /**
     * One model call, recorded as a background AI task (#212). Home sends library metadata only, never a book's text,
     * but it is still a model run: it shows in Admin with Stop, and leaves a record.
     */
    private suspend fun recorded(model: HomeModel, title: String, system: String, user: String, format: JsonObject, predict: Int) =
        store.aiTasks.run(null, UUID.randomUUID().toString(), wordperch.study.AiTaskKind.HOME_EDITION, title,
            wordperch.study.AiTaskOrigin.BACKGROUND) { task ->
            task.running(wordperch.study.AiStepKind.WRITING, "Writing")
            model.draft(system, user, format, predict)
        }

    fun today(): LocalDate = LocalDate.ofInstant(clock.instant(), zone)

    /* The owner's controls. */

    fun settings(): HomeSettings = db { d ->
        d.prepareStatement("SELECT body FROM home_setting WHERE id=1").use { st ->
            st.executeQuery().use { r -> if (r.next()) runCatching { json.decodeFromString<HomeSettings>(r.getString(1)) }.getOrNull() else null }
        }
    } ?: HomeSettings()

    fun saveSettings(value: HomeSettings) = db { d ->
        d.prepareStatement("INSERT INTO home_setting(id, body) VALUES(1, ?) ON CONFLICT(id) DO UPDATE SET body=excluded.body").use {
            it.setString(1, json.encodeToString(HomeSettings.serializer(), value)); it.executeUpdate()
        }
    }

    fun dates(): List<HomeCalendar.OwnerDate> = db { d ->
        d.prepareStatement("SELECT id, title, starts, ends, words FROM home_date ORDER BY starts, title").use { st ->
            st.executeQuery().use { r ->
                buildList {
                    while (r.next()) add(HomeCalendar.OwnerDate(r.getString(1), r.getString(2), LocalDate.parse(r.getString(3)),
                        LocalDate.parse(r.getString(4)), json.decodeFromString(strings, r.getString(5))))
                }
            }
        }
    }

    /** Adds the owner's date. Throws [ReaderFailure] `invalid_home_date` for a title, window or words out of range. */
    fun addDate(title: String, starts: LocalDate, ends: LocalDate, words: List<String>): HomeCalendar.OwnerDate {
        val name = title.trim()
        val cleaned = words.map { it.trim() }.filter { it.isNotEmpty() }.distinctBy { it.lowercase() }
        if (name.length !in 2..TITLE_MAX || name.any(Char::isISOControl) || ends.isBefore(starts) || starts.plusDays(62).isBefore(ends) ||
            cleaned.isEmpty() || cleaned.size > 8 || cleaned.any { it.length > 40 || it.any(Char::isISOControl) }
        ) throw ReaderFailure("invalid_home_date")
        val date = HomeCalendar.OwnerDate("date-" + UUID.randomUUID().toString().take(8), name, starts, ends, cleaned)
        db { d ->
            d.prepareStatement("INSERT INTO home_date(id, title, starts, ends, words, created_at) VALUES(?,?,?,?,?,?)").use {
                it.setString(1, date.id); it.setString(2, name); it.setString(3, starts.toString()); it.setString(4, ends.toString())
                it.setString(5, json.encodeToString(strings, cleaned))
                it.setLong(6, clock.instant().epochSecond); it.executeUpdate()
            }
        }
        forget(starts, ends)
        return date
    }

    fun removeDate(id: String) {
        val date = dates().firstOrNull { it.id == id } ?: throw ReaderFailure("home_date_not_found")
        db { d -> d.prepareStatement("DELETE FROM home_date WHERE id=?").use { it.setString(1, id); it.executeUpdate() } }
        val s = settings()
        if (s.pinned == id || id in s.off) saveSettings(s.copy(pinned = s.pinned.takeIf { it != id }, off = s.off - id))
        forget(date.starts, date.ends)
    }

    /** Drops the editions from [from] on, so a change to the controls shows today rather than tomorrow. */
    fun forget(from: LocalDate = today(), to: LocalDate? = null) {
        val start = maxOf(from, today()).toString()
        val frozen = settings().frozen
        db { d ->
            d.prepareStatement("DELETE FROM home_edition WHERE day>=? AND (? IS NULL OR day<=?) AND (? IS NULL OR day<>?)").use {
                it.setString(1, start); it.setString(2, to?.toString()); it.setString(3, to?.toString())
                it.setString(4, frozen); it.setString(5, frozen); it.executeUpdate()
            }
            d.prepareStatement("DELETE FROM home_featured WHERE day>=? AND (? IS NULL OR day<>?)").use {
                it.setString(1, start); it.setString(2, frozen); it.setString(3, frozen); it.executeUpdate()
            }
        }
    }

    /* Editions. */

    /**
     * The edition for [day]: the frozen one while the owner keeps it, else the one saved for that day, else one built
     * now from the rules and saved. A reader's Home never waits for the model.
     */
    fun forDay(day: LocalDate): Edition {
        val s = settings()
        s.frozen?.let { frozen -> stored(LocalDate.parse(frozen))?.let { return it } }
        stored(day)?.let { return it }
        val edition = rules(day, s)
        save(edition)
        return edition
    }

    fun stored(day: LocalDate): Edition? = db { d ->
        d.prepareStatement("SELECT body FROM home_edition WHERE day=?").use { st ->
            st.setString(1, day.toString())
            st.executeQuery().use { r -> if (r.next()) runCatching { json.decodeFromString<Edition>(r.getString(1)) }.getOrNull() else null }
        }
    }

    /** What Home will show on [day], without saving it: the edition already built for it, or the rules' one. */
    fun preview(day: LocalDate): Edition = stored(day) ?: rules(day, settings())

    private fun save(edition: Edition) {
        val frozen = settings().frozen
        db { d -> save(d, edition, frozen) }
    }

    private fun save(d: Connection, edition: Edition, frozen: String?) {
        d.autoCommit = false
        try {
            d.prepareStatement("""
                INSERT INTO home_edition(day, source, body, created_at) VALUES(?,?,?,?)
                ON CONFLICT(day) DO UPDATE SET source=excluded.source, body=excluded.body, created_at=excluded.created_at
            """).use {
                it.setString(1, edition.day); it.setString(2, edition.source); it.setString(3, json.encodeToString(Edition.serializer(), edition))
                it.setLong(4, clock.instant().epochSecond); it.executeUpdate()
            }
            d.prepareStatement("DELETE FROM home_featured WHERE day=?").use { it.setString(1, edition.day); it.executeUpdate() }
            d.prepareStatement("INSERT OR IGNORE INTO home_featured(book_id, day) VALUES(?,?)").use { st ->
                for (id in edition.rows.flatMap { it.books.take(HomeShelves.MAX_BOOKS) }.distinct()) {
                    st.setString(1, id); st.setString(2, edition.day); st.addBatch()
                }
                st.executeBatch()
            }
            // Old editions and their rotation go after two months.
            val old = LocalDate.parse(edition.day).minusDays(60).toString()
            d.prepareStatement("DELETE FROM home_edition WHERE day<? AND (? IS NULL OR day<>?)").use {
                it.setString(1, old); it.setString(2, frozen); it.setString(3, frozen); it.executeUpdate()
            }
            d.prepareStatement("DELETE FROM home_featured WHERE day<?").use { it.setString(1, old); it.executeUpdate() }
            d.commit()
        } catch (e: Exception) {
            d.rollback(); throw e
        } finally {
            d.autoCommit = true
        }
    }

    /** The day each book was last featured before [day], within the rotation. */
    private fun featured(day: LocalDate): Map<String, String> = db { d ->
        d.prepareStatement("SELECT book_id, max(day) FROM home_featured WHERE day<? AND day>=? GROUP BY book_id").use { st ->
            st.setString(1, day.toString()); st.setString(2, day.minusDays(ROTATION_DAYS).toString())
            st.executeQuery().use { r -> buildMap { while (r.next()) put(r.getString(1), r.getString(2)) } }
        }
    }

    private fun modelTags(): Map<String, List<String>> = db { d ->
        d.prepareStatement("SELECT book_id, tags FROM home_book_tags").use { st ->
            st.executeQuery().use { r ->
                buildMap { while (r.next()) put(r.getString(1), runCatching { json.decodeFromString(strings, r.getString(2)) }.getOrDefault(emptyList())) }
            }
        }
    }

    /** A theme with the books in the library it matches, rotated: the least recently featured first. */
    private class Candidate(val active: HomeCalendar.Active, val pinned: Boolean, val books: List<CatalogBook>)

    private fun candidates(day: LocalDate, s: HomeSettings): List<Candidate> {
        val all = books()
        val tags = modelTags()
        val owner = dates()
        val recent = featured(day)
        val active = HomeCalendar.active(day, owner, s.off).filter { it.id != s.pinned }
        val pinned = s.pinned?.let { HomeCalendar.pinned(it, day, owner) }
        return (listOfNotNull(pinned) + active).mapNotNull { a ->
            val matched = all.filter { HomeCalendar.matches(a.words, a.tag, it.genres + it.tags, tags[it.id].orEmpty()) }
                .map { it to HomeShelves.key("$day|${a.id}|${it.id}") }
                .sortedWith(compareBy<Pair<CatalogBook, Long>> { recent[it.first.id] ?: "" }.thenBy { it.second }).map { it.first }
            if (matched.size < HomeShelves.MIN_BOOKS) null else Candidate(a, a.id == s.pinned, matched)
        }
    }

    private fun row(c: Candidate, title: String = c.active.title, why: String = c.active.why, books: List<CatalogBook> = c.books, id: String = c.active.id) =
        EditionRow(id, title, why, c.active.accent, books.take(POOL).map { it.id }, c.active.lead, c.pinned)

    /** The rules' edition: every theme in season with enough books, pinned first, then leading, dates, holidays and seasons. */
    fun rules(day: LocalDate, s: HomeSettings = settings()): Edition {
        val rows = candidates(day, s).sortedWith(compareBy({ !it.pinned }, { !it.active.lead })).map { row(it) }
        return Edition(day.toString(), "rules", rows)
    }

    /**
     * The model's edition, or null when the model is off, unavailable or wrong. The model chooses and orders the rows
     * and writes their titles and lines; a pinned or leading theme stays first whatever it says.
     */
    suspend fun withModel(day: LocalDate, s: HomeSettings = settings()): Edition? {
        val model = model().takeIf { s.ai } ?: return null
        val found = candidates(day, s)
        if (found.isEmpty()) return null
        // A combined theme: a theme and the genre most of its books share, such as winter mysteries.
        val combined = found.mapNotNull { c ->
            val genre = c.books.flatMap { b -> b.genres.map { it.lowercase() }.distinct() }.groupingBy { it }.eachCount()
                .filter { (g, n) -> n >= HomeShelves.MIN_BOOKS && !HomeCalendar.matches(c.active.words, null, listOf(g)) }
                .maxWithOrNull(compareBy<Map.Entry<String, Int>> { it.value }.thenBy { it.key })?.key ?: return@mapNotNull null
            val slug = genre.replace(Regex("[^a-z0-9]+"), "-").trim('-').take(24).ifEmpty { return@mapNotNull null }
            "${c.active.id}+$slug" to (c to genre)
        }.toMap()
        val ids = found.map { it.active.id } + combined.keys
        val format = buildJsonObject {
            put("type", "object"); put("additionalProperties", false); put("required", JsonArray(listOf(JsonPrimitive("rows"))))
            put("properties", buildJsonObject {
                put("rows", buildJsonObject {
                    put("type", "array"); put("minItems", 1); put("maxItems", 6)
                    put("items", buildJsonObject {
                        put("type", "object"); put("additionalProperties", false)
                        put("required", JsonArray(listOf("id", "title", "why").map { JsonPrimitive(it) }))
                        put("properties", buildJsonObject {
                            put("id", buildJsonObject { put("type", "string"); put("enum", JsonArray(ids.map { JsonPrimitive(it) })) })
                            put("title", buildJsonObject { put("type", "string"); put("minLength", 3); put("maxLength", TITLE_MAX) })
                            put("why", buildJsonObject { put("type", "string"); put("minLength", 8); put("maxLength", WHY_MAX) })
                        })
                    })
                })
            })
        }
        val user = buildJsonObject {
            put("date", day.format(DateTimeFormatter.ofPattern("EEEE, MMMM d", Locale.US)))
            put("rows", buildJsonArray {
                for (c in found) add(buildJsonObject {
                    put("id", c.active.id); put("theme", c.active.title); put("reason", c.active.why); put("books", c.books.size)
                    put("genres", JsonArray(topGenres(c.books).map { JsonPrimitive(it) }))
                })
                for ((id, pair) in combined) add(buildJsonObject {
                    put("id", id); put("theme", pair.first.active.title); put("combinedWith", pair.second)
                    put("books", pair.first.books.count { b -> b.genres.any { it.equals(pair.second, true) } })
                })
            })
        }.toString()
        val reply = try {
            recorded(model, "Home rows",
                "You arrange the themed rows of a household reading app's home screen. Choose which rows to show, at most " +
                    "$MAX_COMBINED of them combined ones, and put them in the order a reader should see them. For each, " +
                    "write a short, warm title and a one-line reason it is showing. Use only the themes, reasons and genres " +
                    "given. Never name a book, an author or a person. No emoji, quotes or links.",
                user, format, 400)
            } catch (e: CancellationException) { throw e } catch (e: Exception) {
            log.warn("Home edition: the model didn't answer ({})", e.javaClass.simpleName); return null
        }
        val titles = found.flatMap { c -> c.books.map { it.title } + c.books.flatMap { b -> b.writers.map { it.name } } }
            .map { it.lowercase() }.filter { it.length >= 4 }.toSet()
        val chosen = parseRows(reply, ids.toSet(), titles) ?: run { log.warn("Home edition: the model's rows didn't pass validation"); return null }
        if (chosen.count { it.first in combined } > MAX_COMBINED) return null
        val rows = chosen.mapNotNull { (id, title, why) ->
            combined[id]?.let { (c, genre) ->
                val books = c.books.filter { b -> b.genres.any { it.equals(genre, true) } }
                if (books.size < HomeShelves.MIN_BOOKS) null else row(c, title, why, books, id).copy(lead = false, pinned = false)
            } ?: found.firstOrNull { it.active.id == id }?.let { row(it, title, why) }
        }
        // Pinned and leading themes stay first, in the model's words when it kept them.
        val first = found.filter { it.pinned || it.active.lead }.map { c -> rows.firstOrNull { it.theme == c.active.id } ?: row(c) }
        return Edition(day.toString(), "model", first.sortedBy { !it.pinned } + rows.filter { r -> first.none { it.theme == r.theme } })
    }

    private fun topGenres(books: List<CatalogBook>) = books.flatMap { b -> (b.genres + b.tags).map { it.lowercase() }.distinct() }
        .groupingBy { it }.eachCount().entries.sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
        .take(5).map { it.key }

    /** The model's rows, each id once and from [ids], with titles and lines that are plain, short and name nothing. */
    internal fun parseRows(reply: String, ids: Set<String>, names: Set<String>): List<Triple<String, String, String>>? {
        val parsed = runCatching { json.decodeFromString<ModelRows>(reply) }.getOrNull() ?: return null
        val rows = parsed.rows.map { Triple(it.id, it.title.trim(), it.why.trim()) }
        if (rows.isEmpty() || rows.size > 6 || rows.map { it.first }.toSet().size != rows.size || rows.any { it.first !in ids }) return null
        fun plain(text: String, range: IntRange) = text.length in range && text.any(Char::isLetter) &&
            text.none { it.isISOControl() || it in "<>{}[]\"`*#|\\" || Character.getType(it) == Character.OTHER_SYMBOL.toInt() || it.isSurrogate() } &&
            !Regex("(?i)https?:|www\\.|\\.com\\b").containsMatchIn(text) && names.none { it in text.lowercase() }
        return rows.takeIf { it.all { (_, title, why) -> plain(title, 3..TITLE_MAX) && plain(why, 8..WHY_MAX) } }
    }

    /**
     * Tags books the model hasn't seen, or whose metadata changed, from [HomeCalendar.VOCABULARY]: at most
     * [TAGS_PER_RUN] a run, [TAG_BATCH] at a time. A book's text is never sent; its description is cut to 400 characters.
     */
    suspend fun tagBooks(): Int {
        val model = model().takeIf { settings().ai } ?: return 0
        val known = db { d ->
            d.prepareStatement("SELECT book_id, source_sha256 FROM home_book_tags").use { st ->
                st.executeQuery().use { r -> buildMap { while (r.next()) put(r.getString(1), r.getString(2)) } }
            }
        }
        fun source(b: CatalogBook) = listOf(b.title, b.genres.joinToString(","), b.tags.joinToString(","), b.summary.orEmpty().take(400)).joinToString("\u001f")
        fun sha(text: String) = java.security.MessageDigest.getInstance("SHA-256").digest(text.toByteArray()).joinToString("") { "%02x".format(it) }
        val todo = books().filter { known[it.id] != sha(source(it)) }.take(TAGS_PER_RUN)
        var tagged = 0
        for (batch in todo.chunked(TAG_BATCH)) {
            val format = buildJsonObject {
                put("type", "object"); put("additionalProperties", false); put("required", JsonArray(listOf(JsonPrimitive("books"))))
                put("properties", buildJsonObject {
                    put("books", buildJsonObject {
                        put("type", "array"); put("maxItems", batch.size)
                        put("items", buildJsonObject {
                            put("type", "object"); put("additionalProperties", false)
                            put("required", JsonArray(listOf("i", "tags").map { JsonPrimitive(it) }))
                            put("properties", buildJsonObject {
                                put("i", buildJsonObject { put("type", "integer"); put("enum", JsonArray(batch.indices.map { JsonPrimitive(it) })) })
                                put("tags", buildJsonObject {
                                    put("type", "array"); put("maxItems", 3)
                                    put("items", buildJsonObject { put("type", "string"); put("enum", JsonArray(HomeCalendar.VOCABULARY.map { JsonPrimitive(it) })) })
                                })
                            })
                        })
                    })
                })
            }
            val user = buildJsonObject {
                put("books", buildJsonArray {
                    batch.forEachIndexed { i, b -> add(buildJsonObject {
                        put("i", i); put("title", b.title); put("genres", JsonArray((b.genres + b.tags).map { JsonPrimitive(it) }))
                        b.summary?.let { put("about", it.take(400)) }
                    }) }
                })
            }.toString()
            val reply = try {
                recorded(model, "Home tags", "For each book, choose up to three theme tags from the schema that clearly fit it, judging only by its " +
                    "title, genres and description. Choose none when none clearly fit.", user, format, 60 * batch.size)
            } catch (e: CancellationException) { throw e } catch (e: Exception) {
                log.warn("Home tags: the model didn't answer ({})", e.javaClass.simpleName); return tagged
            }
            val parsed = runCatching { json.decodeFromString<ModelTags>(reply) }.getOrNull() ?: return tagged
            val byIndex = parsed.books.filter { it.i in batch.indices }.associate { t -> t.i to t.tags.filter { it in HomeCalendar.VOCABULARY }.distinct().take(3) }
            db { d ->
                d.prepareStatement("""
                    INSERT INTO home_book_tags(book_id, tags, source_sha256, tagged_at) VALUES(?,?,?,?)
                    ON CONFLICT(book_id) DO UPDATE SET tags=excluded.tags, source_sha256=excluded.source_sha256, tagged_at=excluded.tagged_at
                """).use { st ->
                    batch.forEachIndexed { i, b ->
                        st.setString(1, b.id); st.setString(2, json.encodeToString(strings, byIndex[i].orEmpty()))
                        st.setString(3, sha(source(b))); st.setLong(4, clock.instant().epochSecond); st.addBatch()
                    }
                    st.executeBatch()
                }
            }
            tagged += batch.size
        }
        return tagged
    }

    /**
     * The nightly work, which also runs once soon after start: tag new books, then build today's and tomorrow's
     * editions. With the model on, a day's edition is rebuilt with it until one passes; without, the rules' edition stands.
     */
    suspend fun run() = building.withLock {
        try {
            tagBooks()
            val s = settings()
            if (s.frozen != null) return@withLock
            // Today's edition, once saved, holds all day; tomorrow's is tried with the model each hour until it passes.
            val today = today()
            if (stored(today) == null) save(withModel(today, s) ?: rules(today, s))
            val tomorrow = today.plusDays(1)
            val next = stored(tomorrow)
            if (next == null || (next.source == "rules" && s.ai)) save(withModel(tomorrow, s) ?: next ?: rules(tomorrow, s))
        } catch (e: CancellationException) { throw e } catch (e: Exception) {
            log.warn("Home edition: {}", e.javaClass.simpleName)
        }
    }

    /** Runs [run] now, in the background, after the owner turns the model on. */
    fun soon() { if (builds) scope.launch { run() } }

    /** Builds soon after start, then every hour; returns whether it did, which is not when another process builds. */
    fun start(): Boolean {
        if (!builds) return false
        scope.launch {
            delay(30_000)
            while (isActive) {
                run()
                delay(60 * 60 * 1000L)
            }
        }
        return true
    }

    override fun close() = scope.cancel()
}
