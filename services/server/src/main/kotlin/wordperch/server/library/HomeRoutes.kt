package wordperch.server.library

import wordperch.server.ServerContext
import wordperch.server.admin.owner
import wordperch.server.http.privateResponse
import wordperch.server.http.sourceOwner
import wordperch.server.http.sourceRequest
import io.ktor.server.application.call
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import io.ktor.server.routing.put
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale

/** A theme in the owner's list: its usual window, whether it shows today, and whether they turned it off. */
@Serializable internal data class AdminHomeTheme(val id: String, val title: String, val window: String, val showing: Boolean, val off: Boolean)

/** A date the owner added. */
@Serializable internal data class AdminHomeDate(
    val id: String, val title: String, val starts: String, val ends: String, val words: List<String>, val off: Boolean,
)

/** One row of an edition as the owner previews it: a few of its books by title, and how many it offers. */
@Serializable internal data class AdminHomeRow(
    val theme: String, val title: String, val why: String, val accent: String, val books: Int, val sample: List<String>,
    val lead: Boolean, val pinned: Boolean,
)

/** An edition as the owner previews it. [source] is `rules` or `model`. */
@Serializable internal data class AdminHomeEdition(val day: String, val source: String, val rows: List<AdminHomeRow>)

/** The owner's Home controls (#99) with today's and tomorrow's editions. */
@Serializable internal data class AdminHome(
    /** Whether the household's pinned model writes titles and tags; [aiAvailable] whether the server has one. */
    val ai: Boolean, val aiAvailable: Boolean,
    /** The day of the edition Home keeps showing, when the owner froze it. */
    val frozen: String? = null,
    val pinned: String? = null,
    val themes: List<AdminHomeTheme>, val dates: List<AdminHomeDate>,
    val today: AdminHomeEdition, val tomorrow: AdminHomeEdition,
)

/** One change to the controls. [pin] names a theme or date to pin, or "" to unpin. */
@Serializable internal data class AdminHomeChange(
    val ai: Boolean? = null, val frozen: Boolean? = null, val pin: String? = null,
    val turnOff: String? = null, val turnOn: String? = null,
)

@Serializable internal data class AdminHomeDateInput(val title: String, val starts: String, val ends: String, val words: List<String>)

private fun said(day: LocalDate) = day.format(DateTimeFormatter.ofPattern("MMM d", Locale.US))

internal fun HomeEditions.admin(available: Boolean, books: Map<String, String>): AdminHome {
    val s = settings()
    val today = today()
    fun view(e: Edition) = AdminHomeEdition(e.day, e.source, e.rows.map { r ->
        AdminHomeRow(r.theme, r.title, r.why, r.accent, r.books.size, r.books.take(5).mapNotNull(books::get), r.lead, r.pinned)
    })
    return AdminHome(
        ai = s.ai && available, aiAvailable = available, frozen = s.frozen, pinned = s.pinned,
        themes = HomeCalendar.themes.map { t ->
            val w = HomeCalendar.window(t, today) ?: HomeCalendar.upcoming(t, today)
            AdminHomeTheme(t.id, t.title, "${said(w.from)} – ${said(w.to)}", w.covers(today), t.id in s.off)
        },
        dates = dates().map { AdminHomeDate(it.id, it.title, it.starts.toString(), it.ends.toString(), it.words, it.id in s.off) },
        today = view(forDay(today)), tomorrow = view(if (s.frozen != null) forDay(today) else preview(today.plusDays(1))),
    )
}

private fun HomeEditions.known(id: String) = HomeCalendar.themes.any { it.id == id } || dates().any { it.id == id }

/** The owner's Home controls (#99): the household model, themes and dates, a pinned row, freezing, and previews. */
internal fun Route.homeRoutes(ctx: ServerContext) {
    val store = ctx.store
    suspend fun view(library: Library) = withContext(Dispatchers.IO) {
        library.homeEditions.admin(library.homeModel != null, library.homeTitles())
    }
    get("/api/v2/admin/home") {
        call.owner(ctx) ?: return@get
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        call.privateResponse()
        call.respond(view(library))
    }
    put("/api/v2/admin/home") {
        call.sourceOwner(store, ctx.config) ?: return@put
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        val change = call.sourceRequest<AdminHomeChange>("invalid_home_change") ?: return@put
        val editions = library.homeEditions
        withContext(Dispatchers.IO) {
            var s = editions.settings()
            change.turnOff?.let { if (!editions.known(it)) throw ReaderFailure("invalid_home_change"); s = s.copy(off = s.off + it, pinned = s.pinned.takeIf { p -> p != it }) }
            change.turnOn?.let { s = s.copy(off = s.off - it) }
            change.pin?.let { if (it.isNotEmpty() && !editions.known(it)) throw ReaderFailure("invalid_home_change"); s = s.copy(pinned = it.ifEmpty { null }, off = s.off - it) }
            change.ai?.let { if (it && library.homeModel == null) throw ReaderFailure("invalid_home_change"); s = s.copy(ai = it) }
            // Freezing keeps today's edition; unfreezing lets Home change again from today.
            change.frozen?.let { s = s.copy(frozen = if (it) editions.forDay(editions.today()).day else null) }
            editions.saveSettings(s)
            // A change to what shows takes effect today rather than at midnight; the model's titles come with the next run.
            if (change.turnOff != null || change.turnOn != null || change.pin != null || change.frozen == false) editions.forget()
            if (change.ai == true) editions.soon()
        }
        call.privateResponse()
        call.respond(view(library))
    }
    post("/api/v2/admin/home/dates") {
        call.sourceOwner(store, ctx.config) ?: return@post
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        val input = call.sourceRequest<AdminHomeDateInput>("invalid_home_date") ?: return@post
        val starts = runCatching { LocalDate.parse(input.starts) }.getOrNull() ?: throw ReaderFailure("invalid_home_date")
        val ends = runCatching { LocalDate.parse(input.ends) }.getOrNull() ?: throw ReaderFailure("invalid_home_date")
        withContext(Dispatchers.IO) { library.homeEditions.addDate(input.title, starts, ends, input.words) }
        call.privateResponse()
        call.respond(view(library))
    }
    delete("/api/v2/admin/home/dates/{id}") {
        call.sourceOwner(store, ctx.config) ?: return@delete
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"]?.takeIf { it.matches(Regex("date-[0-9a-f]{8}")) } ?: throw ReaderFailure("home_date_not_found")
        withContext(Dispatchers.IO) { library.homeEditions.removeDate(id) }
        call.privateResponse()
        call.respond(view(library))
    }
}
