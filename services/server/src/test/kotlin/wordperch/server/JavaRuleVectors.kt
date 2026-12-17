package wordperch.server

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import wordperch.server.content.Comic
import java.net.URI
import java.net.URLDecoder
import java.nio.ByteBuffer
import java.nio.charset.CodingErrorAction
import java.security.MessageDigest
import java.util.zip.ZipFile
import java.nio.file.Files
import java.nio.file.Path

/**
 * The JVM rules the book formats lean on (#266), as vectors for the Rust server's `wordperch-content`: JDK 17's
 * `Float.toString` and `Double.toString`, UTF-8 decoding with replacement, Java's whitespace classes, digits and case
 * mapping, `java.net.URI` and `URLDecoder`, the comics' natural order, and how `java.util.zip.ZipFile` reads awkward
 * archives. Sweeps too large to commit are written as a SHA-256 of their output; both sides enumerate the same values.
 */
internal object JavaRuleVectors {
    /** splitmix64: the same stream in Kotlin and Rust, so both enumerate the same "random" values. */
    class SplitMix(private var state: Long) {
        fun next(): Long {
            state += -7046029254386353131L
            var z = state
            z = (z xor (z ushr 30)) * -4658895280553007687L
            z = (z xor (z ushr 27)) * -7723592293110705685L
            return z xor (z ushr 31)
        }

        fun below(n: Int): Int = ((next() ushr 1) % n).toInt()
    }

    private fun digest(lines: Sequence<String>): Pair<Int, String> {
        val sha = MessageDigest.getInstance("SHA-256")
        var count = 0
        for (line in lines) {
            sha.update(line.encodeToByteArray()); sha.update('\n'.code.toByte()); count++
        }
        return count to sha.digest().toHexString()
    }

    private fun sweep(name: String, lines: Sequence<String>) = buildJsonObject {
        val (count, sha) = digest(lines)
        put("name", name); put("count", count); put("sha256", sha)
    }

    private fun randomFloats(seed: Long, count: Int) = sequence {
        val random = SplitMix(seed)
        var made = 0
        while (made < count) {
            val bits = random.next().toInt()
            if (!Float.fromBits(bits).isNaN()) { yield(bits); made++ }
        }
    }

    private fun randomDoubles(seed: Long, count: Int) = sequence {
        val random = SplitMix(seed)
        var made = 0
        while (made < count) {
            val bits = random.next()
            if (!Double.fromBits(bits).isNaN()) { yield(bits); made++ }
        }
    }

    fun floats(): JsonObject = buildJsonObject {
        val special = listOf(0f, -0f, 1f, -1f, 0.001f, 0.0001f, 1.0E-4f, 5.0E-4f, 1e7f, 9999999f, 1.0E-3f, 2.0E-3f,
            Float.MIN_VALUE, Float.MAX_VALUE, java.lang.Float.MIN_NORMAL, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY,
            595.276f, 841.89f, 612f, 792f, 14400f, 0.1f, 0.3f, 1.1f, 100f, 1e10f, 1.23456789e9f, 3.4e38f, 1e-38f, 1e-45f)
        putJsonArray("floats") {
            for (f in special) add(buildJsonArray { add(f.toRawBits().toLong() and 0xffffffffL); add(f.toString()) })
            for (bits in randomFloats(1, 1500)) add(buildJsonArray { add(bits.toLong() and 0xffffffffL); add(Float.fromBits(bits).toString()) })
        }
        val doubles = listOf(0.0, -0.0, 1.0, 0.001, 0.002, 2.0E-3, 1.0E-4, 1e7, 9999999.999, 1e23, 1e22, 2e-3, 0.1, 0.3,
            Double.MIN_VALUE, Double.MAX_VALUE, java.lang.Double.MIN_NORMAL, 4.35, 123456.789, 1.0E21, 5e-324)
        putJsonArray("doubles") {
            for (d in doubles) add(buildJsonArray { add(d.toRawBits().toULong().toString()); add(d.toString()) })
            for (bits in randomDoubles(2, 1000)) add(buildJsonArray { add(bits.toULong().toString()); add(Double.fromBits(bits).toString()) })
        }
        putJsonArray("sweeps") {
            add(sweep("float words k/10000f, k in 0..=10000", (0..10_000).asSequence().map { (it / 10000f).toString() }))
            add(sweep("float points n/100f, n in 0..=1440000", (0..1_440_000).asSequence().map { (it / 100f).toString() }))
            add(sweep("float integers n, n in 0..=100000", (0..100_000).asSequence().map { it.toFloat().toString() }))
            add(sweep("float random bits, seed 3, 300000", randomFloats(3, 300_000).map { Float.fromBits(it).toString() }))
            add(sweep("double thousandths n/1000.0, n in 0..=100000", (0..100_000).asSequence().map { (it / 1000.0).toString() }))
            add(sweep("double random bits, seed 4, 200000", randomDoubles(4, 200_000).map { Double.fromBits(it).toString() }))
        }
    }

    private val utf8Palette = intArrayOf(0x00, 0x41, 0x7F, 0x80, 0x8F, 0x90, 0x9F, 0xA0, 0xBF, 0xC0, 0xC1, 0xC2, 0xC3, 0xDF,
        0xE0, 0xE1, 0xE3, 0xED, 0xEE, 0xEF, 0xF0, 0xF1, 0xF3, 0xF4, 0xF5, 0xF8, 0xFE, 0xFF)

    private fun randomBytes(random: SplitMix): ByteArray =
        ByteArray(1 + random.below(10)) { (if (random.below(5) == 0) random.below(256) else utf8Palette[random.below(utf8Palette.size)]).toByte() }

    private fun decoder(bytes: ByteArray): String = Charsets.UTF_8.newDecoder()
        .onMalformedInput(CodingErrorAction.REPLACE).onUnmappableCharacter(CodingErrorAction.REPLACE)
        .decode(ByteBuffer.wrap(bytes)).toString()

    private fun codePoints(test: (Int) -> Boolean) = buildJsonArray {
        // Runs of code points, [first, last], for every code point the test accepts.
        var start = -1
        for (cp in 0..0x110000) {
            val yes = cp <= 0x10FFFF && test(cp)
            if (yes && start < 0) start = cp
            if (!yes && start >= 0) { add(buildJsonArray { add(start); add(cp - 1) }); start = -1 }
        }
    }

    fun text(): JsonObject = buildJsonObject {
        putJsonArray("utf8") {
            val random = SplitMix(5)
            repeat(1500) {
                val bytes = randomBytes(random)
                addJsonObject {
                    put("hex", bytes.toHexString())
                    put("string", String(bytes, Charsets.UTF_8))
                    put("decoder", decoder(bytes))
                    put("strict", runCatching { bytes.decodeToString(throwOnInvalidSequence = true) }.isSuccess)
                }
            }
        }
        putJsonArray("sweeps") {
            fun cases() = sequence { val random = SplitMix(6); repeat(200_000) { yield(randomBytes(random)) } }
            add(sweep("String(bytes, UTF_8), seed 6, 200000", cases().map { String(it, Charsets.UTF_8) }))
            add(sweep("UTF_8 decoder with REPLACE, seed 6, 200000", cases().map(::decoder)))
        }
        val space = Regex("\\s")
        val zOrSpace = Regex("[\\p{Z}\\s]")
        put("javaRegexSpace", codePoints { space.matches(String(Character.toChars(it))) })
        put("javaRegexZOrSpace", codePoints { zOrSpace.matches(String(Character.toChars(it))) })
        put("kotlinIsWhitespace", codePoints { it <= 0xFFFF && it.toChar().isWhitespace() })
        put("kotlinIsDigit", codePoints { it <= 0xFFFF && it.toChar().isDigit() })
        putJsonArray("javaHexDigit") {
            // [first, last, value of first] for runs whose values climb by one: Character.digit(cp, 16).
            var cp = 0
            while (cp <= 0x10FFFF) {
                val value = Character.digit(cp, 16)
                if (value < 0) { cp++; continue }
                var end = cp
                while (end + 1 <= 0x10FFFF && Character.digit(end + 1, 16) == value + (end + 1 - cp)) end++
                add(buildJsonArray { add(cp); add(end); add(value) })
                cp = end + 1
            }
        }
        putJsonArray("javaCase") {
            // [code point, Character.toUpperCase, Character.toLowerCase] wherever either differs from the code point.
            for (cp in 0..0x10FFFF) {
                val upper = Character.toUpperCase(cp)
                val lower = Character.toLowerCase(cp)
                if (upper != cp || lower != cp) add(buildJsonArray { add(cp); add(upper); add(lower) })
            }
        }
        putJsonArray("collapse") {
            val whitespace = Regex("[\\p{Z}\\s]+")
            for (s in listOf("", " ", "  a  ", "a  b", "　x\u0085y\u000b", "﻿z ", "t​u", " v᠎w"))
                add(buildJsonArray { add(s); add(s.replace(whitespace, " ").trim()) })
        }
    }

    private val uriTokens = listOf("a", "B", "z", "0", "9", "-", ".", "_", "~", "!", "$", "&", "'", "(", ")", "*", "+", ",",
        ";", "=", ":", "@", "/", "%", "?", "#", "%41", "%2F", "%2f", "%C3%A9", "%ED%A0%80", "%E0%80%80", "%F0%9F%98", "%F0%9F%98%80",
        "%zz", "%4", "..", "//", "x:", "1:", "ab", "c.xhtml", "%20", "%25", "%3A")

    private fun uri(s: String) = buildJsonObject {
        val parsed = try { URI(s) } catch (e: java.net.URISyntaxException) { null }
        if (parsed == null) { put("error", true); return@buildJsonObject }
        put("scheme", parsed.scheme); put("authority", parsed.rawAuthority); put("path", parsed.path)
        put("query", parsed.rawQuery); put("fragment", parsed.rawFragment)
    }

    private val decoderTokens = listOf("a", "+", " ", "é", "#", "/", "%20", "%2B", "%2b", "%", "%4", "%zz", "%-1", "%+1", "%-0", "%+F",
        "%٣٣", "%ＡＢ", "%ａf", "%C3%A9", "%ED%A0%80", "%E3%81", "%E3%81%82", "%F0%9F%98%80", "%C3", "%80", "x")

    private fun urlDecoder(s: String) = buildJsonObject {
        try { put("value", URLDecoder.decode(s, Charsets.UTF_8)) } catch (e: IllegalArgumentException) { put("error", true) }
    }

    fun uris(): JsonObject = buildJsonObject {
        putJsonArray("uri") {
            val fixed = listOf("", "a", "a/b.xhtml", "/abs", "//host/x", "///x", "//", "a:b", "a:", ":a", "1a:b", "a/b:c", "?", "#",
                "a?b", "a#b", "a#b#c", "a?b#c", "%", "%4", "%41", "%zz", "c%C3%A9%20%5B1%5D.xhtml", "../c.xhtml", "a%ED%A0%80b", "%E3%81")
            for (s in fixed) add(buildJsonArray { add(s); add(uri(s)) })
            val random = SplitMix(7)
            repeat(1500) {
                val s = (0 until 1 + random.below(6)).joinToString("") { uriTokens[random.below(uriTokens.size)] }
                add(buildJsonArray { add(s); add(uri(s)) })
            }
        }
        putJsonArray("urlDecoder") {
            val random = SplitMix(8)
            repeat(1000) {
                val s = (0 until 1 + random.below(5)).joinToString("") { decoderTokens[random.below(decoderTokens.size)] }
                add(buildJsonArray { add(s); add(urlDecoder(s)) })
            }
        }
    }

    private val nameTokens = listOf("page", "Page", "PAGE", "p", "1", "01", "001", "10", "2", "02", "0", "00", "123", "99999999999999999999",
        "٣", "١٠", "１", "a", "A", "b", "ß", "SS", "é", "É", "ǅ", "İ", "ı", "i", "I", "_", "-",
        " ", ".", ".jpg", ".PNG", "𝐀", "𐐀", "𐐨", "z", "Z", "σ", "Σ", "ς")

    fun naturalOrder(): JsonObject = buildJsonObject {
        val random = SplitMix(9)
        fun name() = (0 until 1 + random.below(4)).joinToString("") { nameTokens[random.below(nameTokens.size)] }
        putJsonArray("compare") {
            repeat(3000) {
                val a = name(); val b = name()
                add(buildJsonArray { add(a); add(b); add(Comic.naturalOrder.compare(a, b).coerceIn(-1, 1)) })
            }
        }
        putJsonArray("ignoreCase") {
            repeat(2000) {
                val a = name(); val b = name()
                add(buildJsonArray { add(a); add(b); add(a.compareTo(b, ignoreCase = true)) })
            }
        }
        putJsonArray("sorted") {
            repeat(300) {
                val names = List(2 + random.below(8)) { name() }
                add(buildJsonArray { add(JsonArray(names.map(::JsonPrimitive))); add(JsonArray(names.sortedWith(Comic.naturalOrder).map(::JsonPrimitive))) })
            }
        }
        // Lists of 32 or more go through TimSort's merges and galloping, where an inconsistent order can also fail.
        fun page() = if (random.below(4) == 0) name() else "page ${random.below(400)}${listOf(".jpg", ".png", "a.jpg", "")[random.below(4)]}"
        fun names(count: Int, odd: Boolean) = List(count) { if (odd) name() else page() }
        putJsonArray("sortedLarge") {
            repeat(100) { k ->
                val names = names(32 + random.below(200), k % 2 == 1)
                val sorted = try {
                    JsonArray(names.sortedWith(Comic.naturalOrder).map(::JsonPrimitive))
                } catch (e: IllegalArgumentException) {
                    JsonPrimitive("error: ${e.message}")
                }
                add(buildJsonArray { add(JsonArray(names.map(::JsonPrimitive))); add(sorted) })
            }
        }
        // Comic.read keeps its pages in a HashMap before sorting them, so the order they go in is the map's: written as
        // the index of each key's first place in the list.
        putJsonArray("hashOrder") {
            repeat(100) { k ->
                val names = names(1 + random.below(300), k % 2 == 1)
                val map = HashMap<String, Int>()
                names.forEachIndexed { i, name -> map[name] = i }
                add(buildJsonArray { add(JsonArray(names.map(::JsonPrimitive))); add(JsonArray(map.keys.map { JsonPrimitive(names.indexOf(it)) })) })
            }
        }
    }

    /** What `ZipFile` makes of one archive: open, list, look names up (with and without a trailing slash) and read. */
    fun zip(path: Path): JsonObject = buildJsonObject {
        val zip = try { ZipFile(path.toFile()) } catch (e: java.io.IOException) {
            put("error", e.javaClass.simpleName); return@buildJsonObject
        }
        zip.use {
            val names = zip.entries().asSequence().map { e ->
                buildJsonObject {
                    put("name", e.name); put("size", e.size); put("compressedSize", e.compressedSize); put("method", e.method)
                    put("directory", e.isDirectory)
                }
            }.toList()
            put("entries", JsonArray(names))
            val lookups = names.map { (it["name"] as JsonPrimitive).content }.flatMap { listOf(it, it.trimEnd('/'), "$it/") } + listOf("missing", "")
            putJsonArray("lookups") {
                for (name in lookups.distinct()) add(buildJsonArray {
                    add(name)
                    val entry = zip.getEntry(name)
                    if (entry == null) add(JsonNull) else add(buildJsonObject {
                        put("name", entry.name); put("size", entry.size)
                        try {
                            val bytes = zip.getInputStream(entry).use { it.readNBytes(1 shl 20) }
                            put("length", bytes.size); put("sha256", MessageDigest.getInstance("SHA-256").digest(bytes).toHexString())
                        } catch (e: java.io.IOException) {
                            put("readError", e.javaClass.simpleName)
                        }
                    })
                })
            }
        }
    }

    /**
     * Archives JDK 17 patch releases disagree on, kept out of `zip.json` so the vectors hold on every JDK 17 build.
     * 17.0.21 refuses an END header that counts more entries than the directory holds; 17.0.20, which the shipped
     * servers run, opens it. Rust follows 17.0.20 (`wordperch_content::zip` tests pin it). Messages are recorded as
     * the exception's class for the same reason: 17.0.21 also rewords "bad entry name".
     */
    private val JDK_DEPENDENT = setOf("count-high.zip")

    fun zips(corpus: Path): JsonObject = buildJsonObject {
        val files = Files.list(corpus.resolve("zip")).use { s -> s.map { it.fileName.toString() }.sorted().toList() }
            .filterNot { it in JDK_DEPENDENT }
        for (name in files) put("zip/$name", zip(corpus.resolve("zip").resolve(name)))
    }
}
