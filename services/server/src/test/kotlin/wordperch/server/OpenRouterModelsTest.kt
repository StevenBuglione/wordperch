package wordperch.server

import wordperch.server.intelligence.OpenRouterModels
import java.time.Clock
import java.time.Duration
import java.time.Instant
import java.time.ZoneOffset
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class OpenRouterModelsTest {
    private val body = """{"data":[
      {"id":"zeta/writer","name":"Zeta Writer","description":"A careful writer. It reads [long](https://example.test) books.",
       "context_length":200000,"pricing":{"prompt":"0.000003","completion":"0.000015"},
       "supported_parameters":["tools","reasoning"],"architecture":{"input_modalities":["text","image"],"output_modalities":["text"]}},
      {"id":"alpha/small:free","name":"Alpha Small (free)","context_length":32768,"pricing":{"prompt":"0","completion":"0"},
       "architecture":{"output_modalities":["text"]}},
      {"id":"pics/painter","name":"Painter","pricing":{"prompt":"0.00001","completion":"0.00001"},
       "architecture":{"output_modalities":["image"]}},
      {"id":"router/auto","name":"Auto","pricing":{"prompt":"-1","completion":"-1"}},
      {"id":"bad id","name":"Broken"}
    ]}"""

    @Test fun onlyTextModelsAreListedFreeFirstWithWhatEachDoes() {
        val models = OpenRouterModels.parse(body)
        assertEquals(listOf("alpha/small:free", "router/auto", "zeta/writer"), models.map { it.id })
        val free = models.first()
        assertEquals("Alpha Small", free.label)
        assertTrue(free.free)
        assertEquals("free", free.section)
        assertNull(free.price)
        val writer = models.last()
        assertEquals("A careful writer.", writer.description)
        assertEquals(200_000, writer.context)
        assertTrue(writer.tools && writer.reasoning && writer.vision)
        assertEquals("$3.00 in · $15.00 out per M", writer.price)
        assertNull(models[1].price, "a router whose price varies shows none")
    }

    /** Tests only (#268): the list may come from a stand-in on this machine, so a comparison never reaches the network. */
    @Test fun theListAddressIsOpenRoutersOwnUnlessAStandInOnThisMachineIsNamed() {
        assertEquals(OpenRouterModels.PUBLIC, OpenRouterModels.address(emptyMap()))
        assertEquals(OpenRouterModels.PUBLIC, OpenRouterModels.address(mapOf("WORDPERCH_OPENROUTER_MODELS_URL" to " ")))
        val local = "http://127.0.0.1:4100/openrouter/api/v1/models"
        assertEquals(java.net.URI(local), OpenRouterModels.address(mapOf("WORDPERCH_OPENROUTER_MODELS_URL" to local)))
        kotlin.test.assertFailsWith<IllegalArgumentException> {
            OpenRouterModels.address(mapOf("WORDPERCH_OPENROUTER_MODELS_URL" to "http://router.test/models"))
        }
        assertEquals(java.net.URI("http://127.0.0.1:9/api/v1"), openRouterBase(mapOf("WORDPERCH_OPENROUTER_BASE" to "http://127.0.0.1:9/api/v1/")))
        assertNull(openRouterBase(emptyMap()))
    }

    @Test fun theListIsKeptWhenOpenRouterStopsAnswering() {
        var now = Instant.parse("2026-12-14T00:00:00Z")
        val clock = object : Clock() {
            override fun getZone() = ZoneOffset.UTC
            override fun withZone(zone: java.time.ZoneId?) = this
            override fun instant() = now
        }
        var answer: String? = body
        var asked = 0
        val list = OpenRouterModels(fetch = { asked++; answer }, clock = clock, fresh = Duration.ofHours(6))
        assertEquals(3, list.all()!!.size)
        assertEquals(3, list.all()!!.size)
        assertEquals(1, asked, "fresh for six hours")
        now = now.plus(Duration.ofHours(7))
        answer = null
        assertEquals(3, list.all()!!.size, "a failed refresh keeps the last list")
        assertEquals(2, asked)
        assertNull(OpenRouterModels(fetch = { null }).all())
    }
}
