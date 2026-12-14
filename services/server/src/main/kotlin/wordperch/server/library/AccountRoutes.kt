package wordperch.server.library

import wordperch.server.keys.readerToken
import io.ktor.http.ContentDisposition
import io.ktor.http.ContentType
import io.ktor.http.Cookie
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.request.receiveChannel
import io.ktor.server.response.header
import io.ktor.utils.io.readRemaining
import kotlinx.io.readByteArray
import io.ktor.server.response.respond
import io.ktor.server.response.respondBytes
import io.ktor.server.routing.Route
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.patch
import io.ktor.server.routing.post
import io.ktor.server.routing.put
import wordperch.server.ServerContext
import wordperch.server.admin.owner
import wordperch.server.http.claimFormat
import wordperch.server.http.displayCookie
import wordperch.server.http.privateResponse
import wordperch.server.http.readerCookie
import wordperch.server.http.sourceOwner
import wordperch.server.http.sourceRequest
import wordperch.server.http.trustedMutation

/**
 * Settings that live on the server: notifications, Ask history, Your data and feedback to the admin.
 * Readers reach them with their session; a paired TV reaches the parts a TV shows for its reader.
 */
internal fun Route.accountRoutes(ctx: ServerContext) {
    val config = ctx.config
    fun active() = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
    // A reader's API key with the progress scope reads statistics here (#149); keys reach nothing else in this file.
    fun io.ktor.server.application.ApplicationCall.reader() = readerToken()
    fun io.ktor.server.application.ApplicationCall.display() =
        request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")

    // Alerts while WordPerch is closed: each device registers itself with its own keys. Readers only; a TV has no push.
    get("/api/v2/me/push/config") {
        call.privateResponse()
        call.respond(active().pushConfig(call.reader(), ctx.push))
    }
    put("/api/v2/me/push/{device}") {
        if (!call.trustedMutation(config)) return@put
        val device = call.parameters["device"].orEmpty()
        val input = call.sourceRequest<wordperch.server.push.PushDeviceInput>("invalid_push_device", 4_000) ?: return@put
        active().pushSave(call.reader(), device, input, ctx.push)
        call.respond(HttpStatusCode.NoContent)
    }
    delete("/api/v2/me/push/{device}") {
        if (!call.trustedMutation(config)) return@delete
        active().pushRemove(call.reader(), call.parameters["device"].orEmpty())
        call.respond(HttpStatusCode.NoContent)
    }
    post("/api/v2/me/push/{device}/test") {
        if (!call.trustedMutation(config)) return@post
        call.privateResponse()
        call.respond(wordperch.server.push.PushTestResult(active().pushTest(call.reader(), call.parameters["device"].orEmpty(), ctx.pushSender)))
    }

    for (display in listOf(false, true)) {
        val prefix = if (display) "/api/v2/display/me" else "/api/v2/me"
        fun io.ktor.server.application.ApplicationCall.token() = if (display) display() else reader()
        get("$prefix/preferences") {
            call.privateResponse()
            call.respond(active().preferences(call.token(), display))
        }
        put("$prefix/preferences") {
            if (!call.trustedMutation(config)) return@put
            val change = call.sourceRequest<ReaderPreferencesChange>("invalid_preferences", 8_000) ?: return@put
            call.privateResponse()
            call.respond(active().changePreferences(call.token(), change, display))
        }
        get("$prefix/data") {
            call.privateResponse()
            call.respond(active().readerData(call.token(), display))
        }
        get("$prefix/stats") {
            call.privateResponse()
            call.respond(active().readingStats(call.token(), call.request.queryParameters["zone"], display))
        }
        if (!display) {
            put("$prefix/stats/goals") {
                if (!call.trustedMutation(config)) return@put
                val change = call.sourceRequest<wordperch.reader.GoalsChange>("invalid_goals", 1_000) ?: return@put
                call.privateResponse()
                call.respond(active().setReadingGoals(call.token(), change))
            }
            post("$prefix/stats/finishes") {
                if (!call.trustedMutation(config)) return@post
                val change = call.sourceRequest<wordperch.reader.FinishChange>("invalid_finish", 1_000) ?: return@post
                call.privateResponse()
                call.respond(wordperch.reader.FinishDates(active().changeFinish(call.token(), change)))
            }
        }
        get("$prefix/fonts") {
            call.privateResponse()
            call.respond(active().fonts(call.token(), display))
        }
        get("$prefix/fonts/{id}") {
            val id = call.parameters["id"]?.takeIf { it.length in 8..64 } ?: throw ReaderFailure("font_not_found")
            val (bytes, sha) = active().fontData(call.token(), id, display)
            call.privateResponse()
            call.response.header(HttpHeaders.ETag, "\"$sha\"")
            val type = if (bytes.size >= 4 && bytes[0] == 'O'.code.toByte()) "otf" else "ttf"
            call.respondBytes(bytes, ContentType("font", type))
        }
        if (!display) {
            post("$prefix/fonts") {
                if (!call.trustedMutation(config)) return@post
                val limit = wordperch.reader.ReaderFonts.MAX_FILE_BYTES
                val length = call.request.headers[HttpHeaders.ContentLength]?.toLongOrNull()
                if (length != null && length > limit) throw ReaderFailure("font_too_large")
                val channel = call.receiveChannel()
                val bytes = channel.readRemaining(limit + 1).readByteArray()
                if (bytes.size > limit) throw ReaderFailure("font_too_large")
                val name = call.request.queryParameters["name"].orEmpty()
                call.privateResponse()
                call.respond(active().addFont(call.token(), name, bytes))
            }
            put("$prefix/fonts/{id}") {
                if (!call.trustedMutation(config)) return@put
                val id = call.parameters["id"]?.takeIf { it.length in 8..64 } ?: throw ReaderFailure("font_not_found")
                val change = call.sourceRequest<wordperch.reader.FontRename>("invalid_font_name", 1_000) ?: return@put
                call.privateResponse()
                call.respond(active().renameFont(call.token(), id, change))
            }
            delete("$prefix/fonts/{id}") {
                if (!call.trustedMutation(config)) return@delete
                val id = call.parameters["id"]?.takeIf { it.length in 8..64 } ?: throw ReaderFailure("font_not_found")
                active().removeFont(call.token(), id)
                call.respond(HttpStatusCode.NoContent)
            }
        }
        // Collections and smart shelves (#135): a TV reads them; only the reader's own devices change them.
        get("$prefix/shelves") {
            val book = call.request.queryParameters["book"]?.takeIf { it.length in 1..200 }
            call.privateResponse()
            call.respond(active().shelves(call.token(), display, book))
        }
        get("$prefix/shelves/{id}") {
            val id = call.parameters["id"]?.takeIf { it.length in 8..64 } ?: throw ReaderFailure("shelf_not_found")
            call.privateResponse()
            call.respond(active().shelf(call.token(), display, id))
        }
        if (!display) {
            post("$prefix/shelves") {
                if (!call.trustedMutation(config)) return@post
                val input = call.sourceRequest<wordperch.reader.ShelfInput>("invalid_shelf", 20_000) ?: return@post
                call.privateResponse()
                call.respond(active().createShelf(call.token(), input))
            }
            put("$prefix/shelves/order") {
                if (!call.trustedMutation(config)) return@put
                val order = call.sourceRequest<wordperch.reader.ShelfOrder>("invalid_shelf_order", 20_000) ?: return@put
                active().orderShelves(call.token(), order)
                call.respond(HttpStatusCode.NoContent)
            }
            post("$prefix/shelves/preview") {
                if (!call.trustedMutation(config)) return@post
                val rules = call.sourceRequest<wordperch.reader.ShelfRules>("invalid_shelf", 20_000) ?: return@post
                call.privateResponse()
                call.respond(active().previewShelf(call.token(), rules, call.request.queryParameters["wpm"]?.toIntOrNull()))
            }
            put("$prefix/shelves/{id}") {
                if (!call.trustedMutation(config)) return@put
                val id = call.parameters["id"]?.takeIf { it.length in 8..64 } ?: throw ReaderFailure("shelf_not_found")
                val input = call.sourceRequest<wordperch.reader.ShelfInput>("invalid_shelf", 20_000) ?: return@put
                call.privateResponse()
                call.respond(active().updateShelf(call.token(), id, input))
            }
            delete("$prefix/shelves/{id}") {
                if (!call.trustedMutation(config)) return@delete
                val id = call.parameters["id"]?.takeIf { it.length in 8..64 } ?: throw ReaderFailure("shelf_not_found")
                active().removeShelf(call.token(), id)
                call.respond(HttpStatusCode.NoContent)
            }
            post("$prefix/shelves/{id}/books") {
                if (!call.trustedMutation(config)) return@post
                val id = call.parameters["id"]?.takeIf { it.length in 8..64 } ?: throw ReaderFailure("shelf_not_found")
                val change = call.sourceRequest<wordperch.reader.ShelfBooksChange>("invalid_shelf", 200_000) ?: return@post
                call.privateResponse()
                call.respond(active().changeShelfBooks(call.token(), id, change))
            }
            put("$prefix/shelves/{id}/books/order") {
                if (!call.trustedMutation(config)) return@put
                val id = call.parameters["id"]?.takeIf { it.length in 8..64 } ?: throw ReaderFailure("shelf_not_found")
                val order = call.sourceRequest<wordperch.reader.ShelfOrder>("invalid_shelf_order", 1_100_000) ?: return@put
                active().orderShelfBooks(call.token(), id, order)
                call.respond(HttpStatusCode.NoContent)
            }
        }
        get("$prefix/books/{id}/marks") {
            val id = call.parameters["id"]?.takeIf { it.length in 1..64 } ?: throw ReaderFailure("book_not_found")
            call.privateResponse()
            call.respond(active().bookMarks(call.token(), id, display))
        }
        put("$prefix/books/{id}/marks") {
            if (!call.trustedMutation(config)) return@put
            val id = call.parameters["id"]?.takeIf { it.length in 1..64 } ?: throw ReaderFailure("book_not_found")
            val change = call.sourceRequest<BookMarksChange>("invalid_preferences", 1_000) ?: return@put
            call.privateResponse()
            call.respond(active().markBook(call.token(), id, change, display))
        }
        post("$prefix/books/{id}/start-over") {
            if (!call.trustedMutation(config)) return@post
            val id = call.parameters["id"]?.takeIf { it.length in 1..64 } ?: throw ReaderFailure("book_not_found")
            active().startOver(call.token(), id, display)
            call.respond(HttpStatusCode.NoContent)
        }
        // Reading lists are the reader's own in Kavita. A TV reads them; only the reader's own devices change them.
        get("$prefix/lists") {
            call.privateResponse()
            call.respond(active().readingLists(call.token(), call.request.queryParameters["book"]?.takeIf { it.length in 1..64 }, display))
        }
        get("$prefix/lists/{list}") {
            val list = providerIdParam(call.parameters["list"]) ?: throw ReaderFailure("list_not_found")
            call.privateResponse()
            call.respond(active().readingList(call.token(), list, display))
        }
        if (!display) {
            post("$prefix/books/{id}/lists") {
                if (!call.trustedMutation(config)) return@post
                val id = call.parameters["id"]?.takeIf { it.length in 1..64 } ?: throw ReaderFailure("book_not_found")
                val input = call.sourceRequest<ReadingListAdd>("invalid_list", 1_000) ?: return@post
                call.privateResponse()
                call.respond(active().addToReadingList(call.token(), id, input))
            }
            delete("$prefix/books/{id}/lists/{list}") {
                if (!call.trustedMutation(config)) return@delete
                val id = call.parameters["id"]?.takeIf { it.length in 1..64 } ?: throw ReaderFailure("book_not_found")
                val list = providerIdParam(call.parameters["list"]) ?: throw ReaderFailure("list_not_found")
                call.privateResponse()
                call.respond(active().removeFromReadingList(call.token(), id, list))
            }
        }
        put("$prefix/up-next") {
            if (!call.trustedMutation(config)) return@put
            val input = call.sourceRequest<UpNextOrder>("invalid_preferences", 8_000) ?: return@put
            active().reorderUpNext(call.token(), input.books, display)
            call.respond(HttpStatusCode.NoContent)
        }
        get("$prefix/inbox") {
            call.privateResponse()
            call.respond(active().inbox(call.token(), display))
        }
        post("$prefix/inbox/seen") {
            if (!call.trustedMutation(config)) return@post
            active().inboxSeen(call.token(), display)
            call.respond(HttpStatusCode.NoContent)
        }
        get("$prefix/ai-log") {
            call.privateResponse()
            call.respond(active().aiLog(call.token(), display))
        }
        post("$prefix/feedback") {
            if (!call.trustedMutation(config)) return@post
            val input = call.sourceRequest<FeedbackInput>("invalid_feedback", 16_000) ?: return@post
            call.privateResponse()
            call.respond(HttpStatusCode.Created, active().sendFeedback(call.token(), input, display))
        }
    }

    // Taking everything away, and removing it, are for the reader's own devices, never a shared TV.
    post("/api/v2/me/export-link") {
        if (!call.trustedMutation(config)) return@post
        // The choices are optional: an empty body exports everything, as before.
        val options = if ((call.request.headers[HttpHeaders.ContentLength]?.toLongOrNull() ?: 0L) > 0L)
            call.sourceRequest<ExportOptions>("invalid_export", 2_000) ?: return@post else ExportOptions()
        val ticket = active().exportTicket(call.reader(), options)
        call.privateResponse()
        call.respond(ExportLink("api/v2/me/export?ticket=$ticket"))
    }
    get("/api/v2/me/export") {
        val ticket = call.request.queryParameters["ticket"]?.takeIf { it.length == 43 }
        val file = if (ticket != null) active().exportByTicket(ticket) else active().exportData(call.reader())
        call.privateResponse()
        call.response.header(HttpHeaders.ContentDisposition,
            ContentDisposition.Attachment.withParameter(ContentDisposition.Parameters.FileName, file.name).toString())
        call.respondBytes(file.bytes, if (file.zip) ContentType.Application.Zip else ContentType.Application.Json)
    }
    post("/api/v2/me/import") {
        if (!call.trustedMutation(config)) return@post
        val length = call.request.headers[HttpHeaders.ContentLength]?.toLongOrNull()
        if (length != null && length > 32L shl 20) throw ReaderFailure("invalid_archive")
        val channel = call.receiveChannel()
        val bytes = channel.readRemaining(32L shl 20).readByteArray()
        if (!channel.isClosedForRead) throw ReaderFailure("invalid_archive")
        call.privateResponse()
        call.respond(active().importArchive(call.reader(), bytes))
    }
    delete("/api/v2/me/books/{id}") {
        if (!call.trustedMutation(config)) return@delete
        val id = call.parameters["id"]?.takeIf { it.length in 1..64 } ?: throw ReaderFailure("book_not_found")
        active().forgetBook(call.reader(), id)
        call.respond(HttpStatusCode.NoContent)
    }
    delete("/api/v2/me/ask-history") {
        if (!call.trustedMutation(config)) return@delete
        active().clearAskHistory(call.reader())
        call.respond(HttpStatusCode.NoContent)
    }
    delete("/api/v2/me") {
        if (!call.trustedMutation(config)) return@delete
        active().deleteProfile(call.reader())
        val origin = call.request.headers[HttpHeaders.Origin].orEmpty()
        call.response.cookies.append(Cookie(readerCookie, "", httpOnly = true, secure = origin.startsWith("https:"),
            maxAge = 0, expires = io.ktor.util.date.GMTDate(0), path = config.base.ifEmpty { "/" },
            extensions = mapOf("SameSite" to "Strict")))
        call.respond(HttpStatusCode.NoContent)
    }

    // The admin reads what readers sent.
    get("/api/v2/admin/feedback") {
        call.owner(ctx) ?: return@get
        call.privateResponse()
        call.respond(active().feedback())
    }
    patch("/api/v2/admin/feedback/{id}") {
        call.sourceOwner(ctx.store, config) ?: return@patch
        val id = call.parameters["id"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("feedback_not_found")
        val change = call.sourceRequest<FeedbackChange>("invalid_feedback") ?: return@patch
        active().markFeedback(id, change.state)
        call.respond(HttpStatusCode.NoContent)
    }
    post("/api/v2/admin/feedback/{id}/reply") {
        call.sourceOwner(ctx.store, config) ?: return@post
        val id = call.parameters["id"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("feedback_not_found")
        val reply = call.sourceRequest<FeedbackReply>("invalid_feedback") ?: return@post
        active().replyFeedback(id, reply.body, reply.upToChapter)
        call.respond(HttpStatusCode.NoContent)
    }
}
