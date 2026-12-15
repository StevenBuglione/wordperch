package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

private val providers = listOf("ChatGPT", "Claude", "Antigravity", "OpenRouter", "GitHub Copilot")
private val methods = listOf("Sign-in with ChatGPT","Claude account","Google account","Provider authorization","Device code")
private val readerLinks = listOf("Kobo", "KOReader", "Hardcover", "StoryGraph", "Readwise")

@Composable
internal fun AccountTools(c: Conversation, p: Place) {
    val j = c.journey
    val chosen = j.provider
    val name = providers[chosen]
    val tv = wp.isTv
    when (p) {
        WELCOME -> Shell(c, "Welcome", "Make a little time for reading.", "Start with a sample or bring your own library.",
            lead = { BookRow(c, listOf(0,3,2)) }) {
            Action(WpIcons.bookOpen, "Explore sample books", true) { c.visit(HOME) }
            c.to(SOURCES,"Kavita, local folders and imports", WpIcons.library, label = "Connect a library")
            c.to(FAMILY,"Continue on another display", WpIcons.tv)
            c.to(FIX, "Connection help", WpIcons.info)
        }
        SETTINGS -> Shell(c,"Settings", j.profileName,
            if (j.isAdmin) "Administrator" else "Reader", WpIcons.userRound) {
            c.to(ACCOUNTS,"Models and connected services", WpIcons.sparkles, true)
            c.to(PERSONALIZE, "Collections and recommendations", WpIcons.layoutGrid)
            if (j.isAdmin) c.to(ADMIN, "Server, access and activity", WpIcons.shieldCheck, label = "Admin")
            c.to(FAMILY,icon = WpIcons.users)
            c.to(SOURCES,icon = WpIcons.library)
            c.to(SYNC,icon = WpIcons.download)
            c.to(ACCESS,icon = WpIcons.accessibility)
            c.to(PLUGINS,icon = WpIcons.puzzle)
            c.to(YEAR,icon = WpIcons.star)
        }
        ADMIN -> AdminPreview(c)
        ALERTS -> Shell(c,"Alerts","While you were away", "Recent updates for " + j.profileName, WpIcons.bell) {
            c.to(END, "The River Gate · Chapter 7", WpIcons.history, true, "Your recap is ready")
            c.to(DUE, "From your notebook", WpIcons.notebookPen, label = "A card is due")
            if (j.unread > 0) Action(WpIcons.check,"Mark all read") { j.unread = 0 }
            else Prose("All caught up")
        }
        ACCOUNTS -> Shell(c,"Intelligence","Your AI accounts","Connection examples only. Model and task availability depend on the account.",WpIcons.plug) {
            providers.forEachIndexed { index, service ->
                val linked = index in j.linked
                val pending = index == j.pendingProvider
                Item(service, if (pending) "Removal pending" else if (linked) "Connected in preview" else if (tv) "Continue on phone" else methods[index],
                    if (linked) WpIcons.circleCheck else WpIcons.plus, index == 0) {
                    j.provider = index
                    c.visit(if (linked || pending) REVOKE else CONNECT)
                }
            }
            c.to(MODELS,"Default and book preferences", WpIcons.settings)
            c.to(APPROVAL,"Review the request on your phone", WpIcons.smartphone)
        }
        CONNECT -> Shell(c, "AI accounts", name, "Preview only. No sign-in page opens and no credentials are collected.", WpIcons.lock) {
            Section("How it would connect")
            Prose(methods[chosen])
            Prose(if (chosen == 3) "Check the spending limit and provider access before using a key."
                else "Your provider handles sign-in. Signing in alone never shares a book.")
            Section("Review access")
            Prose("Use for this reader only. Each request shows the selected material. Sign out here to stop access.")
            Action(WpIcons.shieldCheck, "Preview connection", true) {
                if (chosen !in j.linked) j.linked.add(chosen)
                c.visit(ACCOUNTS)
            }
            Action(WpIcons.x,"Cancel") { c.back() }
        }
        REVOKE -> Shell(c, "AI accounts", name, "Your saved notes and books stay with you.", WpIcons.shieldCheck) {
            if (j.pendingProvider != chosen) {
                Prose("Stop using this account in WordPerch and request removal at the provider.")
                Action(WpIcons.x, "Disconnect", true) { j.linked.remove(chosen); j.pendingProvider = chosen }
                Action(WpIcons.chevronLeft,"Cancel") { c.back() }
            } else {
                Section("Provider confirmation pending")
                Prose("Access is turned off here. We couldn’t confirm removal with the provider.")
                Action(WpIcons.refreshCw, "Retry in preview", true) { j.linked.remove(chosen); j.pendingProvider = -1; c.visit(ACCOUNTS) }
            }
        }
        APPROVAL -> Shell(c, "One request", if (j.enabled("Approved")) "Approved in preview" else "Allow this once?",
            "Living Room TV   ·   " + name + "   ·   Sample only", WpIcons.shieldCheck) {
            Quote("Chapter 7 · Selected text", PASSAGE)
            Prose("One explanation. No personal notes or other chapters included.")
            if (!j.enabled("Approved")) {
                Action(WpIcons.check,"Allow once", true) { j.toggle("Approved") }
                Action(WpIcons.x,"Decline") { c.back() }
            } else Action(WpIcons.check,"Done",true) { c.back() }
        }
        FAMILY -> Shell(c, "Household", "Who’s reading?", "Reading activity, drafts and permissions are separate.", WpIcons.users) {
            j.options("reader",listOf("Alex · Administrator", "Robin · Reader"))
            Section("Displays")
            j.switch("Living room TV","Review before sharing a session")
            c.to(APPROVAL,"Approve one action", WpIcons.smartphone)
            c.to(LOAN,"Books shared with you", WpIcons.share)
        }
        SOURCES -> Shell(c, "Libraries", "Your collections", "Choose which library takes priority when a title appears twice.", WpIcons.libraryBig) {
            j.options("libraryOrder",listOf("Kavita · 6 books", "Local folder · 2 books"))
            c.to(INBOX,"Files, watched folders and transfers", WpIcons.plus)
            c.to(MATCH,"One possible match", WpIcons.library)
            c.to(FIX,"Library unavailable", WpIcons.serverOff)
        }
        INBOX -> Shell(c, "Import inbox", "One book to review", "Sample import · No files will be changed.",
            lead = { Jacket(2, if (small) 98 else 154) }) {
            val types = listOf("Watched folder","Upload","Transfer from another reader")
            Item("Source", types[j.pick("ingest")], WpIcons.download,true) { j.cycle("ingest",3) }
            Quote("Orchard · EPUB","Ada Wren")
            c.to(CORRECT,"Check title and author",WpIcons.penLine)
            c.to(MATCH,"Review possible duplicates", WpIcons.library)
            j.switch("Added to library")
        }
        CORRECT -> Shell(c,"Suggested changes","Check the source", "Review the sample before changing any metadata.", WpIcons.penLine) {
            Quote("Current title", "Orchard_final")
            Quote("From the title page", "Orchard · Ada Wren")
            j.switch("Use title", first = true)
            j.switch("Use author")
            j.switch("Include suggested description")
            Action(if (j.enabled("Metadata")) WpIcons.rotateCcw else WpIcons.check,if (j.enabled("Metadata")) "Undo" else "Apply selected") { j.toggle("Metadata") }
        }
        SYNC -> Shell(c, "Sync & offline", "Take it with you", "Keep a local copy and choose which services receive your reading activity.", WpIcons.download) {
            j.switch("Keep offline",BOOK, true)
            j.switch("Sync notes and position","Home library")
            Section("Connected services")
            readerLinks.forEach { j.switch(it) }
            c.to(SEND, "Share a copy", WpIcons.smartphone)
            c.to(MOVE, "Resolve a changed edition", WpIcons.mapPin)
        }
        SEND -> Shell(c, "Send a book", j.title, "Choose where a copy would go. This preview never sends files.", lead = { Jacket(j.book,120) }) {
            j.options("recipient", listOf("Kindle by email","Kobo","Reading tablet"))
            Action(WpIcons.eye, "Review transfer") { j.toggle("Transfer") }
            if (j.enabled("Transfer")) Prose("One book · No notes, highlights or private reading history.")
        }
        PLUGINS -> Shell(c,"Extensions","Reading services","Choose which extensions appear in this example.", WpIcons.puzzle) {
            j.switch("Narration","Voices for Listen",true)
            j.switch("Music","Soundtracks for each chapter")
            j.switch("Dictionary","Local word lookup")
            j.switch("Practice","Extra question formats")
            c.to(SOUND,icon = WpIcons.headphones)
            c.to(SOURCES,icon = WpIcons.library)
        }
        ACCESS -> Shell(c,"Accessibility","Reading comfort","Language and accessibility options for review.",WpIcons.accessibility) {
            val languages = listOf("English","Español","العربية")
            Item("Language sample", languages[j.pick("locale")], WpIcons.wholeWord,true) { j.cycle("locale",3) }
            Section(listOf("Continue reading","Continuar leyendo","متابعة القراءة")[j.pick("locale")])
            j.switch("Larger type","Reader text")
            j.switch("Reduce motion","Use the matching Playground switch to preview")
            j.switch("Image descriptions")
            c.to(DISPLAY,icon = WpIcons.type)
        }
        FIX -> Shell(c,"Connection help","Library unavailable","Your downloaded books are still here. Reading progress is kept on this device.",WpIcons.serverOff) {
            Action(WpIcons.refreshCw,"Retry",true) { c.visit(SOURCES) }
            Action(WpIcons.bookOpen,"Open downloaded book") { c.visit(PAGE) }
            c.to(SYNC,"Review offline copies", WpIcons.download)
            c.to(WELCOME,icon = WpIcons.settings)
        }
        else -> error("Unknown settings example")
    }
}
