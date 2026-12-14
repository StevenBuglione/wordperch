package wordperch.library

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals

class ProviderIdTest {
    @Serializable private data class Row(val id: ProviderId, val parent: ProviderId? = null, val all: List<ProviderId> = emptyList())
    @Serializable private data class Old(val id: Int, val all: List<Int>)

    @Test fun numbersStayNumbersForInstalledApps() {
        assertEquals("""{"id":42,"parent":0,"all":[7,"series-α","007","12345678901"]}""",
            Json.encodeToString(Row.serializer(), Row("42", "0", listOf("7", "series-α", "007", "12345678901"))))
    }

    @Test fun readsNumbersAndStrings() {
        assertEquals(Row("42", "series-α", listOf("7", "book β")), Json.decodeFromString(Row.serializer(), """{"id":42,"parent":"series-α","all":[7,"book β"]}"""))
        // What an app from before #90 sends back.
        val old = Json.encodeToString(Old.serializer(), Old(3, listOf(1, 2)))
        assertEquals(Row("3", null, listOf("1", "2")), Json.decodeFromString(Row.serializer(), old))
    }
}
