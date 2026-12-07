package wordperch.server

import io.ktor.http.ContentType
import io.ktor.http.Cookie
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.serialization.kotlinx.json.json
import io.ktor.server.application.Application
import io.ktor.server.application.ApplicationCall
import io.ktor.server.application.call
import io.ktor.server.application.install
import io.ktor.server.engine.embeddedServer
import io.ktor.server.http.content.staticFiles
import io.ktor.server.netty.Netty
import io.ktor.server.plugins.contentnegotiation.ContentNegotiation
import io.ktor.server.plugins.statuspages.StatusPages
import io.ktor.server.request.contentType
import io.ktor.server.request.receiveChannel
import io.ktor.server.response.header
import io.ktor.server.response.respond
import io.ktor.server.response.respondRedirect
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import io.ktor.server.routing.route
import io.ktor.server.routing.routing
import io.ktor.utils.io.readBuffer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.io.readByteArray
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.net.URI
import java.nio.file.Files
import java.nio.file.Path
import java.sql.SQLException
import kotlin.io.path.Path
import kotlin.system.exitProcess

private val claimFormat = Regex("[A-Za-z0-9_-]{43}")
private const val cookieName = "wordperch-owner"

internal data class WebConfig(val origins: Set<String>, val base: String, val web: Path) {
    init {
        require(origins.isNotEmpty())
        require(base.isEmpty() || base.matches(Regex("(/[A-Za-z0-9_-]+)+"))) { "Invalid WORDPERCH_BASE_PATH." }
        for (origin in origins) {
            val uri = URI(origin)
            require(uri.host != null && uri.userInfo == null && uri.rawPath.isEmpty() &&
                uri.rawFragment == null && uri.rawQuery == null &&
                (uri.scheme == "https" || uri.scheme == "http" && uri.host in setOf("localhost", "127.0.0.1", "[::1]"))) {
                "Configure an HTTPS origin without a path, or a loopback HTTP origin."
            }
        }
    }
}

fun main(args: Array<String>) {
    try {
        run(args)
    } catch (error: Exception) {
        System.err.println("WordPerch could not start or run the command: ${error.message}")
        exitProcess(1)
    }
}

private fun run(args: Array<String>) {
    val env = System.getenv()
    val state = Path(env["WORDPERCH_STATE_DIR"] ?: "data/state").toAbsolutePath().normalize()
    val assets = Path(env["WORDPERCH_ASSETS_DIR"] ?: "data/assets").toAbsolutePath().normalize()
    val store = Store(state, assets)
    if (args.isNotEmpty()) {
        when (args.toList()) {
            listOf("admin", "claim") -> println(store.issue(recovery = false))
            listOf("admin", "recover") -> println(store.issue(recovery = true))
            else -> error("Usage: wordperch [admin claim|admin recover]")
        }
        return
    }

    val externalOrigin = env["WORDPERCH_PUBLIC_ORIGIN"].orEmpty().trim().removeSuffix("/")
    val localPort = (env["WORDPERCH_LOCAL_PORT"] ?: "8785").toInt()
    val origins = setOf("http://127.0.0.1:$localPort", "http://localhost:$localPort") + listOfNotNull(externalOrigin.ifEmpty { null })
    val config = WebConfig(origins, env["WORDPERCH_BASE_PATH"].orEmpty(), Path(env["WORDPERCH_WEB_DIR"] ?: "dist").toAbsolutePath())
    require(Files.isRegularFile(config.web.resolve("server.html"))) { "Build the web setup page and set WORDPERCH_WEB_DIR." }
    val port = (env["WORDPERCH_PORT"] ?: "8785").toInt()
    embeddedServer(Netty, host = env["WORDPERCH_BIND_ADDRESS"] ?: "127.0.0.1", port = port) {
        wordperch(store, config)
    }.start(wait = true)
}

internal fun Application.wordperch(store: Store, config: WebConfig) {
    install(ContentNegotiation) { json() }
    install(StatusPages) {
        exception<SQLException> { call, _ ->
            call.error(HttpStatusCode.ServiceUnavailable, "storage_unavailable")
        }
    }
    routing {
        get("/health/live") { call.respond(Health("ok")) }
        get("/health/ready") {
            if (withContext(Dispatchers.IO) { store.healthy() }) call.respond(Health("ok"))
            else call.error(HttpStatusCode.ServiceUnavailable, "storage_unavailable")
        }
        for (legacy in listOf("/wordperch/reader", "/flowread/reader")) {
            if (!legacy.startsWith("${config.base}/reader") || config.base.isEmpty()) {
                get(legacy) { call.respondRedirect("${config.base}/reader/") }
                get("$legacy/") { call.respondRedirect("${config.base}/reader/") }
            }
        }
        route(config.base.ifEmpty { "/" }) {
            if (config.base.isNotEmpty()) get("/") { call.respondRedirect("${config.base}/reader/") }
            get {
                call.respondRedirect("${config.base}/reader/")
            }
            post("/api/v2/setup/claim") {
                val origin = call.request.headers[HttpHeaders.Origin]
                if (origin !in config.origins || origin == null) {
                    call.error(HttpStatusCode.Forbidden, "untrusted_origin")
                    return@post
                }
                if (!call.request.contentType().match(ContentType.Application.Json)) {
                    call.error(HttpStatusCode.UnsupportedMediaType, "expected_json")
                    return@post
                }
                val body = call.request.receiveChannel().readBuffer(2049L).readByteArray()
                if (body.size > 2048) {
                    call.error(HttpStatusCode.PayloadTooLarge, "request_too_large")
                    return@post
                }
                val request = try {
                    Json.decodeFromString<ClaimRequest>(body.decodeToString(throwOnInvalidSequence = true))
                } catch (_: IllegalArgumentException) {
                    call.error(HttpStatusCode.BadRequest, "invalid_claim_request")
                    return@post
                }
                val name = request.name.trim()
                if (!claimFormat.matches(request.code) || name.length !in 1..80 || name.any { it.isISOControl() }) {
                    call.error(HttpStatusCode.UnprocessableEntity, "invalid_claim_request")
                    return@post
                }
                when (val result = withContext(Dispatchers.IO) { store.claim(request.code, name) }) {
                    is Claim.Success -> {
                        call.response.cookies.append(Cookie(
                            name = cookieName, value = result.session, httpOnly = true, secure = origin.startsWith("https:"),
                            maxAge = Store.SESSION_SECONDS, path = config.base.ifEmpty { "/" },
                            extensions = mapOf("SameSite" to "Strict"),
                        ))
                        call.privateResponse()
                        call.respond(HttpStatusCode.Created, SetupStatus("owner_ready"))
                    }
                    Claim.Invalid -> call.error(HttpStatusCode.Unauthorized, "claim_invalid_or_expired")
                    Claim.Unavailable -> call.error(HttpStatusCode.Conflict, "owner_exists")
                    Claim.RateLimited -> call.error(HttpStatusCode.TooManyRequests, "issue_new_claim_code")
                }
            }
            get("/api/v2/setup/status") {
                val state = withContext(Dispatchers.IO) { if (store.claimed()) "owner_exists" else "claim_required" }
                call.privateResponse()
                call.respond(SetupStatus(state))
            }
            get("/api/v2/me") {
                val name = withContext(Dispatchers.IO) { store.ownerForSession(call.request.cookies[cookieName]) }
                if (name == null) call.error(HttpStatusCode.Unauthorized, "sign_in_required")
                else {
                    call.privateResponse()
                    call.respond(Owner(name, "instance_administrator"))
                }
            }
            get("/reader") {
                call.respondRedirect("${config.base}/reader/")
            }
            staticFiles("/reader/", config.web.toFile(), index = "server.html")
        }
    }
}

private fun ApplicationCall.privateResponse() {
    response.header(HttpHeaders.CacheControl, "no-store")
    response.header("X-Content-Type-Options", "nosniff")
}

private suspend fun ApplicationCall.error(status: HttpStatusCode, code: String) {
    privateResponse()
    respond(status, Failure(code))
}

@Serializable private data class ClaimRequest(val code: String, val name: String)
@Serializable private data class Health(val status: String)
@Serializable private data class SetupStatus(val state: String)
@Serializable private data class Owner(val name: String, val role: String)
@Serializable private data class Failure(val code: String)
