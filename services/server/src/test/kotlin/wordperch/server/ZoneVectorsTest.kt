package wordperch.server

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assume
import wordperch.server.library.ReaderFailure
import wordperch.server.metadata.nextRecurringInstantUtc
import wordperch.server.reading.ReadingStatsStore
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.zone.ZoneRulesProvider
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * The JDK's time zones as the Kotlin server uses them, as vectors for the Rust server (#270, M10 slice S5i):
 * `tests/fixtures/time/zones.json`. The Rust server reads region zones from the system's time-zone database
 * (`jiff`, decision D6), and must answer as these record:
 *
 * - `names`: what `ZoneId.of` makes of a name (its ID and normalised ID, or the exception it throws), and the zone a
 *   reader's statistics follow for it (`ReadingStatsStore.zone`: UTC for a blank, too long or invalid name);
 * - `instants`: an instant in a zone as `ZonedDateTime.toString` writes it, its local date and epoch day (the reading
 *   statistics' days) and its offset, for fixed instants and each transition of 2024 to 2026 and the second either side;
 * - `sweeps`: per zone, the SHA-256 of `"<epoch second> <ZonedDateTime>"` lines for instants from 1900 to 2100 drawn
 *   with splitmix64 (seed [SEED], as `JavaRuleVectors.SplitMix` draws them), to find where the databases differ;
 * - `schedules`: `nextRecurringInstantUtc`, a metadata schedule's next run (a spring-forward wall time moves to the
 *   next valid day, an ambiguous one runs at the earlier offset), and `nextRunLocal`, as the routes write it.
 *
 * `jdk` names the JDK and its tzdb version: a zone whose rules changed in a later tzdb release differs on a system
 * with newer data, which is expected (inventory risk R7), so the test compares only on the JDK tzdb the file names.
 * Write again with `-Pwordperch.test.writeZoneVectors=true`.
 */
class ZoneVectorsTest {
    private val file = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/time/zones.json")
    private val write = System.getProperty("wordperch.test.writeZoneVectors") == "true"

    @Test fun zones() {
        val vectors = buildJsonObject {
            put("jdk", buildJsonObject {
                put("version", Runtime.version().feature().toString())
                put("tzdb", tzdb())
            })
            put("names", buildJsonArray { names.forEach { add(name(it)) } })
            put("instants", buildJsonArray { for (zone in regions) instants(ZoneId.of(zone)).forEach { add(instant(zone, it)) } })
            put("sweeps", buildJsonArray { regions.forEach { add(sweep(it)) } })
            put("schedules", buildJsonArray { schedules().forEach(::add) })
        }
        val bytes = (render(vectors, "") + "\n").encodeToByteArray()
        // Another tzdb release legitimately changes some zones: the vectors stay those of the release they name.
        val recorded = if (Files.exists(file)) Regex("\"tzdb\": \"([^\"]+)\"").find(Files.readString(file))?.groupValues?.get(1) else null
        if (!write) Assume.assumeTrue("zones.json was recorded with tzdb $recorded, this JDK has ${tzdb()}", recorded == null || recorded == tzdb())
        if (write) {
            Files.createDirectories(file.parent)
            Files.write(file, bytes)
        }
        assertTrue(Files.exists(file) && Files.readAllBytes(file).contentEquals(bytes),
            "tests/fixtures/time/zones.json is not what the JDK answers now: run this test with -Pwordperch.test.writeZoneVectors=true")
    }

    private fun tzdb(): String = ZoneRulesProvider.getVersions("UTC").lastKey()

    private fun name(name: String) = buildJsonObject {
        put("name", name)
        try {
            val zone = ZoneId.of(name)
            put("id", zone.id); put("normalized", zone.normalized().id)
        } catch (error: Exception) {
            put("error", error.javaClass.name); put("message", error.message)
        }
        put("stats", ReadingStatsStore.zone(name).id)
    }

    /** The fixed instants, and each of the zone's transitions from 2024 to 2026 with the second before and after. */
    private fun instants(zone: ZoneId): List<Long> {
        val transitions = generateSequence(zone.rules.nextTransition(Instant.parse("2024-01-01T00:00:00Z"))) {
            zone.rules.nextTransition(it.instant)
        }.map { it.instant.epochSecond }.takeWhile { it < Instant.parse("2027-01-01T00:00:00Z").epochSecond }
        return (fixed + transitions.flatMap { sequenceOf(it - 1, it, it + 1) }).distinct().sorted()
    }

    private fun instant(zone: String, at: Long) = buildJsonObject {
        val zoned = Instant.ofEpochSecond(at).atZone(ZoneId.of(zone))
        put("zone", zone); put("at", at); put("zoned", zoned.toString())
        put("date", zoned.toLocalDate().toString()); put("epochDay", zoned.toLocalDate().toEpochDay())
        put("offset", zoned.offset.totalSeconds)
    }

    private fun sweep(zone: String) = buildJsonObject {
        val random = JavaRuleVectors.SplitMix(SEED)
        val sha = MessageDigest.getInstance("SHA-256")
        val span = LAST - FIRST
        repeat(SWEEP) {
            val at = FIRST + Math.floorMod(random.next(), span)
            sha.update("$at ${Instant.ofEpochSecond(at).atZone(ZoneId.of(zone))}\n".encodeToByteArray())
        }
        put("zone", zone); put("count", SWEEP); put("sha256", sha.digest().joinToString("") { "%02x".format(it) })
    }

    /** Daily and weekly schedules at wall times around each 2025 transition of the zones with one, and [edges]. */
    private fun schedules(): List<JsonObject> = buildList {
        for (zone in scheduled) {
            val rules = ZoneId.of(zone).rules
            val start = if (zone == "Pacific/Apia") Instant.parse("2011-12-01T00:00:00Z") else Instant.parse("2025-01-01T00:00:00Z")
            val transitions = generateSequence(rules.nextTransition(start)) { rules.nextTransition(it.instant) }
                .map { it.instant.epochSecond }.takeWhile { it < start.epochSecond + 366 * 86_400 }.toList()
            val afters = transitions.flatMap { listOf(it - 2 * 86_400, it - 3_600) }.ifEmpty { listOf(1_735_689_600L) }
            for (after in afters) for (time in times) {
                add(schedule("daily", time, null, zone, after))
                add(schedule("weekly", time, LocalDate.ofInstant(Instant.ofEpochSecond(after), ZoneOffset.UTC).dayOfWeek.value, zone, after))
            }
        }
        for ((rule, time, day, zone) in edges) add(schedule(rule, time, day, zone, 1_735_689_600L))
    }

    private fun schedule(rule: String, time: String, day: Int?, zone: String, after: Long) = buildJsonObject {
        put("rule", rule); put("localTime", time); put("dayOfWeek", day); put("zone", zone); put("after", after)
        try {
            val next = nextRecurringInstantUtc(rule, time, day, zone, after)
            put("next", next); put("nextLocal", Instant.ofEpochSecond(next).atZone(ZoneId.of(zone)).toString())
        } catch (refusal: ReaderFailure) {
            put("refused", refusal.reason)
        }
    }

    /** Objects indented, arrays one compact element per line, as the other vector files are written. */
    private fun render(element: JsonElement, indent: String): String = when (element) {
        is JsonObject -> if (element.isEmpty()) "{}" else element.entries.joinToString(",\n", "{\n", "\n$indent}") { (key, value) ->
            "$indent  ${JsonPrimitive(key)}: ${render(value, "$indent  ")}"
        }
        is JsonArray -> if (element.isEmpty()) "[]" else element.joinToString(",\n", "[\n", "\n$indent]") {
            "$indent  " + Json.encodeToString(JsonElement.serializer(), it)
        }
        else -> Json.encodeToString(JsonElement.serializer(), element)
    }

    private data class Case(val rule: String, val time: String, val day: Int?, val zone: String)

    private companion object {
        const val SEED = 0x5EF0_0000L
        const val SWEEP = 4_000
        /** 1900-01-01 and 2100-01-01, UTC. */
        const val FIRST = -2_208_988_800L
        const val LAST = 4_102_444_800L

        /** Regions with DST, odd offsets, skipped days, negative DST, midnight changes; links; fixed tzdb zones. */
        val regions = listOf(
            "Europe/Paris", "Europe/London", "Europe/Dublin", "Europe/Moscow", "America/New_York", "America/Los_Angeles",
            "America/St_Johns", "America/Sao_Paulo", "America/Santiago", "America/Havana", "America/Argentina/Buenos_Aires",
            "Australia/Sydney", "Australia/Lord_Howe", "Asia/Kolkata", "Asia/Kathmandu", "Asia/Tehran", "Asia/Tokyo",
            "Asia/Ho_Chi_Minh", "Pacific/Chatham", "Pacific/Apia", "Pacific/Kiritimati", "Africa/Casablanca",
            "Antarctica/Troll", "US/Eastern", "Asia/Calcutta", "Etc/GMT+5", "Etc/UTC", "UTC", "GMT0", "CET",
            "EST5EDT", "Japan",
        )

        /** Names `ZoneId.of` reads, refuses or reads only as a region; a 65-character one for the statistics' limit. */
        val names = regions + listOf(
            "Europe/Kyiv", "Europe/Kiev", "EST", "MST", "HST", "europe/paris", "EUROPE/PARIS", "Mars/Olympus", "Europe/Paris ", " Europe/Paris",
            "Europe/", "/Paris", "Europe//Paris", "Paris", "PST", "Z", "z", "+01:00", "+1", "-05:30", "+25:00", "UTC+01:00",
            "UTC+1", "GMT-5", "UT", "UT+3", "UTC+x", "A", "", " ", "Etc/GMT+15", "Etc/GMT-14", "Europe/Parisé",
            "Europe/" + "a".repeat(58), "Europe/" + "a".repeat(57), "SystemV/AST4",
        )

        val fixed = listOf(
            -2_208_988_800L, -1L, 0L, 951_782_400L, 1_293_753_600L, 1_325_203_200L, 1_700_000_000L, 1_711_846_800L,
            1_730_595_600L, 1_735_689_599L, 1_735_689_600L, 2_147_483_647L, 4_102_444_800L,
        )

        val scheduled = listOf(
            "Europe/Paris", "America/New_York", "Australia/Lord_Howe", "America/Santiago", "America/Havana", "Europe/Dublin",
            "Antarctica/Troll", "Pacific/Apia", "Asia/Kathmandu", "UTC",
        )

        val times = listOf("00:00", "00:30", "01:30", "02:30", "12:00")

        /** Refusals (unknown zones, wall times, days and rules), and zones with a fixed offset. */
        val edges = listOf(
            Case("daily", "12:00", null, "Mars/Olympus"), Case("daily", "12:00", null, "europe/paris"),
            Case("daily", "24:00", null, "Europe/Paris"), Case("daily", "2:30", null, "Europe/Paris"),
            Case("daily", "02:30:00", null, "Europe/Paris"), Case("weekly", "12:00", null, "Europe/Paris"),
            Case("weekly", "12:00", 0, "Europe/Paris"), Case("weekly", "12:00", 8, "Europe/Paris"),
            Case("hourly", "12:00", null, "Europe/Paris"), Case("daily", "12:00", null, "+01:00"),
            Case("daily", "12:00", null, "UTC+01:00"),
        )
    }
}
