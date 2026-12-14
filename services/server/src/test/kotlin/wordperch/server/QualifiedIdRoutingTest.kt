package wordperch.server

import io.ktor.client.request.get
import io.ktor.client.statement.bodyAsText
import io.ktor.server.response.respondText
import io.ktor.server.routing.get
import io.ktor.server.routing.routing
import io.ktor.server.testing.testApplication
import wordperch.server.library.providerIdParam
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * Another library's IDs hold a slash (`@<key>/<id>`, #186). Clients send it percent-encoded, and the server's
 * `{id}` routes must read it back whole as one segment, as the series, author and list routes do.
 */
class QualifiedIdRoutingTest {
    @Test fun anEncodedSlashStaysInsideOneId() = testApplication {
        routing { get("/api/v2/series/{id}") { call.respondText(providerIdParam(call.parameters["id"]) ?: "refused") } }
        assertEquals("@shelf/item-α10", client.get("/api/v2/series/%40shelf%2Fitem-%CE%B110").bodyAsText())
        assertEquals("10", client.get("/api/v2/series/10").bodyAsText())
    }
}
