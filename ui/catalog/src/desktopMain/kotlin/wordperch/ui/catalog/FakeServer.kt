package wordperch.ui.catalog

import io.ktor.client.engine.mock.toByteArray
import wordperch.study.*
import kotlinx.serialization.encodeToString
import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.headersOf
import kotlinx.coroutines.awaitCancellation
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.long
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import java.io.IOException

/** The sample library in `design/fixtures/sample.json`, which the prototype boards also show. */
@Serializable
data class Fixture(
    val reader: String,
    val server: String,
    val address: String,
    val display: String,
    val libraryCount: Int,
    val current: String,
    val passage: FixturePassage? = null,
    val catchUp: List<FixtureCard>,
    val books: List<FixtureBook>,
    val chapterList: List<FixtureChapter>,
    val readerText: List<String>,
    val notes: List<FixtureNote>,
) {
    fun book(id: String) = books.first { it.id == id }

    companion object {
        fun load(file: File): Fixture = Json { ignoreUnknownKeys = true }.decodeFromString(serializer(), file.readText())
    }
}

@Serializable data class FixturePassage(val text: String, val chapter: Int? = null)
@Serializable data class FixtureCard(val kind: String, val title: String, val body: String)
@Serializable data class FixtureChapter(val n: Int, val notes: Int, val minutes: Int)
@Serializable data class FixtureNote(val id: String, val title: String, val bookTitle: String, val chapter: String, val body: String)

@Serializable
data class FixtureBook(
    val id: String,
    val title: String,
    val author: String,
    val primary: String,
    val secondary: String,
    val progress: Int = 0,
    val chapter: Int? = null,
    val chapters: Int? = null,
    val minutes: Int? = null,
    val minutesLeft: Int? = null,
    val genre: String? = null,
    val year: Int? = null,
    val summary: String? = null,
    val notes: Int? = null,
)

/** How the fake server behaves: answering, unreachable, or never answering (to show loading). */
enum class ServerState { ANSWERS, UNREACHABLE, SLOW }

/**
 * Answers the app's requests from the fixture, shaped like the real server's responses. Covers come
 * from [covers] (a folder of `<id>.png`, such as the git-ignored local Kavita export) when given,
 * otherwise they are drawn from each book's two colours so nothing private is needed.
 */
class FakeServer(
    private val fixture: Fixture,
    private val covers: File?,
    private val state: ServerState = ServerState.ANSWERS,
    private val signedIn: Boolean = true,
    private val trial: Boolean = false,
    private val trialScreen: String? = null,
    private val practice: String? = null,
    private val holdStudy: Boolean = false,
    private val blockedStudy: Boolean = false,
    private val shortQuiz: Boolean = false,
    /** Starts the fixture quiz on this kind of question (#112). */
    private val quizFirst: String? = null,
    /** A study result below the quality bar (#64): "explain", "recap", "quiz" or a malformed "frame". */
    private val uncheckedStudy: String? = null,
    private val sampleCards: Boolean = false,
    private val savedStudy: Boolean = false,
    /** Offers the personal recap's scopes (#61). Other scenes answer as an older server does, so a recap runs at once. */
    private val recapScopes: Boolean = false,
    /** The Duncan note is anchored to another edition of its book (#188). */
    private val anchoredNote: Boolean = false,
    private val resumeStudy: Boolean = false,
    private val companionFixture: String? = null,
    private val activityFixture: Boolean = false,
    /** Every book is this synthetic PDF fixture, "text" or "scanned", read in its original layout (#124). */
    private val pdf: String? = null,
    /** Every book is this synthetic comic, "sky" or "lantern", opened at page "…:N" (#125). */
    private val comic: String? = null,
    private val guideFixture: String? = null,
    val noteConflict: Boolean = false,
    /** A "note-proposal-…" scene: synthetic notes that take edits, restores and new notes. */
    proposalFixture: String? = null,
    /** "hold" never answers the Inbox, "empty" has no news, "down" fails it until [inboxDown] is cleared. */
    private val inboxFixture: String? = null,
    /**
     * Home's curated rows (#99), as a server builds them from this synthetic library: the next books in series,
     * a winter row from the library's genres, and books started long ago, which leave Also reading for their row.
     */
    private val curatedHome: Boolean = false,
    /** An "admin-home" scene (#99): the owner's Home controls, which keep the changes the scene makes. */
    private val homeAdmin: Boolean = false,
    /**
     * A household's first-run setup (#76), as a server keeps it between the scene's requests. "new" is an empty server;
     * "library", "preview", "preview-empty", "invite", "read" and "ready" start at that step with the owner signed in;
     * "admin" is Admin's overview partway through. All synthetic.
     */
    private val setupFixture: String? = null,
    /** A household after setup (#196): "no-library" (the reader's account sees none), "invite-expired" or "invite-other". */
    private val householdFixture: String? = null,
    /** An "oidc-…" scene: the server offers sign-in with a household identity provider, and the owner's reader permissions. */
    private val oidcFixture: Boolean = false,
    /** Which "oidc-…" scene (#138): the owner's sign-in page, provider-only sign-in or a scanned TV code. */
    private val oidcScene: String? = null,
    /** A "limits-…" scene: the owner has turned off Intelligence, downloads and uploads for this reader and their TV. */
    private val limitsFixture: Boolean = false,
    /** An "admin-containers-…" scene: the owner's AI page with a rootless engine ("ready"), a rootful one, Docker Desktop ("vm"), or none. */
    private val containersFixture: String? = null,
    /** Admin → AI with readers' own OpenRouter keys turned on and their route named (#207). */
    private val readerKeysFixture: Boolean = false,
    /**
     * A "usage-…" scene (#52): stand-in receipts and totals. "warning" is at 80 % of a daily limit, "stopped" at it,
     * "activity" lists provider receipts with an unconfirmed one, "about" opens an answer's receipt, "admin" is the
     * owner's view. Every provider, model, token count and cost is made up.
     */
    private val usageFixture: String? = null,
    /**
     * An "ai-…" scene (#101): the reader's AI accounts in Settings → Intelligence. Claude signs in with a device code,
     * ChatGPT is connected, OpenRouter's key needs replacing. The key says how Claude's sign-in ends.
     */
    private val aiFixture: String? = null,
    /** A "plugins-…" scene (#95): a stand-in registry the owner browses, and the reader's own Plugins page. All synthetic. */
    private val pluginsFixture: Boolean = false,
    /** A "plugin-ui-…" scene (#107): the hello-assistant sample's views in Settings, a book's Details and the reader's More. */
    private val pluginUiFixture: Boolean = false,
    /** An "offline-…" scene (#93): "offline-library-down" has a server that can't reach its library; "admin-offline-copies" the owner's cap. */
    private val offlineFixture: String? = null,
    /** #31: "hold" never answers Ask, "busy" refuses it because the model is busy, "xray-hold" never answers Describe. */
    private val askFixture: String? = null,
    /**
     * A lending scene (#100): "book-borrowed…" has Dune lent to the reader by Sam; "book-lend" lets the reader lend it to
     * Sam or Robin; "admin-lending" is the owner's switch. All synthetic.
     */
    private val loanFixture: String? = null,
    /**
     * An "admin-libraries…" scene (#186): Kavita first, then a folder shelf and a disabled one. "none" offers no kind to
     * add, as a server without #133's folders does. Every name, place and count is made up.
     */
    private val librariesFixture: String? = null,
    /** A "your-libraries…" scene (#186): the reader's own accounts on libraries the owner lets them link. All made up. */
    private val yourLibrariesFixture: Boolean = false,
    /** A "jobs" scene (#150): the owner's Admin → Jobs, and a reader's read-only list in Settings. Synthetic jobs. */
    private val jobsFixture: Boolean = false,
    /**
     * A shelves scene (#135): two collections and a smart shelf of the reader's, one on Home, and a collection Sam
     * shares. The shelf and household names are made up; their books are the fixture's.
     */
    private val shelvesFixture: Boolean = false,
    /** The reader hides the volumes their library lacks (#136). */
    hideMissing: Boolean = false,
    /** Sky Harbor's next issue in the library is #4: #2 and #3 are missing (#136). */
    private val comicGap: Boolean = false,
    /** Next in your series says what it skips for its first book (#136). */
    private val seriesNote: Boolean = false,
    /** A "library-long" scene (#77): a 20,000-book library paged 30 at a time by cursor. Every title and name is made up. */
    private val longShelf: Boolean = false,
    /** Admin → API keys (#149): the owner is signed in. */
    private val keysAdmin: Boolean = false,
) {
    // The reader's shelves as a server keeps them between the scene's requests (#135).
    private val shelfRules = wordperch.reader.ShelfRules(genres = listOf("Science fiction"), states = listOf("unread"), maxHours = 12.0)
    private var readerShelves = if (!shelvesFixture) emptyList() else listOf(
        wordperch.reader.ReaderShelf("shelf-evenings", "collection", "Long evenings", "Big books for the winter, in the order to read them.",
            sort = "manual", shared = true, home = true, books = 5),
        wordperch.reader.ReaderShelf("shelf-unread-sf", "smart", "Unread science fiction", rules = shelfRules, sort = "added", home = true),
        wordperch.reader.ReaderShelf("shelf-trip", "collection", "Summer trip", books = 3, sort = "manual"),
    )
    private val sharedShelves = if (!shelvesFixture) emptyList() else listOf(
        wordperch.reader.ReaderShelf("shelf-family", "collection", "Family favorites", "Everyone's best so far.", sort = "manual",
            shared = true, books = 4, mine = false, owner = "Sam"),
    )
    /** Each shelf's books, by fixture position: what the catalog lists when the shelf is opened. */
    /** The reader's settings on the server, as Settings shows and changes them. */
    private var preferences: Map<String, String> = mapOf("library.missingVolumes" to if (hideMissing) "hide" else "show")

    /** A series page's answer (#136): The Tide Atlas has gaps; The Lantern Road has every book. */
    private fun seriesFixture(id: String): wordperch.client.SeriesDetail {
        val hide = preferences["library.missingVolumes"] == "hide"
        fun book(id: String, title: String, number: Double, status: String = "unread", percent: Int = 0, author: String = "Mara Quell") =
            wordperch.client.ShelfBook(id, title, "Books", author, percent, "The Tide Atlas", "s-tide", number, status = status)
        return if (id == "s-lantern") wordperch.client.SeriesDetail("s-lantern", "The Lantern Road", "Ada Marlow", null, listOf(
            book("lantern-1", "The Lantern Road", 1.0, "finished", 100, "Ada Marlow"), book("lantern-2", "The River Gate", 2.0, "finished", 100, "Ada Marlow"),
            book("lantern-3", "The Last Ferry", 3.0, "finished", 100, "Ada Marlow"),
        ), "Three mysteries along one river.", listOf("mystery"), 2001, 2004, null, 3)
        else wordperch.client.SeriesDetail("s-tide", "The Tide Atlas", "Mara Quell", null, listOf(
            book("tide-1", "The Tide Atlas", 1.0, "finished", 100), book("tide-2", "Salt Roads", 2.0, "reading", 34),
            book("tide-25", "A Harbor Between", 2.5), book("tide-4", "The Drowned Bells", 4.0),
        ), "A cartographer charts the coasts that the sea keeps rearranging.", listOf("fantasy", "sea"), 2016, 2023, "tide-2", 1,
            missing = if (hide) emptyList() else listOf(3, 5, 6))
    }

    private fun shelfBooks(id: String): List<Int> = when (id) {
        "shelf-evenings" -> listOf(0, 4, 10, 2, 6)
        "shelf-unread-sf" -> listOf(1, 4, 6, 9, 10, 11)
        "shelf-trip" -> listOf(7, 9, 3)
        "shelf-family" -> listOf(5, 2, 0, 7)
        else -> emptyList()
    }

    /** One of the long shelf's made-up books: titles and writers from short word lists, a colour pair from its number. */
    private fun longBook(n: Int): FixtureBook {
        val words = listOf("Lantern", "Harbor", "Ember", "Willow", "Copper", "Falcon", "Orchard", "Meridian", "Thistle", "Compass", "Beacon", "Cinder")
        val places = listOf("Kestrel Bay", "the Low Fields", "Ashgrove", "Callow Point", "Brightwater", "Fen Hollow", "Oldmere", "Sable Island")
        val people = listOf("Ada Marlow", "Bram Quint", "Cleo Fallow", "Dara Lindqvist", "Eli Varga", "Fen Castellan", "Gwen Hartwell", "Iris Penrose")
        val palette = listOf("#3B4A6B" to "#B9C4DD", "#6B3B3B" to "#E3B5A4", "#2F5D50" to "#A9D3C0", "#5B4A2E" to "#E2CFA0", "#4A3B6B" to "#C7B9E0", "#2E4F5B" to "#A0CFE2")
        val (primary, secondary) = palette[n % palette.size]
        return FixtureBook(String.format("long-%05d", n), "${words[n % words.size]} of ${places[(n / words.size) % places.size]} ${n / 96 + 1}",
            people[(n * 7) % people.size], primary, secondary)
    }

    /** A page of the long shelf: the cursor is the page number, as a real cursor would be opaque. */
    private fun longShelfPage(cursor: String?): JsonObject {
        val page = cursor?.removePrefix("p")?.toIntOrNull() ?: 1
        val total = 20_000
        val from = (page - 1) * 30
        return buildJsonObject {
            put("libraries", JsonArray(listOf(JsonPrimitive("Books"))))
            put("books", JsonArray((from until minOf(from + 30, total)).map { n ->
                val b = longBook(n)
                buildJsonObject { put("id", b.id); put("title", b.title); put("library", "Books"); put("author", b.author); put("progressPercent", 0) }
            }))
            put("total", total)
            if (page == 1) put("counts", buildJsonObject { put("all", total); put("reading", 0); put("unread", total); put("finished", 0) })
            put("nextCursor", if (from + 30 < total) JsonPrimitive("p${page + 1}") else JsonNull)
        }
    }

    // Loans as a server keeps them between the scene's requests (#100).
    private val loanDue = 1_799_798_400L // Jan 13, 2027, UTC
    private var loanRenewed = false
    private var lentTo = mutableListOf<String>()
    private var lendingOn = true
    private val household = listOf("r-sam" to "Sam", "r-robin" to "Robin")


    // The hello-assistant sample's views (#107), as its plugin draws them for one reader. All synthetic.
    private var helloSummaries = false
    private var helloDepth = "standard"
    private var helloStudy = true
    private var helloMarked = false

    private fun helloView(view: String): String {
        val node = when (view) {
            "study-style" -> """{"type":"section","title":"Study style","children":[
                {"type":"toggle","label":"Chapter summaries","action":"summaries","on":$helloSummaries,"description":"A short summary of each chapter you finish."},
                {"type":"choice","label":"Questions","action":"depth","options":[{"value":"gentle","label":"Gentle"},{"value":"standard","label":"Standard"},
                 {"value":"searching","label":"Searching"}],"selected":"$helloDepth","accessibilityLabel":"How searching study questions are"}],
                "footnote":"Kept on your server, for you alone."}"""
            "book-study" -> """{"type":"section","title":"Hello Assistant","children":[
                {"type":"toggle","label":"Study this book","action":"study","on":$helloStudy,"description":"Questions from each chapter as you finish it."}]}"""
            else -> """{"type":"section","title":"Review later","children":[
                {"type":"text","text":"${if (helloMarked) "This chapter is marked for review." else "Mark this chapter to come back to it."}","style":"SECONDARY"},
                {"type":"action","label":"${if (helloMarked) "Unmark" else "Mark for review"}","action":"review"}]}"""
        }
        return """{"plugin":"hello-assistant","pluginName":"Hello Assistant","view":"$view","node":$node}"""
    }

    private fun borrowedLoan() = buildJsonObject {
        put("id", "11111111-2222-4333-8444-555555555555"); put("lender", "Sam")
        put("dueAt", loanDue + if (loanRenewed) 21L * 86_400 else 0L); put("canRenew", !loanRenewed)
    }

    private fun loansAnswer(method: String, path: String, body: String): String {
        val borrowing = loanFixture?.startsWith("book-borrowed") == true
        when {
            method == "POST" && path.endsWith("/renew") -> { loanRenewed = true; return borrowedLoan().toString() }
            method == "POST" -> Regex("\"borrower\"\\s*:\\s*\"([^\"]+)\"").find(body)?.groupValues?.get(1)?.let { lentTo += it }
            method == "DELETE" -> lentTo.clear()
        }
        return buildJsonObject {
            put("enabled", lendingOn)
            if (borrowing) put("borrowed", borrowedLoan())
            else {
                put("lent", JsonArray(lentTo.map { id -> buildJsonObject {
                    put("id", "99999999-0000-4000-8000-00000000000${household.indexOfFirst { it.first == id } + 1}")
                    put("borrower", household.first { it.first == id }.second); put("dueAt", loanDue)
                } }))
                put("candidates", JsonArray(household.filter { it.first !in lentTo }.map { (id, name) -> buildJsonObject { put("id", id); put("name", name) } }))
            }
        }.toString()
    }

    private fun serverJobs(owner: Boolean): String {
        val now = System.currentTimeMillis() / 1000
        fun job(id: String, kind: String, title: String, reader: String?, state: String, done: Long, total: Long?, eta: Long?,
                failure: String? = null, advice: String? = null, actions: List<String>, finished: Long? = null) = buildString {
            append("{\"id\":\"$id\",\"kind\":\"$kind\",\"title\":\"${title.replace("\"", "\\\"")}\",\"state\":\"$state\",\"done\":$done")
            if (owner && reader != null) append(",\"reader\":\"$reader\"")
            total?.let { append(",\"total\":$it") }
            eta?.let { append(",\"etaSeconds\":$it") }
            failure?.let { append(",\"failure\":\"$it\"") }
            advice?.let { append(",\"advice\":\"$it\"") }
            append(",\"actions\":[${(if (owner) actions else emptyList()).joinToString(",") { "\"$it\"" }}]")
            append(",\"createdAt\":${now - 600}")
            finished?.let { append(",\"finishedAt\":$it") }
            append("}")
        }
        val all = listOf(
            job("j1", "catalog_sync", "Sync the library", "Ada", "running", 140, 412, 95, actions = listOf("pause", "cancel")),
            job("j2", "pdf_pages", "Draw the pages of “The Tide Clock”", "Ben", "queued", 0, 48, null, actions = listOf("pause", "cancel", "down")),
            job("j3", "backup", "Back up the server", null, "paused", 0, null, null, actions = listOf("resume", "cancel", "up")),
            job("j4", "catalog_sync", "Sync the library", "Cleo", "failed", 30, 412, null, failure = "upstream_key_rejected",
                advice = "Kavita refused this reader's key. They sign in with Kavita again in Settings, and their next sync starts by itself.",
                actions = listOf("resume", "cancel"), finished = now - 3_600),
            job("j5", "backup", "Back up the server", null, "done", 7, 7, null, actions = emptyList(), finished = now - 86_400),
            job("j6", "pdf_pages", "Draw the pages of “Harbor Lights”", "Ada", "done", 212, 212, null, actions = emptyList(), finished = now - 2 * 86_400),
        )
        // A reader sees their own work and the server's: Ada's sync and the backup waiting.
        val shown = if (owner) all else listOf(all[0], all[2])
        return "{\"jobs\":[${shown.joinToString(",")}]}"
    }

    private val comicKind get() = comic?.substringBefore(':') ?: "sky"
    private val comicStart get() = comic?.substringAfter(':', "1")?.toIntOrNull() ?: 1
    /** Handle (the provider's name here), state and last use of each secret the fixture reader keeps. */
    // AI keys only in the "ai-…" scenes: OpenRouter's backs its row there, and an OpenAI key the server doesn't offer
    // shows as a leftover the reader can remove (#27). Elsewhere the device's own routes show instead.
    private val vault = mutableListOf(Triple("kavita", "linked", System.currentTimeMillis() / 1000 - 300)).apply {
        if (router) { if (aiFixture in ROUTER_KEYED) add(Triple("openrouter", "linked", System.currentTimeMillis() / 1000 - 3600)) }
        else if (aiFixture != null) {
            add(Triple("openrouter", "needs_relink", System.currentTimeMillis() / 1000 - 2 * 86_400))
            add(Triple("openai", "linked", System.currentTimeMillis() / 1000 - 3 * 86_400))
        }
    }
    private val vaultTitles = mapOf("kavita" to ("library" to "Kavita account"), "openrouter" to ("intelligence" to "OpenRouter API key"),
        "openai" to ("intelligence" to "OpenAI API key"))


    /**
     * The one-time consent before a reader's own key sends text off the server (#17): OpenRouter reports a cost per
     * request, so it has spend bounds; OpenAI doesn't, so its sheet points to OpenAI's own limits page instead.
     */
    private val consents = java.util.concurrent.ConcurrentHashMap<String, wordperch.study.SpendConsent>().apply {
        if (aiFixture in ROUTER_KEYED) put("openrouter", wordperch.study.SpendConsent("openrouter", 20_000, 200_000, acceptedAt = 1765000000, revision = 1))
    }

    /**
     * A synthetic reading history (#140): about seven weeks of evenings, a few books, two finishes of one of them,
     * and goals the reader set. The days run up to today so the streak and the heat strip look lived in.
     */
    private var readingGoals = wordperch.reader.ReadingGoals(booksPerYear = 24, minutesPerDay = 30, revision = 3)
    /** The reader's own fonts (#144): Harbor Display, an open-licence cut of Newsreader kept in the catalog's resources. */
    private val harbor: ByteArray by lazy { FakeServer::class.java.getResourceAsStream("/reader-fonts/harbor-display.ttf")!!.readBytes() }
    private var readerFonts = listOf(
        wordperch.reader.ReaderFont("font-harbor-light", "Harbor Display", "Light", 300, false, false, "woff2", "harbor-display.woff2",
            listOf("Latin"), 24_020, "a".repeat(64), 1_765_000_000),
        wordperch.reader.ReaderFont("font-lantern-text", "Lantern Text", "Regular", 400, false, true, "ttf", "lantern-text.ttf",
            listOf("Latin", "Han"), 6_400_000, "b".repeat(64), 1_765_100_000),
    )
    private val finishEdits = java.util.concurrent.ConcurrentHashMap<String, List<Long>>()
    private fun readingStats(): wordperch.reader.ReadingStats {
        val today = System.currentTimeMillis() / 86_400_000
        // Minutes for each of the last 120 days, from a fixed pattern: some long evenings, some short, a few gaps.
        val pattern = intArrayOf(42, 18, 0, 35, 64, 27, 12, 51, 0, 0, 22, 38, 75, 30, 9, 44, 26, 0, 58, 33, 16)
        val days = (0 until 120).mapNotNull { back ->
            val minutes = if (back == 0) 21 else pattern[(back * 7 + back / 5) % pattern.size].let { if (back > 49 && back % 3 == 0) 0 else it }
            if (minutes == 0) null else wordperch.reader.ReadingDay(today - back, minutes, chapters = if (minutes > 40) 1 else 0,
                finished = if (back == 9 || back == 41) 1 else 0)
        }.sortedBy { it.day }
        fun period(from: Long) = days.filter { it.day >= from }.let { d ->
            wordperch.reader.StatsPeriod(d.sumOf { it.minutes }, d.sumOf { it.minutes * 240L }, d.sumOf { it.finished }, d.size)
        }
        val y = wordperch.reader.civilDate(today).first
        val monthStart = today - (wordperch.reader.civilDate(today).third - 1)
        var yearStart = today
        while (wordperch.reader.civilDate(yearStart - 1).first == y) yearStart--
        val at = { day: Long -> day * 86_400 + 72_000 }
        fun book(id: String, title: String, started: Long?, finished: List<Long>, minutes: Int, rating: String?, last: Long) =
            (finishEdits[id] ?: finished.map(at)).let { ends ->
                wordperch.reader.BookHistory(id, title, started?.let(at), ends, minutes, rating, at(last),
                    startedDay = started, finishDays = ends.map { it / 86_400 })
            }
        return wordperch.reader.ReadingStats(
            zone = "UTC", today = today, countingSince = at(today - 119), countingSinceDay = today - 119,
            week = period(today - wordperch.reader.weekday(today)), month = period(monthStart),
            year = period(yearStart).let { it.copy(booksFinished = it.booksFinished + 9) },
            streak = wordperch.reader.readingStreak(days.map { it.day }, today), wordsPerMinute = 238, days = days,
            books = listOf(
                book("75", "Dune", today - 30, emptyList(), 412, null, today),
                book("b1", "The River Gate", today - 64, listOf(today - 41, today - 9), 980, "loved", today - 9),
                book("b2", "A Lantern for Winter", today - 52, listOf(today - 44), 361, "liked", today - 44),
                book("b3", "Salt and Iron", null, listOf(today - 400), 0, "not", today - 400),
            ),
            goals = readingGoals, minutesToday = 21,
        )
    }
    private fun consentTerms(provider: String) = when (provider) {
        "openrouter" -> wordperch.study.ConsentTerms("openrouter", "OpenRouter", listOf("openrouter.ai"),
            "The passages go to OpenRouter and the one endpoint WordPerch names, with data collection denied and zero data " +
                "retention required. Your key stays in your vault on this server.",
            "Each task spends your own OpenRouter credits. WordPerch checks the price and your key's remaining limit before " +
                "sending, and refuses a key without a credit limit.",
            "https://openrouter.ai/settings/keys", consent = consents["openrouter"])
        "openai" -> wordperch.study.ConsentTerms("openai", "OpenAI API", listOf("api.openai.com"),
            "The passage goes to OpenAI's API with storage off. Your API organization's data settings apply.",
            "Billed to your own OpenAI API account at OpenAI's prices. WordPerch and your household pay nothing.",
            "https://platform.openai.com/api-keys", metered = false,
            limitsPage = "https://platform.openai.com/settings/organization/limits", consent = consents["openai"])
        else -> null
    }
    private fun vaultEntry(provider: String, state: String, used: Long): String {
        val (kind, title) = vaultTitles.getValue(provider)
        return """{"handle":"$provider","kind":"$kind","provider":"$provider","method":"api_key","title":"$title","state":"$state",""" +
            """"createdAt":1765000000,"updatedAt":1765000000,"lastUsedAt":$used}"""
    }
    private fun vaultJson(): String {
        val slots = vaultTitles.entries.joinToString(",") { (p, k) -> """{"kind":"${k.first}","provider":"$p","method":"api_key","title":"${k.second}"}""" }
        val kept = synchronized(vault) { vault.toList() }.joinToString(",") { (p, state, used) -> vaultEntry(p, state, used) }
        return """{"slots":[$slots],"credentials":[$kept]}"""
    }

    /** Whether the scene's Claude sign-in has finished, so the accounts reload as connected. */
    @Volatile private var claudeConnected = aiFixture == "ai-claude-plan"
    /** "ai-claude…" scenes (#155): Claude signs in with a pasted code, as each reader's own plan. */
    private val claudePlan = aiFixture?.startsWith("ai-claude") == true
    private val limits = if (limitsFixture) ""","permissions":{"download":false,"upload":false,"metadata":false,"intelligence":false}""" else ""

    // What each fixture provider declares for consent screens (#27). Synthetic wording, in the shape real providers use.
    private val CLAUDE_SAYS = "\"cost\":\"Uses your Claude plan's allowance.\",\"dataHandling\":\"Sends the passage you choose and your question to Anthropic.\""
    private val CODEX_SAYS = "\"cost\":\"Uses your own ChatGPT plan's Codex allowance.\",\"dataHandling\":\"The passage goes to OpenAI through Codex under your ChatGPT account's data settings.\""
    private val CODEX_NOT_FOR_YOU = "Not available for your account yet. Only the person who runs this server can use their ChatGPT plan here until OpenAI says how other people's accounts may run on a shared server."
    private val CHATGPT_SAYS = "\"cost\":\"Uses your ChatGPT plan's allowance.\",\"dataHandling\":\"Sends what you say to OpenAI while you talk.\""
    private val ROUTER_SAYS = "\"cost\":\"Paid from your own OpenRouter credits.\",\"dataHandling\":\"Sends the passage you choose and your question to OpenRouter and the model's provider.\""
    private val FREE_ROUTER_SAYS = "\"cost\":\"With Free models only on, OpenCode uses free models and your key pays nothing. Turned off, a paid model may answer from your own OpenRouter credits, within the limits you set.\",\"dataHandling\":\"OpenCode on your server sends the passage you choose and your question to OpenRouter and the model's provider. Free models may keep and use what you send to improve their service.\""
    private val OPENAI_SAYS = "\"cost\":\"Billed to your own OpenAI API account.\",\"dataHandling\":\"Sends the passage you choose to the OpenAI API.\""

    /**
     * The "ai-router-…" scenes (#207): a household whose owner turned on readers' own OpenRouter keys, with no model
     * of its own and no other account. "ai-router-on" starts with a key added and allowed; "ai-router-bad" has
     * OpenRouter refuse the pasted key for having no credit limit.
     */
    private val router get() = aiFixture?.startsWith("ai-router") == true || aiFixture == "ai-opencode"
    /** The router scenes that start with a key added and allowed. */
    private val ROUTER_KEYED get() = setOf("ai-router-on", "ai-router-terms", "ai-router-terms-tv")
    @Volatile private var routerConnected = aiFixture in ROUTER_KEYED
    @Volatile private var readerKeysOn = readerKeysFixture

    private fun routerAnswer(path: String, method: String, tv: Boolean): Pair<HttpStatusCode, String>? {
        val now = System.currentTimeMillis() / 1000
        val ok = HttpStatusCode.OK
        return when {
            path.endsWith("/me/ai") -> {
                val state = if (routerConnected) "\"state\":\"connected\",\"lastUsedAt\":${now - 3600}" else "\"state\":\"signed_out\""
                ok to """{"signInHere":${!tv},"connections":[
                    {"provider":"openrouter","label":"OpenRouter","domain":"openrouter.ai",$state,"method":"api_key","credential":"intelligence/openrouter","tasks":["ask","explain","quiz","recap","word","xray"],$FREE_ROUTER_SAYS,"harness":"opencode"}]}"""
            }
            path.endsWith("/sign-in") && method == "POST" ->
                ok to """{"flow":"flow-0123456789abcdef","authorizeUrl":"https://openrouter.ai/settings/keys","domain":"openrouter.ai","expiresAt":${now + 600}}"""
            path.contains("/sign-in/") && method == "POST" ->
                if (aiFixture == "ai-router-bad") HttpStatusCode.PaymentRequired to """{"error":"openrouter_credit"}"""
                else { routerConnected = true; ok to """{"provider":"openrouter","state":"connected"}""" }
            path.contains("/sign-in/") && method == "DELETE" -> HttpStatusCode.NoContent to ""
            path.endsWith("/handoff") -> ok to """{"reference":"qr-${"7".repeat(40)}","expiresAt":${now + 300}}"""
            method == "DELETE" -> { routerConnected = false; consents.remove("openrouter"); ok to """{"provider":"openrouter","removed":true}""" }
            else -> null
        }
    }

    /** The "ai-…" scenes' answers; null outside them, where the reader has no AI accounts to sign in to. */
    /** The owner's libraries for an "admin-libraries…" scene. */
    private fun libraries(scene: String): String {
        val kinds = if (scene == "none") "[]" else """[{"id":"folder","name":"Folder","location":"Folder on this server","example":"/srv/books"},
            {"id":"server","name":"Library server","location":"Address","example":"https://library.example.org/wordperch-library","credential":"Access key","accounts":true}]"""
        return """{"libraries":[
            {"id":"home","name":"Kavita","kind":"Kavita","location":"http://kavita:5000","first":true,"state":"connected","books":${fixture.books.size}},
            {"id":"member-family","name":"Family shelf","kind":"Folder","location":"/srv/books/family","first":false,"state":"connected","books":214},
            {"id":"member-archive","name":"Old paperbacks","kind":"Folder","location":"/srv/books/archive","first":false,"state":"disabled","books":1380},
            {"id":"member-school","name":"School reading","kind":"Folder","location":"/mnt/school","first":false,"state":"unavailable","books":null},
            {"id":"member-town","name":"Town library","kind":"Library server","location":"https://library.example.org/wordperch-library","first":false,"state":"connected","books":5120,"accounts":true,"readerAccounts":true,"linkedReaders":2}],
            "kinds":$kinds}"""
    }

    private fun aiAnswer(path: String, method: String, tv: Boolean): Pair<HttpStatusCode, String>? {
        val scene = aiFixture ?: return null
        if (router) return routerAnswer(path, method, tv)
        val now = System.currentTimeMillis() / 1000
        val ok = HttpStatusCode.OK
        // "ai-codex…" scenes (#170): the operator's ChatGPT plan through Codex, and another reader who can't use it.
        if (scene.startsWith("ai-codex")) return when {
            path.endsWith("/me/ai") -> {
                val codex = when (scene) {
                    "ai-codex-other" -> "\"state\":\"not_for_you\",\"reason\":\"$CODEX_NOT_FOR_YOU\""
                    "ai-codex-done" -> "\"state\":\"connected\",\"lastUsedAt\":${now - 3_600}"
                    else -> "\"state\":\"signed_out\""
                }
                ok to """{"signInHere":${!tv},"connections":[
                    {"provider":"codex","label":"ChatGPT","domain":"auth.openai.com",$codex,"method":"device_code","tasks":["explain"],$CODEX_SAYS},
                    {"provider":"openrouter","label":"OpenRouter","domain":"openrouter.ai","state":"needs_sign_in","method":"api_key","credential":"intelligence/openrouter","lastUsedAt":${now - 9 * 86_400},"tasks":["explain","recap","quiz"],$ROUTER_SAYS}]}"""
            }
            path.endsWith("/sign-in") && method == "POST" && scene == "ai-codex-setting" ->
                HttpStatusCode.Conflict to """{"code":"codex_sign_in_setting"}"""
            path.endsWith("/sign-in") && method == "POST" ->
                ok to """{"flow":"flow-0123456789abcdef","authorizeUrl":"https://auth.openai.com/codex/device","domain":"auth.openai.com","expiresAt":${now + 900},"userCode":"ABCD-12345"}"""
            path.contains("/sign-in/") && method == "GET" -> ok to """{"provider":"codex","state":"waiting"}"""
            path.contains("/sign-in/") && method == "DELETE" -> HttpStatusCode.NoContent to ""
            path.endsWith("/handoff") -> ok to """{"reference":"qr-${"7".repeat(40)}","expiresAt":${now + 300}}"""
            else -> null
        }
        return when {
            path.endsWith("/me/ai") -> {
                val claude = if (claudeConnected) "\"state\":\"connected\",\"lastUsedAt\":null" else "\"state\":\"signed_out\""
                // The OpenAI API is offered only where its consent sheet is shown; elsewhere its key is a leftover.
                val openai = if (scene != "ai-consent-openai") "" else """,
                    {"provider":"openai","label":"OpenAI","domain":"platform.openai.com","state":"connected","method":"api_key","credential":"intelligence/openai","lastUsedAt":${now - 3 * 86_400},"tasks":["explain"],$OPENAI_SAYS}"""
                ok to """{"signInHere":${!tv},"connections":[
                    {"provider":"claude","label":"Claude","domain":"claude.ai",$claude,"method":"${if (claudePlan) "paste_code" else "device_code"}","tasks":["explain"],$CLAUDE_SAYS},
                    {"provider":"chatgpt","label":"ChatGPT","domain":"auth.openai.com","state":"connected","method":"device_code","lastUsedAt":${now - 86_400},"tasks":["conversation"],$CHATGPT_SAYS},
                    {"provider":"openrouter","label":"OpenRouter","domain":"openrouter.ai","state":"needs_sign_in","method":"api_key","credential":"intelligence/openrouter","lastUsedAt":${now - 9 * 86_400},"tasks":["explain","recap","quiz"],$ROUTER_SAYS}$openai]}"""
            }
            path.endsWith("/sign-in") && method == "POST" && claudePlan ->
                ok to """{"flow":"flow-0123456789abcdef","authorizeUrl":"https://claude.ai/oauth/authorize?code=true&state=synthetic","domain":"claude.ai","expiresAt":${now + 600}}"""
            path.endsWith("/handoff/redeem") && method == "POST" ->
                ok to """{"flow":"flow-0123456789abcdef","authorizeUrl":"https://claude.ai/oauth/authorize?code=true&state=synthetic","domain":"claude.ai","expiresAt":${now + 600}}"""
            path.endsWith("/sign-in") && method == "POST" ->
                ok to """{"flow":"flow-0123456789abcdef","authorizeUrl":"https://claude.ai/device","domain":"claude.ai","expiresAt":${now + 600},"userCode":"WDJB-MJHT"}"""
            path.contains("/sign-in/") && method == "GET" -> {
                val state = when (scene) {
                    "ai-done" -> "connected"; "ai-refused" -> "refused"; "ai-expired" -> "expired"; "ai-cancelled" -> "cancelled"; else -> "waiting"
                }
                if (state == "connected") claudeConnected = true
                ok to """{"provider":"claude","state":"$state"}"""
            }
            path.contains("/sign-in/") && method == "DELETE" -> HttpStatusCode.NoContent to ""
            path.endsWith("/handoff") -> ok to """{"reference":"qr-${"7".repeat(40)}","expiresAt":${now + 300}}"""
            method == "DELETE" -> ok to """{"provider":"chatgpt","removed":true}"""
            else -> null
        }
    }

    /** While true, the "down" Inbox fixture answers like a server that cannot be reached. */
    @Volatile var inboxDown = inboxFixture == "down"
    private val inFlight = java.util.concurrent.atomic.AtomicInteger()
    val log = java.util.concurrent.CopyOnWriteArrayList<String>()
    /** The last study request run, as the reader chose it (#61). */
    @Volatile var studied: StudyRequest? = null
    /** The id of every note a screen added, in order; the same id twice is a retry, not a second note. */
    val addedNotes = java.util.concurrent.CopyOnWriteArrayList<String>()
    /** Notes the TV sent on to the phone (#185), and a gate a check can hold the next one at. */
    val sentDrafts = java.util.concurrent.CopyOnWriteArrayList<String>()
    @Volatile var draftGate: kotlinx.coroutines.CompletableDeferred<Unit>? = null
    @Volatile private var last = System.currentTimeMillis()

    /** True once no request has been open for a moment, so the screen has what it asked for. */
    fun quiet(): Boolean = inFlight.get() == waiting.get() && System.currentTimeMillis() - last > 400

    private val json = Json { encodeDefaults = true }

    private fun book(b: FixtureBook, tv: Boolean): JsonObject = buildJsonObject {
        put("id", b.id)
        put("title", b.title)
        put("library", "Books")
        put("author", b.author)
        put("editionId", "e${b.id}")
        put("sectionHref", if (b.progress > 0) "c${b.chapter ?: 1}.xhtml" else null)
        put("progressPercent", b.progress)
        // As the server does: the reading state goes with the place.
        put("status", when { b.progress >= 100 -> "finished"; b.progress > 0 -> "reading"; else -> "unread" })
        put("coverPath", if (tv) "display/covers/${b.id}" else "books/${b.id}/cover")
        b.chapter?.let { put("chapter", it) }
        put("chapters", b.chapters ?: 24)
        b.minutesLeft?.let { put("minutesLeft", it) }
        put("minutes", b.minutes ?: 600)
    }

    private val review = CardReview("b".repeat(32), 2, 1, 1, true)
    internal val proposals = proposalFixture?.let { ProposalNotes(it, fixture.current) }
    private fun notes() = proposals?.listed() ?: JsonArray(fixture.notes.mapIndexed { i, n ->
        buildJsonObject {
            if (n.id == "n3") {
                put("kind", "note")
                put("href", if (savedStudy) "c7.xhtml#0" else "c7.xhtml")
                if (savedStudy) put("revision", 1)
                put("quote", if (notePlan) sampleSource.quote else "Behind him the door opened.")
            }
            put("id", n.id); put("title", n.title); put("bookTitle", n.bookTitle); put("chapter", n.chapter)
            put("body", n.body); put("createdAt", 1_765_000_000L - i)
            if (savedStudy && n.id == "n4") {
                put("kind", "note")
                put("chapter", "Chapter 7")
                put("href", "c7.xhtml#0")
                put("quote", "Behind him the door opened.")
                put("revision", 2)
                put("body", "The sound tells Paul someone has entered.\n\n#explanation")
            }
            if (sampleCards && n.id == "n3") {
                put("body", "What tells Paul that someone has entered the room?\n\nHe hears the door open behind him.\n\n#flashcard")
                put("review", json.encodeToJsonElement(CardReview.serializer(), review))
            }
            if (anchoredNote && n.id == "n1") {
                put("kind", "note")
                put("quote", "The swordmaster laughed and kept his counsel.")
                put("revision", 1)
                put("placement", "review")
            }
            if ((resumeStudy || savedStudy) && n.id == "saved-recap") {
                put("kind", "note")
                put("href", "c7.xhtml#0")
                put("quote", "Behind him the door opened.")
                put("revision", 1)
            }
            fixture.books.firstOrNull { it.title == n.bookTitle }?.let { put("bookId", it.id) }
        }
    })

    /** The Highlights view's sample (#143): original passages in three of the fixture's books, filtered as the server does. */
    private fun highlights(q: io.ktor.http.Parameters): JsonObject {
        val books = fixture.books.take(3)
        val samples = listOf(
            Triple(0, "The lamps along the quay came on one at a time, as if someone were walking ahead of us lighting them.", "The quay scene mirrors the opening. #lightbringer #structure"),
            Triple(0, "She kept the letter folded in her coat for a week before she read it.", ""),
            Triple(1, "Every map is a decision about what to leave out.", "Good line for the essay on attention. #maps #essay"),
            Triple(1, "The river had moved twice in living memory, and the town had followed it both times.", "#maps"),
            Triple(2, "He learned the names of the stars by learning which ones vanished first at dawn.", "Inversion: knowing by absence. #structure"),
            Triple(0, "Nobody on the island said goodbye; they said see you at the tide.", ""),
            Triple(2, "The workshop smelled of cedar and of the cold coming in under the door.", "#setting"),
        )
        val all = samples.mapIndexed { i, (b, quote, note) ->
            val book = books[b % books.size]
            buildJsonObject {
                put("id", "hl$i"); put("bookId", book.id); put("bookTitle", book.title); put("chapter", 2 + i)
                put("href", "c${2 + i}.xhtml#${40 * i}"); put("quote", quote); put("note", note)
                put("tags", JsonArray(Regex("#([a-z]+)").findAll(note).map { JsonPrimitive(it.groupValues[1]) }.toList()))
                put("createdAt", 1_765_000_000L - i * 190_000L); put("updatedAt", 1_765_000_000L - i * 190_000L)
            }
        }
        val words = q["q"].orEmpty().lowercase().split(' ').filter { it.isNotBlank() }
        val shown = all.filter { h ->
            val text = h.toString().lowercase()
            (q["book"] == null || h["bookId"]?.jsonPrimitive?.content == q["book"]) &&
                (q["tag"] == null || h["tags"].toString().contains("\"${q["tag"]}\"")) &&
                (q["from"]?.toLongOrNull()?.let { from -> h["createdAt"]!!.jsonPrimitive.long >= from } ?: true) &&
                words.all { it.removePrefix("#") in text }
        }
        return buildJsonObject {
            put("highlights", JsonArray(shown)); put("total", shown.size)
            put("books", JsonArray(books.map { book ->
                buildJsonObject { put("id", book.id); put("title", book.title); put("count", all.count { it["bookId"]?.jsonPrimitive?.content == book.id }) }
            }))
            put("tags", JsonArray(listOf("structure", "maps", "essay", "lightbringer", "setting").map(::JsonPrimitive)))
        }
    }

    private fun home(tv: Boolean, query: String = ""): JsonObject {
        // Signed in, but the reader's Kavita account sees no library (#196).
        if (householdFixture == "no-library") return buildJsonObject {
            if (tv) put("deviceName", fixture.display)
            put("readerName", "sam"); put("canRead", false); put("books", JsonArray(emptyList())); put("notes", JsonArray(emptyList()))
            put("noLibrary", true)
        }
        val current = fixture.book(fixture.current)
        val q = query.trim()
        val matches = fixture.books.filter { q.isEmpty() || it.title.contains(q, true) || it.author.contains(q, true) }
        return buildJsonObject {
            if (tv) put("deviceName", fixture.display)
            put("readerName", fixture.reader)
            put("canRead", true)
            put("featured", book(current, tv))
            put("books", JsonArray(matches.map { book(it, tv) }))
            put("notes", notes())
            val shelved = if (curatedHome && q.isEmpty()) setOf("2084", "3062", "3174") else emptySet()
            put("reading", JsonArray(fixture.books.filter { it.id != current.id && it.progress in 1..99 && it.id !in shelved }.map { book(it, tv) }))
            val borrowedHome = loanFixture == "home-borrowed" && q.isEmpty()
            if ((curatedHome || borrowedHome) && q.isEmpty()) put("shelves", buildJsonArray {
                // #100: Dune, lent to the reader by Sam.
                if (borrowedHome) add(buildJsonObject {
                    put("id", "borrowed"); put("title", "Borrowed"); put("why", "From Sam until Jan 13")
                    put("books", JsonArray(listOf(JsonObject(book(fixture.book("75"), tv) + ("loan" to borrowedLoan())))))
                })
                // The household edition's holiday row leads today, right after Continue reading.
                if (curatedHome) for ((id, title, books) in listOf(
                    Triple("series", "Next in your series", listOf("2433", "6083", "1922")),
                    Triple("season", "Holiday reads", listOf("3839", "2011", "106")),
                    Triple("shelf", "Back on your shelf", listOf("2084", "3062", "3174")),
                )) add(buildJsonObject {
                    put("id", id); put("title", title)
                    put("why", when (id) {
                        "series" -> "What comes next in series you're reading"
                        "season" -> "Christmas is on December 25"
                        else -> "Started, then left for six months or more"
                    })
                    if (id == "season") { put("theme", "holiday"); put("accent", "pine"); put("lead", true) }
                    put("books", JsonArray(books.map { b ->
                        // What reading on skips (#136): the series' third book isn't in the library.
                        if (seriesNote && id == "series" && b == books.first()) JsonObject(book(fixture.book(b), tv) + ("note" to JsonPrimitive("Book 3 isn't in your library")))
                        else book(fixture.book(b), tv)
                    }))
                })
            })
            fixture.passage?.let { p -> put("passage", buildJsonObject { put("text", p.text); p.chapter?.let { put("chapter", it) } }) }
            if (offlineFixture == "offline-library-down") put("libraryOffline", true)
            put("catchUp", buildJsonArray {
                if (sampleCards) add(buildJsonObject {
                    put("kind", "cards"); put("title", "1 card due"); put("body", "Review flashcards")
                })
                fixture.catchUp.forEach { c ->
                    add(buildJsonObject { put("kind", c.kind); put("title", c.title); put("body", c.body) })
                }
            })
        }
    }

    // The owner's Home controls (#99), as a server keeps them between the scene's requests.
    private var homeAi = false
    private var homeFrozen: String? = null
    private var homePinned: String? = null
    private val homeOff = mutableSetOf<String>()
    private val homeDates = mutableListOf<JsonObject>()
    private val homeThemes = listOf(
        listOf("halloween", "For October nights", "Oct 1 – Oct 31"), listOf("thanksgiving", "Cozy reads for Thanksgiving", "Nov 1 – Nov 26"),
        listOf("holiday", "Holiday reads", "Nov 27 – Dec 26"), listOf("new-year", "A fresh start", "Dec 27 – Jan 10"),
        listOf("valentines", "Love stories", "Feb 1 – Feb 14"), listOf("school", "Back to school", "Aug 15 – Sep 15"),
        listOf("winter", "For winter evenings", "Dec 1 – Feb 28"), listOf("spring", "Spring reads", "Mar 1 – May 31"),
        listOf("summer", "Summer reads", "Jun 1 – Aug 31"), listOf("autumn", "Autumn reads", "Sep 1 – Nov 30"),
    )

    private fun homeAdminAnswer(path: String, method: String, body: String): String {
        val input = runCatching { json.parseToJsonElement(body) as JsonObject }.getOrNull()
        fun text(key: String) = (input?.get(key) as? kotlinx.serialization.json.JsonPrimitive)?.takeIf { it.isString }?.content
        fun flag(key: String) = (input?.get(key) as? kotlinx.serialization.json.JsonPrimitive)?.content?.toBooleanStrictOrNull()
        when {
            method == "PUT" -> {
                flag("ai")?.let { homeAi = it }
                flag("frozen")?.let { homeFrozen = if (it) "2026-12-14" else null }
                text("turnOff")?.let { homeOff += it; if (homePinned == it) homePinned = null }
                text("turnOn")?.let { homeOff -= it }
                text("pin")?.let { homePinned = it.ifEmpty { null }; homeOff -= it }
            }
            method == "POST" -> homeDates += buildJsonObject {
                put("id", "date-0000000${homeDates.size + 1}"); put("title", text("title") ?: ""); put("starts", text("starts") ?: "")
                put("ends", text("ends") ?: ""); put("words", input?.get("words") ?: JsonArray(emptyList())); put("off", false)
            }
            method == "DELETE" -> homeDates.removeAll { (it["id"] as kotlinx.serialization.json.JsonPrimitive).content == path.substringAfterLast('/') }
        }
        fun row(theme: String, title: String, why: String, accent: String, books: Int, sample: List<String>, lead: Boolean) = buildJsonObject {
            put("theme", theme); put("title", title); put("why", if (theme == homePinned) "Pinned by your server's owner" else why); put("accent", accent)
            put("books", books); put("sample", JsonArray(sample.map { kotlinx.serialization.json.JsonPrimitive(fixture.book(it).title) }))
            put("lead", lead && theme != homePinned); put("pinned", theme == homePinned)
        }
        fun edition(day: String, leads: Boolean, model: Boolean) = buildJsonObject {
            put("day", day); put("source", if (model) "model" else "rules")
            val rows = listOf(
                Triple("school", row("school", "Back to school", "It's back-to-school season", "ink", 5, listOf("196", "75", "3174"), false), false),
                Triple("holiday", row("holiday", if (model) "Stories for the longest nights" else "Holiday reads", "Christmas is on December 25", "pine", 14, listOf("3839", "2011", "106"), leads), true),
                Triple("winter", row("winter", "For winter evenings", "It's winter", "frost", 9, listOf("1922", "2433", "6083"), false), true),
            ).filter { (id, _, inSeason) -> id !in homeOff && (inSeason || id == homePinned) }.sortedBy { it.first != homePinned }.map { it.second }
            put("rows", JsonArray(rows))
        }
        return buildJsonObject {
            put("ai", homeAi); put("aiAvailable", true); homeFrozen?.let { put("frozen", it) }; homePinned?.let { put("pinned", it) }
            put("themes", JsonArray(homeThemes.map { (id, title, window) -> buildJsonObject {
                put("id", id); put("title", title); put("window", window); put("showing", id in setOf("holiday", "winter")); put("off", id in homeOff)
            } }))
            put("dates", JsonArray(homeDates))
            put("today", edition("2026-12-14", false, false))
            put("tomorrow", if (homeFrozen != null) edition("2026-12-14", false, false) else edition("2026-12-15", true, homeAi))
        }.toString()
    }

    private fun search(tv: Boolean, query: String): JsonObject {
        val q = query.trim()
        val hits = fixture.books.filter { q.isNotEmpty() && (it.title.contains(q, true) || it.author.contains(q, true)) }
        return buildJsonObject {
            put("query", q)
            hits.firstOrNull()?.let { put("top", book(it, tv)) }
            put("books", JsonArray(hits.drop(1).map { book(it, tv) }))
        }
    }

    private fun detail(id: String, tv: Boolean): JsonObject {
        val b = fixture.book(id)
        val count = b.chapters ?: 24
        return buildJsonObject {
            put("book", book(b, tv).let { if (loanFixture?.startsWith("book-borrowed") == true && id == "75") JsonObject(it + ("loan" to borrowedLoan())) else it })
            put("canRead", true)
            put("sections", buildJsonArray {
                // The book's notes the listed chapters don't hold sit in the chapters before them.
                val first = fixture.chapterList.minOf { it.n }
                val rest = ((b.notes ?: 0) - fixture.chapterList.sumOf { it.notes }).coerceAtLeast(0)
                for (n in 1..count) {
                    val listed = fixture.chapterList.firstOrNull { it.n == n }
                        ?: if (n < first) FixtureChapter(n, rest / (first - 1) + if (n <= rest % (first - 1)) 1 else 0, 14 + (n * 7) % 17) else null
                    val minutes = listed?.minutes ?: (14 + (n * 7) % 17)
                    add(buildJsonObject {
                        put("href", "c$n.xhtml"); put("index", n); put("length", minutes * 1500)
                        put("chapter", n); put("minutes", minutes); put("notes", listed?.notes ?: 0)
                    })
                }
            })
            put("enrichments", JsonArray(emptyList()))
            put("notes", notes())
            put("about", buildJsonObject {
                b.summary?.let { put("summary", it) }
                put("genres", JsonArray(listOfNotNull(b.genre).map(::JsonPrimitive)))
                b.year?.let { put("year", it) }
                put("writers", JsonArray(listOf(JsonPrimitive(b.author))))
            })
        }
    }

    private val chapterText get() = fixture.readerText
    private fun current() = fixture.book(fixture.current)

    private val study = StudyFixture(quizFirst).apply {
        if (resumeStudy) {
            reply(StudyRequest("quiz"))
            reply(StudyRequest("grade", index = 0, picks = listOf(1)))
        }
    }
    private val planned = java.util.concurrent.ConcurrentHashMap<String, StudyRequest>()
    private val completed = java.util.concurrent.ConcurrentHashMap<String, StudyPage>()
    private val waiting = java.util.concurrent.atomic.AtomicInteger()
    /**
     * The motion record's stand-in cover loader (#75): "slow" holds every cover request until [releaseCovers],
     * as a slow network would, and "missing" answers that the book has no artwork.
     */
    @Volatile var coverLoader: String? = null
    private val coverGate = kotlinx.coroutines.CompletableDeferred<Unit>()
    fun releaseCovers() { coverGate.complete(Unit) }
    private var trialResult: DemoResult? = null
    private val notePlan = practice?.startsWith("highlight-plan-") == true
    private val target = if (notePlan) HighlightTarget.CHATGPT else HighlightTarget.PRACTICE
    private val companion = if (notePlan) TrialChoice(target.prefix + "b".repeat(43), "Sample B")
        else TrialChoice(target.prefix + "a".repeat(43), "Practice reader")
    private val sampleSource = StudySource(7, "c7.xhtml", 0, HighlightTarget.sampleQuote.length,
        HighlightTarget.sampleQuote, highlighted = true)
    private val trialModels = listOf(TrialChoice("a", "Sample A"), TrialChoice("b", "Sample B"))
    private var intelligence = IntelligenceState(models = listOf(
        ModelOption("local:qwen", "Qwen 2.5", "Ollama", "local", readingTasks),
        ModelOption("local:gemma", "Gemma 3", "Ollama", "local", readingTasks),
    ), localState = "ready", automaticModelId = "local:qwen", settings = IntelligencePreferences(favorites = listOf("local:qwen")),
        recent = listOf(
            ModelReceipt("sample", "explain", "Qwen 2.5", "local", "completed", System.currentTimeMillis() / 1000 - 360),
            ModelReceipt("study", "study_prompt", "Gemma 3", "local", "cancelled", System.currentTimeMillis() / 1000 - 720),
            ModelReceipt("summary", "chapter_summary", "Gemma 3", "local", "unknown", System.currentTimeMillis() / 1000 - 3600),
        ))
    init {
        // OpenCode serves OpenRouter in the agent runtime (#157); until it does, no `account:` choice is offered.
        // "ai-router-on" accepted free models' terms an hour ago; "ai-router-terms…" hasn't yet.
        if (router) intelligence = IntelligenceState(models = emptyList(), localState = "unconfigured", settings = IntelligencePreferences(
            openRouterFreeAcceptedAt = if (aiFixture == "ai-router-on") System.currentTimeMillis() / 1000 - 3600 else null))
        if (activityFixture) intelligence = intelligence.copy(recent = intelligence.recent + listOf(
            ModelReceipt("practice", "explain", "Sample", "notes-sample", "completed", System.currentTimeMillis() / 1000 - 7200),
            ModelReceipt("plan", "explain", "Sample model", "openai", "unknown", System.currentTimeMillis() / 1000 - 86400),
        ))
        // Deliberately fictional model names. These numbers exercise layout and selection only.
        if (guideFixture != null) intelligence = intelligence.copy(
            models = intelligence.models.mapIndexed { i, m -> m.copy(label = if (i == 0) "Sample A" else "Sample B") },
            reviews = if (guideFixture == "model-missing") emptyList() else listOf(
                ModelReview("local:qwen", "explain", "explain-v1", "a".repeat(64), 16, 17, 7, 1400, 580),
                ModelReview("local:gemma", "explain", "explain-v1", "a".repeat(64), 17, 17, 7, 1600, 880),
            ),
            settings = if (guideFixture == "model-missing") IntelligencePreferences(defaultModel = "local:gone",
                tasks = mapOf("explain" to "local:gone"), favorites = listOf("local:gone")) else intelligence.settings,
        )
    }
    private val now = System.currentTimeMillis() / 1000
    private val usageReceipts = mutableListOf(
        ModelReceipt("u-claude", "explain", "Sample Sonnet", "claude", "completed", now - 600, provider = "claude",
            charge = "allowance", inputTokens = 1840, outputTokens = 212),
        ModelReceipt("u-router", "ask", "Sample Router 2", "openrouter", "completed", now - 2400, provider = "openrouter",
            charge = "confirmed", inputTokens = 2210, outputTokens = 348, cost = 4_200, currency = "USD"),
        ModelReceipt("u-lost", "explain", "Sample Router 2", "openrouter", "unknown", now - 5400, provider = "openrouter",
            charge = "unknown"),
        ModelReceipt("u-mismatch", "recap", "Sample Router 3", "openrouter", "completed", now - 9000, provider = "openrouter",
            charge = "estimate", inputTokens = 5120, outputTokens = 610, cost = 31_000, currency = "USD", requestedModel = "Sample Router 2"),
        ModelReceipt("u-local", "explain", "Qwen 2.5", "local", "completed", now - 12000),
    )
    private fun usageSummary() = when (usageFixture) {
        "stopped" -> UsageSummary(20, 212, UsageLimits(20, 600), 1, listOf(UsageCost("USD", 1_240_000)), 1)
        else -> UsageSummary(16, 148, UsageLimits(20, 600), usageReceipts.count { it.uncertain },
            listOf(UsageCost("USD", 420_000), UsageCost("USD", 31_000, estimated = true)), usageReceipts.count { it.uncertain })
    }
    init {
        if (usageFixture != null) intelligence = intelligence.copy(recent = usageReceipts, usage = usageSummary())
    }
    val savedModelSettings get() = intelligence.settings
    private val privacy = mutableMapOf<String, BookPrivacy>()

    // The household's setup (#76) as the scene changes it.
    /** TV codes cancelled, for the pairing scene's check (#196). */
    @Volatile var pairingsCancelled = 0
    private var setupClaimed = setupFixture != null && setupFixture != "new"
    private var setupLibrary = setupFixture in setOf("preview", "preview-empty", "invite", "read", "ready", "admin")
    private var setupEmpty = setupFixture == "preview-empty"
    private var setupSeen = setupFixture in setOf("invite", "read", "ready", "admin")
    private val setupSkipped = if (setupFixture == "ready" || setupFixture == "read") mutableSetOf("invite") else mutableSetOf()
    private var setupInvites = 0
    private var setupReading = false
    private var setupOpened = setupFixture == "ready"
    private var setupDismissed = false
    /** What connecting the stand-in Kavita finds: two libraries and the fixture's books, or nothing. */
    val setupFound get() = buildJsonObject {
        put("libraries", buildJsonArray { if (!setupEmpty) { add(JsonPrimitive("Fiction")); add(JsonPrimitive("Family shelf")) } })
        put("books", if (setupEmpty) 0 else fixture.books.size)
        put("titles", buildJsonArray { if (!setupEmpty) fixture.books.take(5).forEach { add(JsonPrimitive(it.title)) } })
    }
    private fun setupProgress() = buildJsonObject {
        val done = mapOf("owner" to true, "library" to setupLibrary, "preview" to (setupLibrary && setupSeen), "invite" to (setupInvites > 0), "read" to setupOpened)
        val waiting = !setupLibrary && "library" in setupSkipped
        val states = listOf("owner", "library", "preview", "invite", "read").map { id ->
            id to when { done.getValue(id) -> "done"; id in setupSkipped || (waiting && id != "owner") -> "skipped"; else -> "todo" }
        }
        put("steps", buildJsonArray { states.forEach { (id, st) -> add(buildJsonObject { put("id", id); put("state", st) }) } })
        states.firstOrNull { it.second == "todo" }?.let { put("next", it.first) }
        if (setupLibrary) put("found", setupFound)
        put("readers", if (setupReading) 1 else 0); put("invitations", setupInvites)
        put("dismissed", setupDismissed); put("finished", states.all { it.second == "done" })
    }
    private fun setupAnswer(method: String, path: String, body: String): Pair<HttpStatusCode, String>? {
        val profile = """{"id":"7d0c1f7e-1f7a-4c39-9d76-5d1c2b9a4e11","name":"${fixture.reader}","role":"reader"}"""
        if (path.contains("/editions/") || path.endsWith("/prepare")) setupOpened = true
        return when {
            path.endsWith("/setup/status") -> HttpStatusCode.OK to """{"state":"${if (setupClaimed) "owner_exists" else "claim_required"}"}"""
            path.endsWith("/setup/claim") -> { setupClaimed = true; HttpStatusCode.Created to """{"state":"owner_ready"}""" }
            path.endsWith("/admin/overview") -> if (!setupClaimed) HttpStatusCode.Forbidden to """{"code":"owner_required"}"""
                else HttpStatusCode.OK to """{"version":"dev","uptimeSeconds":600,${if (setupLibrary) "\"kavitaOrigin\":\"http://kavita:5000\"," else ""}"books":${if (setupLibrary && !setupEmpty) fixture.books.size else 0},"readers":${if (setupReading) 1 else 0},"devices":0}"""
            path.endsWith("/capabilities") -> HttpStatusCode.OK to """{"apiMajor":2,"libraryConfigured":$setupLibrary,"displayMajor":1}"""
            path.endsWith("/admin/setup") -> {
                if (method == "POST") {
                    val step = Regex("\"step\"\\s*:\\s*\"(\\w+)\"").find(body)?.groupValues?.get(1)
                    when (Regex("\"action\"\\s*:\\s*\"(\\w+)\"").find(body)?.groupValues?.get(1)) {
                        "skip" -> step?.let { setupSkipped += it }
                        "done" -> setupSeen = true
                        "resume" -> { step?.let { setupSkipped -= it }; setupDismissed = false }
                        "dismiss" -> setupDismissed = true
                    }
                }
                HttpStatusCode.OK to json.encodeToString(JsonElement.serializer(), setupProgress())
            }
            path.endsWith("/admin/library") -> when {
                "wrong" in body -> HttpStatusCode.Unauthorized to """{"code":"upstream_key_rejected"}"""
                "nothing" in body -> HttpStatusCode.ServiceUnavailable to """{"code":"upstream_unavailable"}"""
                else -> {
                    setupLibrary = true; setupEmpty = "empty" in body
                    HttpStatusCode.OK to """{"version":"0.8.6","configured":true,"found":${json.encodeToString(JsonElement.serializer(), setupFound)}}"""
                }
            }
            path.endsWith("/admin/reader-invitations") -> { setupInvites++; HttpStatusCode.Created to """{"code":"${"Q7".repeat(21)}x","expiresAt":1799798400}""" }
            path.endsWith("/auth/kavita") -> { setupReading = true; HttpStatusCode.OK to profile }
            path.endsWith("/me") -> if (setupReading) HttpStatusCode.OK to profile else HttpStatusCode.Unauthorized to """{"code":"sign_in_required"}"""
            else -> null
        }
    }

    fun client(): HttpClient = HttpClient(MockEngine { request ->
        inFlight.incrementAndGet()
        log.add(request.url.encodedPath.removePrefix("/api/v2/"))
        last = System.currentTimeMillis()
        try { answer(request) } finally { last = System.currentTimeMillis(); inFlight.decrementAndGet() }
    })

    private suspend fun io.ktor.client.engine.mock.MockRequestHandleScope.answer(request: io.ktor.client.request.HttpRequestData): io.ktor.client.request.HttpResponseData {
        when (state) {
            ServerState.UNREACHABLE -> throw IOException("The fixture server is unreachable.")
            ServerState.SLOW -> awaitCancellation()
            ServerState.ANSWERS -> Unit
        }
        val path = request.url.encodedPath
        val type = headersOf(HttpHeaders.ContentType, "application/json")
        fun ok(body: JsonElement) = respond(json.encodeToString(JsonElement.serializer(), body), HttpStatusCode.OK, type)
        fun ok(body: String) = respond(body, HttpStatusCode.OK, type)
        val tv = path.contains("/display")
        val id = Regex("/(?:books|covers)/([^/]+)").find(path)?.groupValues?.get(1)
        val chapter = current().chapter ?: 1
        proposals?.answer(request)?.let { (status, body) -> return respond(body, status, type) }
        if (setupFixture != null) setupAnswer(request.method.value, path, request.body.toByteArray().decodeToString())?.let { (status, body) -> return respond(body, status, type) }
        // A TV dropping its code (#196).
        if (Regex("/api/v2/pairings/[^/]+/cancel$").containsMatchIn(path)) {
            pairingsCancelled++
            return respond("", HttpStatusCode.NoContent, type)
        }
        if (path.endsWith("/auth/kavita")) when (householdFixture) {
            "invite-expired" -> return respond("""{"code":"invitation_expired"}""", HttpStatusCode.Forbidden, type)
            "invite-other" -> return respond("""{"code":"invitation_for_another_account"}""", HttpStatusCode.Forbidden, type)
        }
        return when {
            // A series with gaps (#136): The Tide Atlas, owned 1, 2, 2.5 and 4 of 6. Every title is made up.
            Regex(".*/api/v2/(display/)?series").matches(path) -> ok(json.encodeToString(wordperch.client.SeriesGroups(listOf(
                wordperch.client.SeriesGroup("s-tide", "The Tide Atlas", 4, "Mara Quell", null, 2016, 2023, 1, "reading"),
                wordperch.client.SeriesGroup("s-lantern", "The Lantern Road", 3, "Ada Marlow", null, 2001, 2004, 3, "finished"),
            ))))
            Regex(".*/api/v2/(display/)?series/[^/]+").matches(path) -> ok(json.encodeToString(seriesFixture(path.substringAfterLast('/'))))
            path.endsWith("/me/preferences") && request.method == io.ktor.http.HttpMethod.Get -> ok(json.encodeToString(wordperch.client.ReaderPreferences(preferences)))
            path.endsWith("/me/preferences") && request.method == io.ktor.http.HttpMethod.Put -> {
                preferences = preferences + json.decodeFromString<wordperch.client.ReaderPreferences>(request.body.toByteArray().decodeToString()).values
                ok(json.encodeToString(wordperch.client.ReaderPreferences(preferences)))
            }
            // Collections and smart shelves (#135).
            path.endsWith("/me/shelves") && request.method == io.ktor.http.HttpMethod.Get -> ok(json.encodeToString(wordperch.reader.ReaderShelves(
                // Asked about one book, each collection says whether it holds it.
                request.url.parameters["book"]?.let { book ->
                    val at = fixture.books.indexOfFirst { it.id == book }
                    readerShelves.map { if (it.smart) it else it.copy(holds = at in shelfBooks(it.id)) }
                } ?: readerShelves, sharedShelves, libraries = listOf(wordperch.reader.ShelfLibrary("1", "Books"), wordperch.reader.ShelfLibrary("2", "Comics")))))
            path.endsWith("/me/shelves/preview") -> ok("""{"books":6}""")
            path.endsWith("/me/shelves") -> {
                val input = json.decodeFromString<wordperch.reader.ShelfInput>(request.body.toByteArray().decodeToString())
                val made = wordperch.reader.ReaderShelf("shelf-new-${readerShelves.size}", input.kind, input.name, input.description, input.rules,
                    input.sort ?: "added", input.shared, input.home, books = if (input.kind == "smart") null else 0)
                readerShelves = readerShelves + made
                ok(json.encodeToString(made))
            }
            path.contains("/me/shelves/") -> {
                val shelfId = path.substringAfter("/me/shelves/").substringBefore('/')
                val shelf = (readerShelves + sharedShelves).firstOrNull { it.id == shelfId }
                when {
                    shelf == null -> respond("""{"code":"shelf_not_found"}""", HttpStatusCode.NotFound, type)
                    request.method == io.ktor.http.HttpMethod.Delete -> { readerShelves = readerShelves - shelf; respond("", HttpStatusCode.NoContent) }
                    path.endsWith("/order") -> respond("", HttpStatusCode.NoContent)
                    request.method == io.ktor.http.HttpMethod.Post -> ok(json.encodeToString(shelf.copy(books = (shelf.books ?: 0) + 1)))
                    request.method == io.ktor.http.HttpMethod.Put -> {
                        val input = json.decodeFromString<wordperch.reader.ShelfInput>(request.body.toByteArray().decodeToString())
                        val changed = shelf.copy(name = input.name, description = input.description, rules = input.rules, sort = input.sort ?: shelf.sort,
                            shared = input.shared, home = input.home)
                        readerShelves = readerShelves.map { if (it.id == shelfId) changed else it }
                        ok(json.encodeToString(changed))
                    }
                    else -> ok(json.encodeToString(shelf))
                }
            }
            (path.endsWith("/api/v2/books") || path.endsWith("/api/v2/display/books")) && request.url.parameters["shelf"] != null -> {
                val picks = shelfBooks(request.url.parameters["shelf"]!!).mapNotNull { fixture.books.getOrNull(it) }
                ok(buildJsonObject {
                    put("libraries", JsonArray(listOf(JsonPrimitive("Books"))))
                    put("books", JsonArray(picks.map {
                        buildJsonObject { put("id", it.id); put("title", it.title); put("library", "Books"); put("author", it.author); put("progressPercent", it.progress) }
                    }))
                    put("total", picks.size)
                    put("nextCursor", JsonNull)
                })
            }
            // The reader's accounts on their server (#91): Kavita in use, an OpenRouter key the provider stopped accepting.
            path.endsWith("/me/fonts") && request.method == io.ktor.http.HttpMethod.Get -> ok(json.encodeToString(wordperch.reader.ReaderFonts(readerFonts)))
            path.contains("/me/fonts/") -> {
                val fontId = path.substringAfterLast('/')
                when (request.method) {
                    io.ktor.http.HttpMethod.Delete -> { readerFonts = readerFonts.filter { it.id != fontId }; respond("", HttpStatusCode.NoContent) }
                    io.ktor.http.HttpMethod.Put -> {
                        val to = json.decodeFromString<wordperch.reader.FontRename>(request.body.toByteArray().decodeToString()).family
                        val from = readerFonts.firstOrNull { it.id == fontId }?.family
                        readerFonts = readerFonts.map { if (it.family == from) it.copy(family = to) else it }
                        ok(json.encodeToString(wordperch.reader.ReaderFonts(readerFonts)))
                    }
                    // Only Harbor Display has a file to draw with; Lantern Text stands for a large font still coming.
                    else -> if (fontId == "font-harbor-light") respond(harbor, HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "font/ttf"))
                        else respond("{\"error\":\"font_not_found\"}", HttpStatusCode.NotFound, type)
                }
            }
            path.endsWith("/me/stats") -> ok(json.encodeToString(readingStats()))
            path.endsWith("/me/stats/goals") -> {
                val change = json.decodeFromString<wordperch.reader.GoalsChange>(request.body.toByteArray().decodeToString())
                readingGoals = wordperch.reader.ReadingGoals(change.booksPerYear, change.minutesPerDay, readingGoals.revision + 1)
                ok(json.encodeToString(readingGoals))
            }
            path.endsWith("/me/stats/finishes") -> {
                val change = json.decodeFromString<wordperch.reader.FinishChange>(request.body.toByteArray().decodeToString())
                val current = readingStats().books.firstOrNull { it.bookId == change.bookId }?.finishes.orEmpty()
                val next = (current.filter { it != change.at } + listOfNotNull(change.to)).sorted()
                finishEdits[change.bookId] = next
                ok(json.encodeToString(wordperch.reader.FinishDates(next)))
            }
            path.endsWith("/me/credentials") -> ok(vaultJson())
            yourLibrariesFixture && path.endsWith("/me/libraries") -> ok("""{"libraries":[
                {"id":"town","name":"Town library","credential":"Access key","state":"linked","account":"ada","linkedAt":${System.currentTimeMillis() / 1000 - 3 * 86_400}},
                {"id":"club","name":"Book club shelf","credential":"Access key","state":"needs_relink","account":"ada"},
                {"id":"school","name":"School library","credential":"Library card key","state":"not_linked"}]}""")
            path.contains("/me/ai/") && path.endsWith("/consent") -> {
                val provider = path.substringAfter("/me/ai/").substringBefore('/')
                when (request.method) {
                    io.ktor.http.HttpMethod.Delete -> { consents.remove(provider); respond("", HttpStatusCode.NoContent) }
                    io.ktor.http.HttpMethod.Put -> {
                        val change = json.decodeFromString<wordperch.study.ConsentChange>(request.body.toByteArray().decodeToString())
                        val consent = wordperch.study.SpendConsent(provider, change.perTask, change.daily, acceptedAt = 1765000000,
                            revision = (change.revision ?: 0) + 1)
                        consents[provider] = consent
                        ok(json.encodeToString(consent))
                    }
                    else -> consentTerms(provider)?.let { ok(json.encodeToString(it)) }
                        ?: respond("""{"code":"ai_provider_not_found"}""", HttpStatusCode.NotFound, type)
                }
            }
            path.contains("/me/credentials/") && request.method == io.ktor.http.HttpMethod.Delete -> {
                val handle = path.substringAfterLast('/')
                synchronized(vault) { vault.removeAll { it.first == handle } }
                respond("", HttpStatusCode.NoContent)
            }
            path.contains("/me/credentials/") && request.method == io.ktor.http.HttpMethod.Put -> {
                val provider = path.substringAfterLast('/')
                val now = System.currentTimeMillis() / 1000
                synchronized(vault) { vault.replaceAll { if (it.first == provider) Triple(it.first, "linked", now) else it } }
                ok(vaultEntry(provider, "linked", now))
            }
            noteConflict && path.endsWith("/books/75/notes") -> {
                val note = wordperch.client.ReaderNote("parallel", "75", "c7.xhtml", 0, 26,
                    "Behind him the door opened.", "The door opens before he can decide whether to turn around. I want to watch for that pause again.",
                    7, 10, 15, revision = 2)
                ok(json.encodeToString(wordperch.client.ReaderNotes(listOf(note))))
            }
            // Server jobs (#150): the owner's full list, or a reader's own and the server's.
            path.contains("api/v2/admin/jobs") -> ok(serverJobs(owner = true))
            path.endsWith("api/v2/jobs") || path.endsWith("api/v2/display/jobs") -> ok(if (jobsFixture) serverJobs(owner = false) else "{\"jobs\":[]}")
            // The server's own build for About (#45): a development build unless WP_SERVER_BUILD names one.
            path.endsWith("api/v2/release") -> ok("""{"version":"0.1.0","build":${System.getenv("WP_SERVER_BUILD")?.toIntOrNull() ?: 0}}""")
            inboxFixture != null && path.endsWith("/inbox/seen") -> respond("", HttpStatusCode.NoContent)
            inboxFixture != null && path.endsWith("/inbox") -> when {
                inboxFixture == "empty" -> ok("""{"items":[],"unread":0}""")
                inboxFixture == "hold" -> { waiting.incrementAndGet(); try { awaitCancellation() } finally { waiting.decrementAndGet() } }
                inboxDown -> respond("""{"code":"unavailable"}""", HttpStatusCode.ServiceUnavailable, type)
                else -> {
                    val now = System.currentTimeMillis() / 1000
                    ok("""{"items":[{"id":"book:75","kind":"book","title":"A new book is ready","body":"Dune","bookId":"75","at":${now - 600},"unread":true},""" +
                        """{"id":"admin:1","kind":"admin","title":"From your server's admin","body":"The library moves to the new disk tonight.","at":${now - 7200},"unread":false}],"unread":1}""")
                }
            }
            containersFixture != null && path.endsWith("/admin/agent-runtime/claude/rollback") ->
                ok("""{"status":"rolled_back","image":"sha256:9b7e2d4c1a0f8e6d5c4b3a29180716f5e4d3c2b1a09f8e7d6c5b4a3928170615"}""")
            containersFixture != null && path.endsWith("/admin/agent-runtime") -> ok(when (containersFixture) {
                "ready", "claude", "codex" -> """{"engine":{"kind":"podman","version":"5.4.0","rootless":true},"warning":null,"unavailable":null,
                    "harnesses":[{"id":"claude","label":"Claude","version":"2.3.0","installed":"2.3.0","state":"ready",
                    "lastCheck":{"at":1765700000,"outcome":"unchanged"},
                    "image":{"digest":"sha256:4f1c9a07d2e83b56c0a1f9e2d7b4c3a8e6f5d4c3b2a1908f7e6d5c4b3a291807","version":"2.3.0","revision":"8c2e41f0","programSha256":"${"a".repeat(64)}","verified":true},
                    "previous":{"digest":"sha256:9b7e2d4c1a0f8e6d5c4b3a29180716f5e4d3c2b1a09f8e7d6c5b4a3928170615","version":"2.2.9","revision":"3d9a7b12","programSha256":"${"b".repeat(64)}","verified":true},
                    "runs":[{"kind":"explain","startedAt":${System.currentTimeMillis() / 1000 - 40},"seconds":null,"outcome":"running","reason":null},
                      {"kind":"explain","startedAt":${System.currentTimeMillis() / 1000 - 420},"seconds":6,"outcome":"completed","reason":null},
                      {"kind":"status","startedAt":${System.currentTimeMillis() / 1000 - 430},"seconds":1,"outcome":"completed","reason":null},
                      {"kind":"explain","startedAt":${System.currentTimeMillis() / 1000 - 3000},"seconds":12,"outcome":"stopped","reason":null},
                      {"kind":"sign_in","startedAt":${System.currentTimeMillis() / 1000 - 7400},"seconds":null,"outcome":"refused","reason":"The proxy stopped"}]}],"updates":"daily",
                    "egress":[{"provider":"claude","label":"Claude","state":"running","hosts":["anthropic.com","*.anthropic.com"],"openWeb":false,
                      "since":1765700000,"restarts":1,"problem":"The proxy stopped","admitted":48,"refused":3,"refusals":[
                        {"at":"2026-12-14T12:04:10.000Z","method":"CONNECT","host":"github.com","port":"443","reason":"not-allowed"},
                        {"at":"2026-12-14T12:02:51.000Z","method":"GET","host":"example.com","port":"80","reason":"not-connect"},
                        {"at":"2026-12-14T11:58:30.000Z","method":"CONNECT","host":"intranet.home.arpa","port":"443","reason":"private-address"}]},
                      {"provider":"codex","label":"Codex","state":"stopped","hosts":["openai.com"],"openWeb":false,"since":null,
                      "restarts":0,"problem":null,"admitted":0,"refused":0,"refusals":[]}]}"""
                "rootful" -> """{"engine":{"kind":"docker","version":"28.0.1","rootless":false},
                    "warning":"The container engine runs as root. Anyone who can use it controls this computer. Agent programs still run as an unprivileged user without capabilities, but prefer rootless Podman or Docker.","unavailable":null,
                    "harnesses":[{"id":"claude","label":"Claude","version":"2.3.0","installed":"2.2.9","state":"update_available",
                    "lastCheck":{"at":1765700000,"outcome":"failed","reasons":["The program could not be fetched: Automatic downloads of this program aren't turned on yet"]}}],
                    "updates":"daily",
                    "egress":[{"provider":"claude","label":"Claude","state":"failed","hosts":["anthropic.com"],"openWeb":false,"since":1765700000,
                      "restarts":2,"problem":"The proxy could not start: This server was built without the egress proxy","admitted":0,"refused":0,"refusals":[]}]}"""
                "vm" -> """{"engine":{"kind":"docker","version":"29.3.1","rootless":false,"virtualMachine":true},"warning":null,"unavailable":null,
                    "harnesses":[{"id":"claude","label":"Claude","version":"2.3.0","installed":"2.3.0","state":"ready"}]}"""
                else -> """{"engine":null,"warning":null,"unavailable":"Needs Docker or Podman on your server",
                    "harnesses":[{"id":"claude","label":"Claude","version":"2.3.0","installed":null,"state":"needs_engine"}]}"""
            })
            path.contains("/me/ai") -> aiAnswer(path, request.method.value, tv)?.let { (status, body) -> respond(body, status, type) }
                ?: ok("""{"connections":[],"signInHere":${!tv}}""")
            containersFixture != null && path.endsWith("/admin/intelligence") -> ok("[]")
            // The owner's Claude switch (#155): this server can run Claude, and readers may not connect it yet.
            containersFixture == "claude" && path.endsWith("/admin/settings") -> ok("""{"claudeReaders":false,"claudeOffered":true}""")
            // The owner's Codex switch (#170), on for the reader who runs the server.
            containersFixture == "codex" && path.endsWith("/admin/settings") ->
                ok("""{"claudeReaders":false,"claudeOffered":true,"codexOperator":true,"codexOperatorName":"Sam","codexOffered":true,"codexVoice":true}""")
            containersFixture != null && path.endsWith("/admin/local-provider/grants") -> ok("[]")
            containersFixture != null && path.endsWith("/admin/settings") -> {
                if (request.method.value == "PUT") Regex("\"on\"\\s*:\\s*(true|false)").find(request.body.toByteArray().decodeToString())?.let { readerKeysOn = it.groupValues[1] == "true" }
                ok("""{"signInCovers":true,"name":"Home Library","offlineCacheGb":5,"offlineCacheUsed":0,"lending":true,"readerOpenCode":{"on":$readerKeysOn,"freeModel":"meta/muse-ember-1.1:free","fixed":false}}""")
            }
            containersFixture != null && path.endsWith("/admin/metadata/jobs") -> ok("""{"jobs":[],"running":0,"queued":0,"failed":0}""")
            containersFixture != null && path.endsWith("/reader/local-provider") -> ok("""{"enabled":false,"ready":false}""")
            homeAdmin && path.contains("/admin/home") -> ok(homeAdminAnswer(path, request.method.value, request.body.toByteArray().decodeToString()))
            offlineFixture == "admin-offline-copies" && path.endsWith("/admin/overview") -> ok("""{"version":"dev","uptimeSeconds":86400,"kavitaOrigin":"http://kavita:5000","books":${fixture.books.size},"readers":2,"devices":1}""")
            offlineFixture == "admin-offline-copies" && path.endsWith("/admin/settings") ->
                ok("""{"signInCovers":true,"name":"Home Library","offlineCacheGb":5,"offlineCacheUsed":1840000000}""")
            loanFixture != null && (path.endsWith("/loans") || path.contains("/api/v2/loans/")) ->
                ok(loansAnswer(request.method.value, path, request.body.toByteArray().decodeToString()))
            loanFixture == "admin-lending" && path.endsWith("/admin/overview") -> ok("""{"version":"dev","uptimeSeconds":86400,"kavitaOrigin":"http://kavita:5000","books":${fixture.books.size},"readers":3,"devices":1}""")
            loanFixture == "admin-lending" && path.endsWith("/admin/settings") -> {
                if (request.method.value == "PUT") Regex("\"lending\"\\s*:\\s*(true|false)").find(request.body.toByteArray().decodeToString())?.let { lendingOn = it.groupValues[1] == "true" }
                ok("""{"signInCovers":true,"name":"Home Library","offlineCacheGb":5,"offlineCacheUsed":1840000000,"lending":$lendingOn}""")
            }
            path.endsWith("/setup/status") -> ok("""{"state":"owner_exists"}""")
            path.endsWith("/auth/methods") -> ok(if (oidcFixture) """{"kavita":${oidcScene != "oidc-sign-in-provider-only"},"oidc":{"name":"Household ID"}}""" else """{"kavita":true}""")
            oidcFixture && path.endsWith("/admin/sign-in") -> ok("""{"source":"admin","issuer":"https://id.example.test/application/o/wordperch/","clientId":"wordperch",
                "name":"Household ID","hasSecret":true,"roleClaim":"groups","adminGroups":["wordperch-admins"],"readerGroups":["family","friends"],
                "redirectUri":"https://books.example.test/api/v2/auth/oidc/callback","logoutUri":"https://books.example.test/api/v2/auth/oidc/logout",
                "passwordSignIn":true,"passwordSignInForced":false,"groups":[{"group":"family","libraries":null,"download":true,"upload":true,"metadata":true,"intelligence":true},
                {"group":"friends","libraries":[1],"download":false,"upload":false,"metadata":false,"intelligence":true}]}""")
            oidcFixture && path.endsWith("/pairings/review") -> ok("""{"id":"p1","name":"Living room TV","expiresAt":2000000000}""")
            oidcFixture && path.endsWith("/me/sign-in") -> ok("""{"kavita":true,"oidc":{"name":"Household ID"},"linked":null}""")
            librariesFixture != null && path.contains("/admin/libraries") -> ok(libraries(librariesFixture))
            (oidcFixture || containersFixture != null || usageFixture == "admin" || pluginsFixture || homeAdmin || librariesFixture != null || jobsFixture || keysAdmin) && path.endsWith("/admin/overview") -> ok("""{"version":"dev","uptimeSeconds":86400,"kavitaOrigin":"http://kavita:5000","books":${fixture.books.size},"readers":2,"devices":1}""")
            (oidcFixture || usageFixture == "admin") && path.endsWith("/admin/readers") -> ok("""{"readers":[
                {"id":"7d0c1f7e-1f7a-4c39-9d76-5d1c2b9a4e11","name":"${fixture.reader}","active":true,"signedIn":true,"devices":[{"id":"d1","name":"Living room TV","expiresAt":2000000000}],"oidcLinked":true},
                {"id":"3b8e2a10-5c4d-4e6f-8a9b-0c1d2e3f4a5b","name":"Sam","active":true,"signedIn":false,"devices":[],"oidcLinked":false}]}""")
            oidcFixture && path.endsWith("/permissions") -> ok("""{"reader":"7d0c1f7e-1f7a-4c39-9d76-5d1c2b9a4e11","name":"${fixture.reader}",
                "permissions":{"libraries":[1],"download":true,"upload":false,"metadata":true,"intelligence":false},
                "libraries":[{"id":2,"name":"Family shelf"},{"id":1,"name":"Fiction"}],"librariesAvailable":true,"oidcLinked":true,
                "signInEmail":"reader@example.test","setBy":"groups","groups":["friends"]}""")
            usageFixture == "admin" && path.endsWith("/permissions") -> ok("""{"reader":"7d0c1f7e-1f7a-4c39-9d76-5d1c2b9a4e11","name":"${fixture.reader}",
                "permissions":{"dailyRequests":20,"monthlyRequests":600},
                "libraries":[{"id":2,"name":"Family shelf"},{"id":1,"name":"Fiction"}],"librariesAvailable":true,"oidcLinked":true,
                "usage":${json.encodeToString(usageSummary())}}""")
            !signedIn && (path.endsWith("/me") || path.endsWith("/api/v2/display")) ->
                respond("""{"code":"sign_in_required"}""", HttpStatusCode.Unauthorized, type)
            path.endsWith("/me") -> ok("""{"id":"7d0c1f7e-1f7a-4c39-9d76-5d1c2b9a4e11","name":"${fixture.reader}","role":"reader"$limits}""")
            path.endsWith("/api/v2/display") -> ok("""{"id":"d1","name":"${fixture.display}","expiresAt":2000000000$limits}""")
            notePlan && path.endsWith("/intelligence/devices") ->
                ok(json.encodeToString(listOf(LinkedDevice("sample", false, "notes-chatgpt-lab", emptyList(), true, trialResult))))
            trialScreen != null && path.endsWith("/intelligence/devices") -> {
                val device = LinkedDevice("sample", trialResult == null, "chatgpt-lab",
                    if (trialResult == null) trialModels else emptyList(), trialResult?.status == "completed", trialResult)
                ok(json.encodeToString(listOf(device)))
            }
            trialScreen != null && path.endsWith("/intelligence/plan-trial") -> {
                val input = json.decodeFromString<TrialRequest>(request.body.toByteArray().decodeToString())
                require(input.device == "sample" && input.kind == "chatgpt-lab" && input.model == "b")
                val done = trialScreen == "plan-answer"
                val result = DemoResult(input.operation, if (done) "completed" else "pending",
                    if (done) "Mara left the key in Jory’s care by the river." else null, "Sample B", input.kind)
                trialResult = result
                ok(json.encodeToString(result))
            }
            companionFixture != null && path.contains("/intelligence/companion") -> {
                val operation = if (path.endsWith("/companion"))
                    json.decodeFromString<CompanionRequest>(request.body.toByteArray().decodeToString()).operation
                else path.substringAfter("/companion/").substringBefore('/')
                val done = companionFixture == "companion-result" && request.method.value == "GET"
                ok(json.encodeToString(CompanionHandoff(operation, if (tv) "TV" else "Reader", "428502",
                    if (done) "completed" else "waiting",
                    if (done) "Mara left the key in Jory’s care by the river." else null)))
            }
            trial && path.endsWith("/intelligence/devices") -> ok("[]")
            trial && path.endsWith("/intelligence/pairings") ->
                ok(json.encodeToString(LinkCode("SAMPLEONLY42", 2000000000L, "28 51 06")))
            path.endsWith("/intelligence/usage") -> ok(json.encodeToString(if (usageFixture != null) usageReceipts else intelligence.recent))
            usageFixture != null && path.contains("/intelligence/usage/") -> {
                val id = path.substringAfterLast('/')
                val known = usageReceipts.indexOfFirst { it.id == id }
                if (request.method.value == "PUT") {
                    val input = json.decodeFromString<ReceiptResolution>(request.body.toByteArray().decodeToString())
                    usageReceipts[known] = usageReceipts[known].copy(resolution = if (input.notCharged) "not_charged" else null)
                    intelligence = intelligence.copy(recent = usageReceipts.toList(), usage = usageSummary())
                    ok(json.encodeToString(usageReceipts[known]))
                } else ok(json.encodeToString(if (known >= 0) usageReceipts[known]
                    // Any study answer in this scene: a stand-in receipt the provider answered late.
                    else ModelReceipt(id, "explain", "Sample Router 2", "openrouter", "unknown", now - 30, provider = "openrouter",
                        charge = "unknown", inputTokens = 1210)))
            }
            usageFixture == "admin" && path.endsWith("/admin/intelligence/usage") -> ok(json.encodeToString(listOf(
                ReaderUsage("7d0c1f7e-1f7a-4c39-9d76-5d1c2b9a4e11", fixture.reader, usageSummary()),
                ReaderUsage("3b8e2a10-5c4d-4e6f-8a9b-0c1d2e3f4a5b", "Sam", UsageSummary(2, 9)))))
            path.endsWith("/intelligence") && id != null -> {
                val input = json.decodeFromString<BookPrivacy>(request.body.toByteArray().decodeToString())
                val update = input.copy(revision = input.revision + 1)
                privacy[id] = update
                ok(json.encodeToString(update))
            }
            path.endsWith("/intelligence") -> {
                if (request.method.value == "PATCH") {
                    val input = json.decodeFromString<IntelligenceChange>(request.body.toByteArray().decodeToString())
                    intelligence = intelligence.copy(revision = input.revision + 1, settings = input.settings)
                }
                val book = request.url.parameters["book"]?.let(privacy::get)
                ok(json.encodeToString(intelligence.copy(companionPractice = companionFixture != null, pairingAvailable = (trial || trialScreen != null) && !tv,
                    planTrialAvailable = trialScreen != null && !tv, bookRevision = book?.revision ?: 0, bookPrivate = book?.private ?: false,
                    highlightChoices = if (practice != null && !tv && request.url.parameters["book"] != null)
                        if (notePlan) listOf(TrialChoice(target.prefix + "a".repeat(43), "Sample A"), companion)
                        else listOf(companion) else emptyList(),
                    recent = if (tv) emptyList() else intelligence.recent)))
            }
            path.endsWith("/intelligence/prepare") -> {
                val input = json.decodeFromString<StudyRequest>(request.body.toByteArray().decodeToString())
                val op = requireNotNull(input.operationId)
                val choice = input.choice ?: intelligence.settings.selection(input.mode)
                val local = choice != "source"
                if (blockedStudy && local) return respond("""{"code":"provider_grant_required"}""", HttpStatusCode.Forbidden, type)
                planned[op] = input.copy(choice = choice)
                val sample = StudyFixture().reply(input.copy(choice = "source"))
                    .copy(preparing = true, session = null, questions = emptyList())
                if (practice != null && choice == companion.id) {
                    val source = if (notePlan) sampleSource else sample.sources.last()
                    val preview = StudyPage("explain", sample.upTo, sources = listOf(source), preparing = true)
                    return ok(json.encodeToString(PreparedStudy(op, "sample-$op", 2000000000L, "explain",
                        target.recipient, companion.label, target.destination, target.billing, sample.upTo, 1,
                        preview = preview, modelId = companion.id, supportsSaving = true)))
                }
                val model = if (choice == "local:gemma") "Gemma 3" else "Qwen 2.5"
                ok(json.encodeToString(PreparedStudy(op, "sample-$op", 2000000000L, input.mode,
                    if (local) "Ollama" else "WordPerch", model.takeIf { local }, if (local) "local" else "source",
                    "none", sample.upTo, if (local) input.excerptCount(sample) else 0, preview = sample.takeIf { local },
                    comparisonAllowed = local && input.compareTo == null && input.mode in setOf("explain", "recap"),
                    compareTo = input.compareTo,
                    supportsSaving = true, modelId = (if (choice == "local:gemma") choice else "local:qwen").takeIf { local })))
            }
            path.endsWith("/intelligence/save") -> ok(json.encodeToString(SavedParagraph("fixture")))
            // The fixture recap cites chapters 4 and 7; the reader's latest sitting began at chapter 4.
            recapScopes && path.endsWith("/recap-scopes") -> ok(json.encodeToString(wordperch.study.RecapScopes(7,
                wordperch.study.RecapBoundary(7, 7, "The Doorway"), wordperch.study.RecapBoundary(4, 7, "The Doorway"), listOf("Duncan", "Paul"))))
            path.endsWith("/intelligence/run") -> {
                val run = json.decodeFromString<StudyRun>(request.body.toByteArray().decodeToString())
                val input = checkNotNull(planned.remove(run.operationId))
                if (practice != null && input.choice == companion.id) {
                    if (practice.endsWith("-pending")) awaitCancellation()
                    if (practice == "highlight-plan-limit") {
                        trialResult = DemoResult(run.operationId, "limit", null, companion.label, "notes-chatgpt-lab")
                        return respond("""{"code":"intelligence_conflict"}""", HttpStatusCode.Conflict, type)
                    }
                    if (notePlan) return ok(json.encodeToString(StudyPage("explain", 7, sources = listOf(sampleSource),
                        blocks = listOf(StudyBlock("Meaning", listOf(0), "Mara left the key in Jory’s care by the river.", true)))))
                    if (practice == "highlight-declined")
                        return respond("""{"code":"intelligence_conflict"}""", HttpStatusCode.Conflict, type)
                    val sample = study.reply(input)
                    val point = sample.blocks.first { it.ai && it.kind == "Meaning" }
                    return ok(json.encodeToString(StudyPage("explain", sample.upTo, sources = listOf(sample.sources.last()),
                        blocks = listOf(point.copy(sources = listOf(0))))))
                }
                if (notePlan) return ok(json.encodeToString(StudyPage("explain", 7, sources = listOf(sampleSource),
                    blocks = listOf(StudyBlock("Evidence", listOf(0), sampleSource.quote)))))
                studied = input
                if (holdStudy && input.choice != "source") {
                    waiting.incrementAndGet()
                    try { awaitCancellation() } finally { waiting.decrementAndGet() }
                }
                if (uncheckedStudy != null && input.choice != "source") {
                    val sample = study.reply(input)
                    val failed = when (uncheckedStudy) {
                        // Malformed: an unknown component. The client refuses the frame outright.
                        "frame" -> sample.copy(blocks = listOf(StudyBlock("OpenUrl", listOf(0), UNCHECKED_TEXT, true)))
                        // Copied: the explanation repeats the passage nearly word for word.
                        "explain" -> sample.copy(blocks = sample.blocks.map {
                            if (it.ai && it.kind == "Meaning") it.copy(text = UNCHECKED_TEXT) else it })
                        // A link in a recap line.
                        "recap" -> sample.copy(blocks = sample.blocks.map {
                            if (it.ai && it.kind == "Recap") it.copy(text = "$UNCHECKED_LINK Duncan returns from the road.") else it })
                        // An answer that is not in the cited passage.
                        else -> sample.copy(questions = sample.questions.map {
                            if (it.ai) it.copy(options = listOf(UNCHECKED_ANSWER)) else it })
                    }
                    return ok(json.encodeToString(failed))
                }
                val page = if (shortQuiz && input.mode == "quiz")
                    study.reply(input.copy(count = 1)).copy(requested = input.count)
                    // A personal recap keeps its scope; one following a person left a line out as unsupported (#61).
                    else if (input.mode == "recap" && (input.from != null || input.person != null))
                        study.reply(input).copy(from = input.from, person = input.person, withheld = if (input.person != null) 1 else 0)
                    else study.reply(input)
                completed[run.operationId] = page
                ok(json.encodeToString(page))
            }
            path.endsWith("/intelligence/restore") -> {
                val ids = json.decodeFromString<StudyRun>(request.body.toByteArray().decodeToString())
                check(ids.preparationId == "sample-${ids.operationId}")
                ok(json.encodeToString(checkNotNull(completed[ids.operationId])))
            }
            path.contains("/intelligence/operations/") && path.endsWith("/cancel") -> {
                val op = path.removeSuffix("/cancel").substringAfterLast('/')
                planned.remove(op)
                ok(json.encodeToString(StudyOperation(op, "cancelled")))
            }
            path.endsWith("/study") -> {
                val input = json.decodeFromString<StudyRequest>(request.body.toByteArray().decodeToString())
                val page = study.reply(input)
                if (input.mode == "grade") completed.replaceAll { _, previous ->
                    if (previous.mode == "quiz" && previous.session == input.session) page else previous
                }
                ok(json.encodeToString(page))
            }
            path.endsWith("/notebook/review") -> {
                val grade = json.decodeFromString<CardGrade>(request.body.toByteArray().decodeToString())
                ok(json.encodeToString(review.after(grade.recalled, 100)))
            }
            path.endsWith("/highlights/export-link") -> ok(buildJsonObject { put("path", "api/v2/highlights/export?ticket=sample") })
            path.endsWith("/highlights") -> ok(highlights(request.url.parameters))
            path.endsWith("/notebook") -> ok(buildJsonObject { put("notes", notes()) })
            path.endsWith("/home") -> ok(home(tv, request.url.parameters["query"].orEmpty()))
            // Search has its own route: the best match on top, the rest below, from the same fixture books.
            path.endsWith("/search") -> ok(search(tv, request.url.parameters["query"].orEmpty()))
            longShelf && (path.endsWith("/api/v2/books") || path.endsWith("/api/v2/display/books")) -> ok(longShelfPage(request.url.parameters["cursor"]))
            // The kept comic's server can't give it (#125): it opens from the device or not at all.
            offlineFixture == "offline-comic" && ("/editions/" in path || path.endsWith("/prepare") || path.endsWith("/next-issue")) ->
                respond("""{"code":"library_unavailable"}""", HttpStatusCode.ServiceUnavailable, type)
            path.endsWith("/api/v2/books") || path.endsWith("/api/v2/display/books") -> ok(buildJsonObject {
                put("libraries", JsonArray(listOf(JsonPrimitive("Books"))))
                put("books", JsonArray(fixture.books.map {
                    buildJsonObject { put("id", it.id); put("title", it.title); put("library", "Books"); put("author", it.author); put("progressPercent", it.progress) }
                }))
                put("total", fixture.libraryCount)
                put("nextCursor", JsonNull)
            })
            path.endsWith("/cover") || path.contains("/display/covers/") -> when (coverLoader) {
                "missing" -> respond("""{"code":"not_found"}""", HttpStatusCode.NotFound, type)
                else -> {
                    if (coverLoader == "slow" && !coverGate.isCompleted) {
                        waiting.incrementAndGet()
                        try { coverGate.await() } finally { waiting.decrementAndGet() }
                    }
                    // A book only a scene's own series has (#136) has no cover here, and shows its typeset title.
                    (id?.takeIf { it.startsWith("long-") }?.removePrefix("long-")?.toIntOrNull()?.let(::longBook) ?: fixture.books.firstOrNull { it.id == id })?.let { respond(cover(it), HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "image/png")) }
                        ?: respond("""{"code":"not_found"}""", HttpStatusCode.NotFound, type)
                }
            }
            path.endsWith("/marks") -> ok("""{"finished":false,"hidden":false,"next":false}""")
            path.endsWith("/detail") -> ok(detail(id!!, tv))
            comic != null && path.endsWith("/prepare") ->
                ok("""{"editionId":"e$id","title":"${FixtureComic.title(comicKind)}","sourceSha256":"x","textVersion":"wp-comic-1","layout":"comic"}""")
            comic != null && path.endsWith("/pages") -> ok(FixtureComic.layout(comicKind))
            comic != null && Regex(".*/pages/[0-9]+").matches(path) -> respond(
                FixtureComic.page(comicKind, path.substringAfterLast('/').toInt(), request.url.parameters["width"]?.toIntOrNull() ?: 1080),
                HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "image/png"))
            comic != null && request.method == io.ktor.http.HttpMethod.Get && Regex(".*/books/[^/]+/notes").matches(path) -> ok("""{"notes":[]}""")
            comic != null && request.method == io.ktor.http.HttpMethod.Get && Regex(".*/books/[^/]+/bookmarks").matches(path) -> ok("""{"bookmarks":[]}""")
            comic != null && path.endsWith("/next-issue") -> ok(if (comicGap) FixtureComic.nextPastGap() else FixtureComic.next(comicKind))
            comic != null && path.endsWith("/progress") && request.method == io.ktor.http.HttpMethod.Get ->
                ok("""{"href":"comic-page-%04d","offset":0,"revision":1}""".format(comicStart))
            comic != null && path.endsWith("/open") -> ok(buildJsonObject {
                put("editionId", "e${current().id}"); put("title", FixtureComic.title(comicKind)); put("author", "WordPerch Fixtures")
                put("href", "comic-page-%04d".format(comicStart)); put("offset", 0); put("sections", JsonArray(emptyList())); put("text", ""); put("sha256", "s")
                put("revision", 1); put("layout", "comic")
            })
            path.endsWith("/prepare") && pdf != null -> ok("""{"editionId":"e$id","title":"${fixture.book(id!!).title}","sourceSha256":"x","textVersion":"wp-pdf-text-1","layout":"${if (pdf == "text") "pdf" else "pdf-scan"}"}""")
            pdf != null && path.endsWith("/pages") -> ok(FixturePdf.layout(pdf))
            pdf != null && Regex(".*/pages/[0-9]+/words").matches(path) -> ok(FixturePdf.words(pdf, path.substringBeforeLast('/').substringAfterLast('/').toInt()))
            pdf != null && request.method == io.ktor.http.HttpMethod.Get && Regex(".*/books/[^/]+/notes").matches(path) -> ok(FixturePdf.notes(pdf))
            pdf != null && request.method == io.ktor.http.HttpMethod.Get && Regex(".*/books/[^/]+/bookmarks").matches(path) -> ok(FixturePdf.bookmarks(pdf))
            pdf != null && Regex(".*/pages/[0-9]+").matches(path) -> respond(
                FixturePdf.page(pdf, path.substringAfterLast('/').toInt(), request.url.parameters["width"]?.toIntOrNull() ?: 1080),
                HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "image/png"))
            path.endsWith("/prepare") -> ok("""{"editionId":"e$id","title":"${fixture.book(id!!).title}","sourceSha256":"x","textVersion":"1"}""")
            path.endsWith("/ask") && askFixture == "hold" -> { waiting.incrementAndGet(); try { awaitCancellation() } finally { waiting.decrementAndGet() } }
            path.endsWith("/ask") && askFixture == "busy" -> respond("""{"code":"local_provider_busy"}""", HttpStatusCode.TooManyRequests, type)
            path.endsWith("/xray/person") && askFixture == "xray-hold" && request.method == io.ktor.http.HttpMethod.Post ->
                { waiting.incrementAndGet(); try { awaitCancellation() } finally { waiting.decrementAndGet() } }
            path.endsWith("/ask") && guideFixture == "model-next-ask" ->
                ok(json.encodeToString(wordperch.client.AskAnswer("Who has the key?", title = "The key",
                    because = "Mara left the old iron key with Jory.", written = true)))
            path.endsWith("/xray/person") -> {
                val offer = XrayOffer("Sample", "fixture-only")
                val person = wordperch.client.XrayPerson("Mara", "person", chapter, 1, chapter,
                    chapters = List(chapter) { if (it == chapter - 1) 1 else 0 },
                    moments = listOf(wordperch.client.XrayMoment(chapter, chapterText.first(), "c$chapter.xhtml", 0, chapterText.first().length)))
                if (request.method == io.ktor.http.HttpMethod.Get) {
                    check(request.url.parameters["describe"] == null)
                    ok(json.encodeToString(person.copy(offer = offer)))
                } else {
                    val input = json.decodeFromString<XrayDescription>(request.body.toByteArray().decodeToString())
                    check(input.name == person.name && input.offer == offer && input.operationId.isNotBlank())
                    ok(json.encodeToString(person.copy(about = wordperch.client.AskAnswer(
                        "Who is Mara?", title = "Mara", because = "Mara left her key with Jory.", written = true))))
                }
            }
            path.endsWith("/word") -> {
                val input = json.decodeFromString<wordperch.reader.WordRequest>(request.body.toByteArray().decodeToString())
                val selected = checkNotNull(input.location)
                check(input.operationId != null && input.sentence == null && input.word == "lantern")
                check(selected.edition == "e$id" && selected.href == "c$chapter.xhtml")
                check(chapterText.first().substring(selected.start, selected.end) == input.word)
                ok(buildJsonObject {
                    put("word", input.word)
                    if (input.define) {
                        put("partOfSpeech", "noun")
                        put("definition", "A light with a protective case.")
                        put("definedBy", "dictionary")
                    } else {
                        check(input.translateTo == "es")
                        put("translateTo", "es")
                        put("translation", "farol")
                        put("sentenceTranslation", "El farol colgaba sobre la puerta.")
                    }
                })
            }
            path.endsWith("/manifest") -> ok(buildJsonObject {
                put("editionId", "e${current().id}"); put("sourceSha256", "x"); put("textVersion", "1")
                put("blocks", JsonArray(chapterText.indices.map { i ->
                    buildJsonObject {
                        put("id", "k$i"); put("href", "c$chapter.xhtml"); put("spineIndex", chapter); put("start", i * 400)
                        put("end", i * 400 + chapterText[i].length); put("sha256", "s")
                    }
                }))
            })
            path.contains("/blocks/") -> {
                val i = path.substringAfterLast("/k").toInt()
                ok(buildJsonObject {
                    put("descriptor", buildJsonObject {
                        put("id", "k$i"); put("href", "c$chapter.xhtml"); put("spineIndex", chapter); put("start", i * 400)
                        put("end", i * 400 + chapterText[i].length); put("sha256", "s")
                    })
                    put("text", chapterText[i])
                })
            }
            path.endsWith("/progress") -> respond("", HttpStatusCode.NoContent)
            path.matches(Regex(".*/api/v2/books/[^/]+")) -> ok("""{"id":"$id","title":"${fixture.book(id!!).title}","library":"Books"}""")
            pluginUiFixture && path.endsWith("/actions") && path.contains("/plugin-views/") -> {
                val input = json.parseToJsonElement((request.body as io.ktor.http.content.TextContent).text).jsonObject
                val value = input["value"]?.jsonPrimitive?.content
                val on = input["on"]?.jsonPrimitive?.content == "true"
                when (input["action"]?.jsonPrimitive?.content) {
                    "summaries" -> helloSummaries = on
                    "depth" -> if (value != null) helloDepth = value
                    "study" -> helloStudy = on
                    "review" -> helloMarked = !helloMarked
                }
                val view = path.substringAfter("/plugin-views/").substringAfter('/').substringBefore('/')
                ok(json.parseToJsonElement(helloView(view)))
            }
            pluginUiFixture && path.endsWith("/plugin-views") -> {
                val view = when (request.url.parameters["slot"]) { "settings" -> "study-style"; "book_detail" -> "book-study"; "reader" -> "chapter-review"; else -> null }
                ok(json.parseToJsonElement("""{"views":[${view?.let(::helloView).orEmpty()}]}"""))
            }
            path.endsWith("/plugin-views") -> ok("""{"views":[]}""")
            path.endsWith("/open") && pdf != null -> ok(buildJsonObject {
                put("editionId", "e${current().id}"); put("title", current().title); put("author", current().author)
                put("href", "pdf-page-0001"); put("offset", 0); put("sections", JsonArray(emptyList())); put("text", ""); put("sha256", "s")
                put("layout", if (pdf == "text") "pdf" else "pdf-scan")
            })
            path.endsWith("/open") -> ok(buildJsonObject {
                put("editionId", "e${current().id}"); put("title", current().title); put("author", current().author)
                put("href", "c$chapter.xhtml"); put("offset", 0)
                put("sections", JsonArray((1..(current().chapters ?: 24)).map { n ->
                    buildJsonObject { put("href", "c$n.xhtml"); put("index", n); put("length", 30000) }
                }))
                put("text", chapterText.joinToString("\n")); put("sha256", "s")
            })
            // Settings → Reading apps (#129): one app in use, one revoked; a new password is made on request. All synthetic.
            path.endsWith("/api/v2/me/reading-apps") && request.method == io.ktor.http.HttpMethod.Post -> respond(
                """{"password":{"id":"r3","label":"Reading app","login":"wp-k7m2xq9fhd","createdAt":1765600000},"secret":"fv7kq-m3nhx-p2rtw-9cjdb-a4zse"}""",
                HttpStatusCode.Created, type)
            path.endsWith("/api/v2/me/reading-apps") -> ok(json.parseToJsonElement("""{"passwords":[
                {"id":"r1","label":"Kitchen tablet","login":"wp-p4rt8wz3nc","createdAt":1765000000,"lastUsedAt":${System.currentTimeMillis() / 1000 - 7200},
                 "downloads":3,"recent":[{"bookId":"b1","title":"The River Gate","downloadedAt":1765500000}]},
                {"id":"r2","label":"Old e-reader","login":"wp-h2c9vx7yqe","createdAt":1760000000,"lastUsedAt":1762000000,"revokedAt":1763000000,"downloads":1}]}"""))
            // Plugins from a signed registry (#95): one installed, one update asking for more, one new, one unsigned.
            pluginsFixture && path.endsWith("/api/v2/admin/plugins") -> ok(json.parseToJsonElement("""{"plugins":[
                {"id":"example.streaks","name":"Reading streaks","version":"1.2.0","description":"Counts the days in a row you read.","author":"Fixture Press",
                 "status":"ACTIVE","permissions":["storage"],"granted":["storage"]},
                {"id":"example.lookup","name":"Word lookup","version":"1.4.0","description":"Defines a word you select.","author":"Fixture Press",
                 "status":"ACTIVE","permissions":["text:read"],"granted":["text:read"]}]}"""))
            pluginsFixture && path.endsWith("/api/v2/admin/plugin-registries") -> ok(json.parseToJsonElement("""{"registries":[
                {"id":"reg1","label":"Community plugins","url":"https://plugins.example.test/index.json","keys":[{"id":"3f9a51c2d07e84b6","addedAt":1765000000}],"addedAt":1765000000}],
                "defaultKeys":0}"""))
            pluginsFixture && path.endsWith("/api/v2/admin/plugin-registries/reg1/listing") -> ok(json.parseToJsonElement("""{
                "registry":{"id":"reg1","label":"Community plugins","url":"https://plugins.example.test/index.json","keys":[{"id":"3f9a51c2d07e84b6","addedAt":1765000000}],"addedAt":1765000000},
                "name":"Community plugins","plugins":[
                {"id":"example.lookup","name":"Word lookup","version":"2.0.0","description":"Defines a word you select, now with examples.","publisher":"Fixture Press",
                 "permissions":["text:read","network:dictionary.example.test"],"newPermissions":["network:dictionary.example.test"],
                 "signedBy":"3f9a51c2d07e84b6","compatible":true,"installed":"1.4.0","action":"update"},
                {"id":"example.quiz","name":"Chapter quiz","version":"0.9.1","description":"Asks three questions when you finish a chapter.","publisher":"Margin Tools",
                 "permissions":["library:read","storage"],"signedBy":"3f9a51c2d07e84b6","compatible":true,"action":"install"},
                {"id":"example.streaks","name":"Reading streaks","version":"1.2.0","description":"Counts the days in a row you read.","publisher":"Fixture Press",
                 "permissions":["storage"],"signedBy":"3f9a51c2d07e84b6","compatible":true,"installed":"1.2.0","action":"installed"},
                {"id":"example.shelf","name":"Shelf sync","version":"3.0.0","description":"Mirrors your shelves elsewhere.","publisher":"Unknown Studio",
                 "permissions":["library:read","network:shelf.example.test"],"compatible":true,"action":"unavailable",
                 "problem":"Not signed by a key you trust for this registry."}]}"""))
            pluginsFixture && path.endsWith("/api/v2/me/plugins") -> ok(json.parseToJsonElement("""{"plugins":[
                {"id":"example.streaks","name":"Reading streaks","version":"1.2.0","description":"Counts the days in a row you read.","publisher":"Fixture Press","permissions":["storage"],"on":true},
                {"id":"example.lookup","name":"Word lookup","version":"1.4.0","description":"Defines a word you select.","publisher":"Fixture Press","permissions":["text:read"],"on":false}]}"""))
            // Settings → Automations (#108): an Obsidian export, a book club webhook that is retrying, and a paused Readwise push.
            path.endsWith("/api/v2/me/automations") && request.method == io.ktor.http.HttpMethod.Post -> respond(
                """{"automation":{"id":"a4","target":"webhook","label":"Book club","events":["book.finished"],"paused":false,"createdAt":1765600000,"url":"https://hooks.example/club"},
                    "secret":"whsec_Zq8rT1mXv4Kc0pLb7NwYe3HsJd6FgA9uCi2oRk5Q2xk"}""", HttpStatusCode.Created, type)
            path.endsWith("/api/v2/me/automations") -> ok(json.parseToJsonElement("""{"automations":[
                {"id":"a1","target":"markdown","label":"Obsidian vault","events":["highlight.created","note.created","book.finished"],"paused":false,"createdAt":1765000000,
                 "folder":"Reading","last":{"state":"delivered","at":${System.currentTimeMillis() / 1000 - 300}}},
                {"id":"a2","target":"webhook","label":"Book club","events":["book.finished"],"paused":false,"createdAt":1765100000,"url":"https://hooks.example/club",
                 "last":{"state":"retrying","at":${System.currentTimeMillis() / 1000 - 120},"detail":"The receiver answered 503. Trying again in 2 minutes."},"waiting":2},
                {"id":"a3","target":"readwise","label":"Readwise","events":["highlight.created","note.created"],"paused":true,"createdAt":1765200000,
                 "last":{"state":"delivered","at":${System.currentTimeMillis() / 1000 - 86_400 * 3}}}],
               "targets":[
                {"target":"markdown","label":"Markdown folder","events":["highlight.created","note.created","book.finished","chapter.completed","quiz.completed","book.added"]},
                {"target":"webhook","label":"Webhook","events":["highlight.created","note.created","book.finished","chapter.completed","quiz.completed","book.added"]},
                {"target":"readwise","label":"Readwise","events":["highlight.created","note.created"]}]}"""))
            Regex("/api/v2/me/automations/[^/]+/deliveries$").containsMatchIn(path) -> ok(json.parseToJsonElement("""{"deliveries":[
                {"event":"e3","kind":"book.finished","bookId":"b1","happenedAt":${System.currentTimeMillis() / 1000 - 600},"state":"pending","attempts":2,"detail":"The receiver answered 503."},
                {"event":"e2","kind":"book.finished","bookId":"b2","happenedAt":${System.currentTimeMillis() / 1000 - 86_400},"state":"delivered","attempts":1}]}"""))
            // Settings → API keys (#149): a notes key limited to one library, a library key, an expired one. All synthetic.
            path.endsWith("/api/v2/me/keys") && request.method == io.ktor.http.HttpMethod.Post -> respond(
                """{"key":{"id":"k4","label":"Script","hint":"Ld8s","scopes":["library:read"],"createdAt":1765600000,"expiresAt":1773376000},"secret":"wpk_Hc5vN2qXr8Lw0tKp4MbYz7JsDg1FaE9uRi3oTm6Ld8s"}""",
                HttpStatusCode.Created, type)
            path.endsWith("/api/v2/me/keys") -> ok(json.parseToJsonElement("""{"keys":[
                {"id":"k1","label":"Journal sync","hint":"Wx9z","scopes":["notes:read","notes:write"],"libraries":["1"],"createdAt":1765000000,"expiresAt":1830000000,
                 "lastUsedAt":${System.currentTimeMillis() / 1000 - 300},"uses":42,"recent":[
                  {"method":"POST","path":"/api/v2/books/b1/notes","status":201,"at":${System.currentTimeMillis() / 1000 - 300}},
                  {"method":"GET","path":"/api/v2/books/b1/notes","status":200,"at":${System.currentTimeMillis() / 1000 - 310}},
                  {"method":"GET","path":"/api/v2/books","status":403,"at":${System.currentTimeMillis() / 1000 - 86_400}}]},
                {"id":"k2","label":"Shelf report","hint":"Hn4c","scopes":["library:read","progress:read"],"createdAt":1765200000},
                {"id":"k3","label":"Old export","hint":"Tq1e","scopes":["notes:read"],"createdAt":1760000000,"expiresAt":1762000000,"expired":true,"lastUsedAt":1761900000,"uses":3}],
               "libraries":[{"id":"1","name":"Stories"},{"id":"2","name":"Archive"}]}"""))
            path.endsWith("/api/v2/admin/keys") && request.method == io.ktor.http.HttpMethod.Post -> respond(
                """{"key":{"id":"k10","label":"Script","hint":"Vn3x","scopes":["admin"],"createdAt":1765600000,"expiresAt":1773376000},"secret":"wpk_Rt6yB1nWq9Ks3vLc0PmXz4HdJf8GaE2uTi7oYk5Vn3x"}""",
                HttpStatusCode.Created, type)
            path.endsWith("/api/v2/admin/keys") -> ok(json.parseToJsonElement("""{"keys":[
                {"id":"k9","label":"Uptime monitor","hint":"Pq7r","scopes":["admin"],"createdAt":1765000000,"expiresAt":1830000000,"lastUsedAt":${System.currentTimeMillis() / 1000 - 60},"uses":1440,"recent":[
                  {"method":"GET","path":"/api/v2/admin/overview","status":200,"at":${System.currentTimeMillis() / 1000 - 60}},
                  {"method":"GET","path":"/api/v2/admin/jobs","status":200,"at":${System.currentTimeMillis() / 1000 - 120}},
                  {"method":"POST","path":"/api/v2/admin/setup","status":403,"at":${System.currentTimeMillis() / 1000 - 86_400}}]},
                {"id":"k8","label":"Nightly backup","hint":"Bk2m","scopes":["admin"],"createdAt":1764000000,"lastUsedAt":1765090000,"revokedAt":1765100000,"uses":30}]}"""))
            // Settings → AI agents (#109): one agent that may make changes, one read-only, one revoked. All synthetic.
            path.endsWith("/api/v2/me/agents") && request.method == io.ktor.http.HttpMethod.Post -> respond(
                """{"token":{"id":"g4","label":"AI agent","hint":"Q2xk","allowChanges":false,"createdAt":1765600000},"secret":"wpa_Zq8rT1mXv4Kc0pLb7NwYe3HsJd6FgA9uCi2oRk5Q2xk"}""",
                HttpStatusCode.Created, type)
            path.endsWith("/api/v2/me/agents") -> ok(json.parseToJsonElement("""{"tokens":[
                {"id":"g1","label":"Desk assistant","hint":"m3Vb","allowChanges":true,"createdAt":1765000000,"lastUsedAt":${System.currentTimeMillis() / 1000 - 600},
                 "changes":2,"recent":[
                  {"tool":"create_note","bookId":"b1","summary":"Added a note in The River Gate","at":${System.currentTimeMillis() / 1000 - 600}},
                  {"tool":"get_passage","bookId":"b1","summary":"Quoted 1800 characters from The River Gate","at":${System.currentTimeMillis() / 1000 - 900}},
                  {"tool":"add_bookmark","bookId":"b1","summary":"Added a bookmark in The River Gate","at":${System.currentTimeMillis() / 1000 - 86_400}}]},
                {"id":"g2","label":"Study helper","hint":"7pQe","allowChanges":false,"createdAt":1765200000},
                {"id":"g3","label":"Old laptop","hint":"Tz0a","allowChanges":false,"createdAt":1760000000,"lastUsedAt":1762000000,"revokedAt":1763000000}]}"""))
            Regex("/api/v2/me/agents/[^/]+$").containsMatchIn(path) && request.method == io.ktor.http.HttpMethod.Patch -> respond(
                """{"id":"g2","label":"Study helper","hint":"7pQe","allowChanges":true,"createdAt":1765200000}""", HttpStatusCode.OK, type)
            path.endsWith("/api/v2/devices") -> ok(json.parseToJsonElement("""[{"id":"d1","name":"Living room TV","expiresAt":2000000000}]"""))
            path.endsWith("/pairings") -> respond("""{"id":"p1","code":"Q5P7SQT3","proof":"x","expiresAt":2000000000}""", HttpStatusCode.Created, type)
            path.endsWith("/exchange") -> respond("""{"code":"display_pairing_pending"}""", HttpStatusCode.Conflict, type)
            request.method == io.ktor.http.HttpMethod.Post && Regex("/books/[^/]+/notes$").containsMatchIn(path) -> {
                val input = json.decodeFromString(wordperch.client.ReaderNoteInput.serializer(),
                    request.body.toByteArray().decodeToString())
                val noteId = input.id ?: java.util.UUID.randomUUID().toString()
                addedNotes += noteId
                ok(json.encodeToString(wordperch.client.ReaderNote.serializer(), wordperch.client.ReaderNote(noteId, id.orEmpty(),
                    input.href, input.start, input.end, input.quote, input.body, input.chapter, 1, 1)))
            }
            request.method == io.ktor.http.HttpMethod.Post && Regex("/books/[^/]+/note-drafts$").containsMatchIn(path) -> {
                draftGate?.await()
                val input = json.decodeFromString(wordperch.client.ReaderNoteInput.serializer(),
                    request.body.toByteArray().decodeToString())
                sentDrafts += input.body
                ok(json.encodeToString(wordperch.client.NoteDraft.serializer(), wordperch.client.NoteDraft(input.id ?: "d1", id.orEmpty(),
                    input.href, input.start, input.end, input.quote, input.body, input.chapter, null, 0)))
            }
            else -> respond("""{"code":"not_found"}""", HttpStatusCode.NotFound, type)
        }
    }

    private val drawn = HashMap<String, ByteArray>()

    /** The book's cover: a local image when there is one, otherwise a two-colour typeset stand-in. */
    fun cover(b: FixtureBook): ByteArray = drawn.getOrPut(b.id) {
        covers?.resolve("${b.id}.png")?.takeIf { it.isFile }?.readBytes() ?: run {
            val image = java.awt.image.BufferedImage(400, 600, java.awt.image.BufferedImage.TYPE_INT_RGB)
            val g = image.createGraphics()
            g.setRenderingHint(java.awt.RenderingHints.KEY_TEXT_ANTIALIASING, java.awt.RenderingHints.VALUE_TEXT_ANTIALIAS_ON)
            g.paint = java.awt.GradientPaint(0f, 0f, b.primary.awt(), 0f, 600f, b.secondary.awt())
            g.fillRect(0, 0, 400, 600)
            g.color = java.awt.Color(255, 255, 255, 230)
            g.font = java.awt.Font(java.awt.Font.SERIF, java.awt.Font.PLAIN, 40)
            g.drawString(b.title, 28, 520)
            g.dispose()
            java.io.ByteArrayOutputStream().also { javax.imageio.ImageIO.write(image, "png", it) }.toByteArray()
        }
    }

    private fun String.awt() = java.awt.Color(rgb(0), rgb(1), rgb(2))
    private fun String.rgb(i: Int) = removePrefix("#").substring(i * 2, i * 2 + 2).toInt(16)
}
