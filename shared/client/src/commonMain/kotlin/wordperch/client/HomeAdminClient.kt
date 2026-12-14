package wordperch.client

import io.ktor.client.request.get
import io.ktor.http.HttpMethod
import kotlinx.serialization.Serializable

/*
 * The owner's Home controls (#99): the household model, the calendar's themes and the owner's own dates, a pinned row,
 * freezing the layout, and today's and tomorrow's editions to preview.
 */

/** A calendar theme: its current or next [window] ("Oct 1 – Oct 31"), whether it shows today, and whether it's off. */
@Serializable data class AdminHomeTheme(val id: String, val title: String, val window: String, val showing: Boolean, val off: Boolean)

/** A date of the owner's, such as a book club meeting; [starts] and [ends] are ISO dates. */
@Serializable data class AdminHomeDate(
    val id: String, val title: String, val starts: String, val ends: String, val words: List<String>, val off: Boolean,
)

/** One row of an edition: how many books it offers the household, and the first few by title. */
@Serializable data class AdminHomeRow(
    val theme: String, val title: String, val why: String, val accent: String, val books: Int, val sample: List<String>,
    val lead: Boolean, val pinned: Boolean,
)

/** An edition: its [day], and whether the [source] is the plain `rules` or the household `model`. */
@Serializable data class AdminHomeEdition(val day: String, val source: String, val rows: List<AdminHomeRow>)

@Serializable data class AdminHome(
    val ai: Boolean, val aiAvailable: Boolean, val frozen: String? = null, val pinned: String? = null,
    val themes: List<AdminHomeTheme>, val dates: List<AdminHomeDate>, val today: AdminHomeEdition, val tomorrow: AdminHomeEdition,
)

/** One change; [pin] names a theme or date to pin, or "" to unpin. */
@Serializable data class AdminHomeChange(
    val ai: Boolean? = null, val frozen: Boolean? = null, val pin: String? = null, val turnOff: String? = null, val turnOn: String? = null,
)

@Serializable data class AdminHomeDateInput(val title: String, val starts: String, val ends: String, val words: List<String>)

suspend fun WordPerchClient.adminHome(): AdminHome = http.get("api/v2/admin/home").expect()

suspend fun WordPerchClient.changeAdminHome(change: AdminHomeChange): AdminHome =
    change(HttpMethod.Put, "api/v2/admin/home") { json(change) }.expect()

suspend fun WordPerchClient.addAdminHomeDate(date: AdminHomeDateInput): AdminHome =
    change(HttpMethod.Post, "api/v2/admin/home/dates") { json(date) }.expect()

suspend fun WordPerchClient.removeAdminHomeDate(id: String): AdminHome =
    change(HttpMethod.Delete, "api/v2/admin/home/dates/$id").expect()
