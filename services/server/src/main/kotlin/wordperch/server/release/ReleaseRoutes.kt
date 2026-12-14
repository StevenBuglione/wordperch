package wordperch.server.release

import io.ktor.http.ContentType
import io.ktor.server.application.call
import io.ktor.server.response.header
import io.ktor.server.response.respond
import io.ktor.server.response.respondText
import io.ktor.server.routing.Route
import io.ktor.server.routing.get
import java.util.Properties
import kotlinx.serialization.Serializable

/**
 * What this server runs (#45). A household release builds the server, web reader and apps from one commit with one
 * build number, so a client whose own build is lower knows a newer one is on its server. The number is already
 * public in the web reader this server serves, so it needs no sign-in. Build 0 is a development build.
 */
@Serializable data class ServerRelease(val version: String, val build: Int)

object ReleaseInfo {
    val current: ServerRelease by lazy {
        val properties = Properties()
        ReleaseInfo::class.java.getResourceAsStream("/wordperch/release.properties")?.use(properties::load)
        ServerRelease(properties.getProperty("version") ?: "dev", properties.getProperty("build")?.toIntOrNull() ?: 0)
    }

    /** Release Please's changelog as it was when this server was built, or null before the first release. */
    val changelog: String? by lazy {
        ReleaseInfo::class.java.getResourceAsStream("/wordperch/CHANGELOG.md")?.use { it.readBytes().decodeToString() }
    }
}

internal fun Route.releaseRoutes(release: ServerRelease = ReleaseInfo.current, changelog: String? = ReleaseInfo.changelog) {
    get("/api/v2/release") {
        call.response.header("Cache-Control", "no-cache")
        call.respond(release)
    }
    get("/release-notes") {
        call.response.header("Cache-Control", "no-cache")
        call.response.header("Content-Security-Policy", "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'")
        call.response.header("X-Content-Type-Options", "nosniff")
        call.respondText(ReleaseNotes.page(release, changelog), ContentType.Text.Html)
    }
}

/**
 * Release Please's changelog as a plain page. Only what Release Please writes is understood: headings, list items,
 * bold scopes, code and links. Everything is escaped first, and only https links are kept as links.
 */
object ReleaseNotes {
    fun page(release: ServerRelease, changelog: String?): String {
        val running = if (release.build > 0) "WordPerch ${label(release.version)}, build ${release.build}" else "WordPerch ${label(release.version)}, a development build"
        val body = changelog?.let(::render)?.takeIf { it.isNotBlank() }
            ?: "<p>No WordPerch release has been published yet. Changes appear here once the first one is.</p>"
        return """<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>WordPerch release notes</title>
<style>
body{font:16px/1.55 system-ui,-apple-system,"Segoe UI",sans-serif;max-width:44rem;margin:0 auto;padding:2rem 1.25rem 4rem;color:#1d1b18;background:#fbf8f3}
h1{font-size:1.6rem;margin:0 0 .25rem}h2{font-size:1.25rem;margin:2.2rem 0 .4rem;border-top:1px solid #e4ddd2;padding-top:1.4rem}
h3{font-size:1rem;margin:1.2rem 0 .3rem;color:#5d554a}ul{padding-left:1.2rem;margin:.3rem 0}li{margin:.2rem 0}
p.running{color:#5d554a;margin:0 0 1.5rem}a{color:#7a4b1d}code{font-size:.92em}
@media (prefers-color-scheme:dark){body{color:#eee7dc;background:#191714}h2{border-color:#3a352e}h3,p.running{color:#b9ae9f}a{color:#e0a96d}}
</style></head><body>
<h1>Release notes</h1>
<p class="running">This server runs ${escape(running)}.</p>
$body
</body></html>
"""
    }

    private fun label(version: String) = if (version.startsWith("0.")) "$version Beta" else version

    fun render(markdown: String): String = buildString {
        var list = false
        fun close() { if (list) { append("</ul>\n"); list = false } }
        for (raw in markdown.lineSequence()) {
            val line = raw.trimEnd()
            val heading = Regex("^(#{1,4}) +(.*)$").find(line)
            val item = Regex("^ {0,3}[*-] +(.*)$").find(line)
            when {
                heading != null -> {
                    close()
                    // The changelog's own title repeats the page's; its versions become the page's sections.
                    val level = heading.groupValues[1].length
                    if (level == 1) continue
                    val tag = if (level == 2) "h2" else "h3"
                    append("<$tag>").append(inline(heading.groupValues[2])).append("</$tag>\n")
                }
                item != null -> {
                    if (!list) { append("<ul>\n"); list = true }
                    append("<li>").append(inline(item.groupValues[1])).append("</li>\n")
                }
                line.isBlank() -> close()
                else -> { close(); append("<p>").append(inline(line.trim())).append("</p>\n") }
            }
        }
        close()
    }

    private fun inline(text: String): String {
        var html = escape(text)
        html = Regex("\\[([^\\]]+)]\\(([^)\\s]+)\\)").replace(html) { m ->
            val url = m.groupValues[2]
            if (url.startsWith("https://")) "<a href=\"$url\">${m.groupValues[1]}</a>" else m.groupValues[1]
        }
        html = Regex("\\*\\*([^*]+)\\*\\*").replace(html) { "<strong>${it.groupValues[1]}</strong>" }
        html = Regex("`([^`]+)`").replace(html) { "<code>${it.groupValues[1]}</code>" }
        return html
    }

    private fun escape(text: String) = text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;").replace("'", "&#39;")
}
