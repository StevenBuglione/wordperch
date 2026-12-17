package wordperch.server

import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonArray
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import wordperch.server.content.Kepub
import java.io.ByteArrayInputStream
import java.nio.ByteBuffer
import java.nio.charset.Charset
import java.nio.charset.CodingErrorAction
import java.security.MessageDigest
import java.util.Base64
import javax.xml.XMLConstants
import javax.xml.parsers.DocumentBuilderFactory

/**
 * The JVM rules KEPUB and FB2 books lean on (#266), as vectors for the Rust server's `wordperch-content`: the MIME
 * Base64 decoder FB2 pictures are read with, the letters, digits and marks a Java regex `\b` sees (KEPUB's spans),
 * `Kepub.unwrap` itself, and the multi-byte charsets Xerces reads an XML file in (FB2, and an EPUB's container and
 * package), through each charset's own decoder and through the parser. Sweeps are written as a SHA-256 of their
 * output; both sides enumerate the same inputs.
 */
internal object EbookRuleVectors {
    private fun digest(name: String, lines: Sequence<String>) = buildJsonObject {
        val sha = MessageDigest.getInstance("SHA-256")
        var count = 0
        for (line in lines) {
            sha.update(line.encodeToByteArray()); sha.update('\n'.code.toByte()); count++
        }
        put("name", name); put("count", count); put("sha256", sha.digest().toHexString())
    }

    /** A string's UTF-16 units in hex: unambiguous, whatever the units are. */
    private fun units(s: String) = buildString { for (c in s) append("%04x".format(c.code)) }

    private fun mime(s: String): String = runCatching { Base64.getMimeDecoder().decode(s).toHexString() }.getOrElse { "error" }

    fun base64(): JsonObject = buildJsonObject {
        val cases = listOf("", "=", "==", "a", "aA", "aGk", "aGk=", "aGk==", "aGk===", "aGVsbG8", "aGVsbG8=", "aGVsbA", "aGVsbA=",
            "aGVsbA==", "aGVsbA==\r\n", "aGVsbA== x", "aGVsbA==x", "aGVs\r\nbG8=", " a G V s b G 8 = ", "*aGVsbG8*", "aGVs=bG8",
            "aGVsbA=\n=", "aGVsbA=x=", "aGVsbG8=é", "aGVsébG8", "aGVs€bG8", "aGVs\u0000bG8", "-_-_", "////", "++++")
        putJsonArray("cases") { for (c in cases) add(buildJsonArray { add(c); add(mime(c)) }) }
        val palette = "ABCDZabyz0189+/=== \r\n\t*-_.!éÿ€\u0000"
        put("sweep", digest("MIME decoder, seed 266, 100000", sequence {
            val random = JavaRuleVectors.SplitMix(266)
            repeat(100_000) {
                val text = String(CharArray(random.below(15)) { palette[random.below(palette.length)] })
                yield(mime(text))
            }
        }))
    }

    private fun codePoints(test: (Int) -> Boolean) = buildJsonArray {
        var start = -1
        for (cp in 0..0x110000) {
            val yes = cp <= 0x10FFFF && test(cp)
            if (yes && start < 0) start = cp
            if (!yes && start >= 0) { add(buildJsonArray { add(start); add(cp - 1) }); start = -1 }
        }
    }

    private val kepubTokens = listOf("<span>", "<span class=\"koboSpan\" id=\"kobo.1.1\">", "<SPAN CLASS='KOBOSPAN'>", "</span>",
        "</ span >", "</SPAN\n>", "</span x>", "<div id=\"book-columns\">", "<div id='book-inner'>", "<DIV ID = \"BOOK-INNER\">",
        "<div class=\"note\">", "</div>", "</div >", "<span/>", "<span class=\"koboSpan\"/>", "<!-- c -->", "<!--", "-->", "<!-->",
        "<![CDATA[", "]]>", "<![CDATA[<span>]]>", "<p>", "</p>", "text", " ", "\n", "<", ">", "é", "́", "_", "<spanx>",
        "<spań class='koboSpan'>", "<spané>", "<span_>", "<span\t>", "<span class=\"xkoboSpan\">", "<span class=\"koboSpan_\">",
        "<span class=\"koboSpań\">", "<span class=\"ákoboSpan\">", "<span class=\"a koboSpan b\">", "<span class=koboSpan>",
        "<div data-id='book-inner'>", "<span\tclass = 'koboSpan'>", "<span title=\"x\" class=\"koboSpan\">", "<div id=\"book-inner\" >",
        "<div id=\"book-inner-x\">", "<span class='kobo'Span'>", "<span xclass='koboSpan'>", "<span class=\"koboSpans\">",
        "<span class=\"ékoboSpan\">", "<span class=\"𐌀koboSpan\">", "<span class=\"_koboSpan\">", "<divider>", "<div>",
        "</divx>", "</span\t>", "😀", "<span class=\"koboSpan\" >", "<span class=\"koboSpan\"", "<span class=\"koboSpan\" /")

    fun kepub(): JsonObject = buildJsonObject {
        putJsonArray("javaLetterOrDigit") { for (r in codePoints(Character::isLetterOrDigit)) add(r) }
        putJsonArray("javaNonSpacingMark") { for (r in codePoints { Character.getType(it) == Character.NON_SPACING_MARK.toInt() }) add(r) }
        putJsonArray("unwrap") {
            val random = JavaRuleVectors.SplitMix(126)
            repeat(400) {
                val html = (0 until 1 + random.below(10)).joinToString("") { kepubTokens[random.below(kepubTokens.size)] }
                add(buildJsonArray { add(html); add(Kepub.unwrap(html)) })
            }
        }
        put("sweep", digest("Kepub.unwrap, seed 127, 50000", sequence {
            val random = JavaRuleVectors.SplitMix(127)
            repeat(50_000) {
                val html = (0 until 1 + random.below(14)).joinToString("") { kepubTokens[random.below(kepubTokens.size)] }
                yield(units(Kepub.unwrap(html)))
            }
        }))
    }

    /** The multi-byte Java charsets Xerces's `EncodingMap` names. */
    private val charsets = listOf("SJIS", "MS932", "EUCJIS", "KSC5601", "GB2312", "GBK", "GB18030", "Big5", "JIS", "ISO2022KR",
        "ISO2022CN", "JIS0208", "JIS0212")

    private val palette = intArrayOf(0x00, 0x0A, 0x0E, 0x0F, 0x1B, 0x20, 0x21, 0x24, 0x28, 0x29, 0x2A, 0x2B, 0x30, 0x39, 0x3A, 0x40,
        0x41, 0x42, 0x43, 0x44, 0x47, 0x48, 0x49, 0x4A, 0x4E, 0x4F, 0x5C, 0x5F, 0x60, 0x7E, 0x7F, 0x80, 0x81, 0x8E, 0x8F, 0xA0, 0xA1,
        0xA4, 0xB0, 0xC6, 0xC8, 0xDF, 0xE0, 0xEF, 0xF0, 0xF9, 0xFC, 0xFD, 0xFE, 0xFF)

    /** As Xerces's `InputStreamReader` decodes: the charset's decoder, every bad sequence replaced. */
    private fun decode(name: String, bytes: ByteArray): String = Charset.forName(name).newDecoder()
        .onMalformedInput(CodingErrorAction.REPLACE).onUnmappableCharacter(CodingErrorAction.REPLACE)
        .decode(ByteBuffer.wrap(bytes)).toString()

    private fun charset(name: String) = buildJsonObject {
        put("charset", name)
        putJsonArray("sweeps") {
            add(digest("pairs", sequence { for (n in 0 until 0x10000) yield(units(decode(name, byteArrayOf((n shr 8).toByte(), n.toByte())))) }))
            if (name == "EUCJIS") add(digest("triples", sequence {
                for (n in 0 until 0x10000) yield(units(decode(name, byteArrayOf(0x8F.toByte(), (n shr 8).toByte(), n.toByte()))))
            }))
            if (name == "GB18030") add(digest("quads", sequence {
                for (b1 in 0x81..0xFE) for (b2 in 0x30..0x39) {
                    val bytes = ByteArray(126 * 10 * 4)
                    var at = 0
                    for (b3 in 0x81..0xFE) for (b4 in 0x30..0x39) {
                        bytes[at++] = b1.toByte(); bytes[at++] = b2.toByte(); bytes[at++] = b3.toByte(); bytes[at++] = b4.toByte()
                    }
                    yield(units(decode(name, bytes)))
                }
            }))
            add(digest("random, seed 2022", sequence {
                val random = JavaRuleVectors.SplitMix(2022)
                repeat(100_000) {
                    val bytes = ByteArray(1 + random.below(16)) {
                        (if (random.below(5) == 0) random.below(256) else palette[random.below(palette.size)]).toByte()
                    }
                    yield(units(decode(name, bytes)))
                }
            }))
        }
    }

    /** Declared names, as a document might spell them, and the text each document holds. */
    private val declared = listOf(
        "Shift_JIS", "MS_Kanji", "csShiftJIS", "Windows-31J", "csWindows31J", "EUC-JP", "csEUCPkdFmtJapanese",
        "Extended_UNIX_Code_Packed_Format_for_Japanese", "ISO-2022-JP", "csISO2022JP", "x0208", "ISO-IR-87", "csISO87JISX0208", "x0212",
        "ISO-IR-159", "csISO159JISX02121990", "EUC-KR", "csEUCKR", "KS_C_5601-1987", "iso-ir-149", "KS_C_5601-1989", "KSC_5601",
        "korean", "csKSC56011987", "ISO-2022-KR", "csISO2022KR", "GB2312", "csGB2312", "GBK", "CP936", "MS936", "windows-936",
        "GB18030", "ISO-2022-CN", "Big5", "csBig5", "Big5-HKSCS", "EUC-TW", "ISO-2022-JP-2", "x-windows-949", "CP949", "Shift-JIS",
        "SJIS", "EUCJIS", "MS932")

    /** Java names Xerces's map lacks, which it hands to Java as they are, and names Java doesn't know. */
    private val javaNames = listOf("Cp1252", "UTF8", "utf8", "ISO8859_1", "KOI8_U", "x-MacRoman", "ISO-8859-16", "UnicodeBigUnmarked",
        "UnicodeLittleUnmarked", "UnicodeBig", "UnicodeLittle", "unicode", "ascii7", "646", "Cp437", "IBM-Thai", "x-IBM737", "x-IBM1025",
        "windows-1252", "latin1", "ms932", "eucjp", "x-mswin-936", "ms_kanji", "ksc5601", "euc_cn", "csEUCKR", "UTF-32", "CESU-8",
        "x-JISAutoDetect", "x-SJIS_0213", "x-IBM930", "CP924", "IBM00924", "no-such-charset", "UTF_8", "X-UTF-16BE")

    private const val LATIN = "Café, naïve façade — “quoted” ½ € Ωmega"
    private const val JAPANESE = "日本語の本、第一章。ｶﾀｶﾅ ¥ ～ ‖"
    private const val KOREAN = "한국어 책, 제1장."
    private const val CHINESE = "中文书，第一章。€"
    private const val TRADITIONAL = "中文書，第一章。"

    /** The body bytes for a declared name: its language's sample in that charset, and then bytes it can't read. */
    private fun body(name: String): List<ByteArray> {
        val upper = name.uppercase()
        val text = when {
            "KR" in upper || "KS" in upper || "149" in upper || "KOREAN" in upper || "949" in upper -> KOREAN
            "GB" in upper || "936" in upper || upper == "ISO-2022-CN" -> CHINESE
            "BIG5" in upper || "TW" in upper -> TRADITIONAL
            else -> JAPANESE
        }
        val encoded = when (upper) {
            // ISO-2022-CN has no encoder: GB 2312 after SO, CNS plane 1 after its designation, plane 2 by SS2.
            "ISO-2022-CN" -> byteArrayOf(0x1B, 0x24, 0x29, 0x41, 0x0E, 0x56, 0x50, 0x4E, 0x44, 0x0F, 0x20, 0x1B, 0x24, 0x29, 0x47, 0x0E,
                0x44, 0x63, 0x0F, 0x1B, 0x24, 0x2A, 0x48, 0x1B, 0x4E, 0x21, 0x21, 0x41)
            else -> runCatching { text.toByteArray(Charset.forName(name)) }.getOrElse { text.toByteArray() }
        }
        val junk = byteArrayOf(0x81.toByte(), 0x41, 0xFF.toByte(), 0xA1.toByte(), 0x20, 0x8F.toByte(), 0xA1.toByte(), 0xA1.toByte(),
            0xFE.toByte(), 0x30, 0x81.toByte(), 0x30, 0x81.toByte(), 0x30, 0x41)
        return listOf(encoded, encoded + junk)
    }

    /** What Xerces, configured as `Fb2.epub` configures it, reads from a document: its text, or that it refuses it. */
    private fun xerces(bytes: ByteArray): String? = runCatching {
        DocumentBuilderFactory.newInstance().apply {
            isNamespaceAware = true
            isXIncludeAware = false
            setExpandEntityReferences(false)
            setFeature(XMLConstants.FEATURE_SECURE_PROCESSING, true)
            setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
            setAttribute(XMLConstants.ACCESS_EXTERNAL_DTD, "")
            setAttribute(XMLConstants.ACCESS_EXTERNAL_SCHEMA, "")
        }.newDocumentBuilder().apply { setErrorHandler(null) }.parse(ByteArrayInputStream(bytes)).documentElement.textContent
    }.getOrNull()

    fun charsets(): JsonObject = buildJsonObject {
        putJsonArray("decoders") { for (name in charsets) add(charset(name)) }
        // Every Java charset's names, and each single-byte charset's 256 characters.
        putJsonArray("aliases") {
            for (charset in Charset.availableCharsets().values) addJsonArray { add(charset.name()); for (alias in charset.aliases().sorted()) add(alias) }
        }
        putJsonArray("singleByte") {
            for (charset in Charset.availableCharsets().values) {
                val bytes = ByteArray(256) { it.toByte() }
                val text = decode(charset.name(), bytes)
                if (text.length == 256 && (0 until 256).all { decode(charset.name(), byteArrayOf(it.toByte())).length == 1 }) {
                    addJsonArray { add(charset.name()); add(units(text)) }
                }
            }
        }
        putJsonArray("documents") {
            for (name in declared) for (body in body(name)) addJsonObject {
                val bytes = "<?xml version=\"1.0\" encoding=\"$name\"?><r>".encodeToByteArray() + body + "</r>".encodeToByteArray()
                put("encoding", name)
                put("hex", bytes.toHexString())
                put("text", xerces(bytes)?.let(::JsonPrimitive) ?: JsonNull)
            }
            for (name in javaNames) {
                val encoded = runCatching { LATIN.toByteArray(Charset.forName(name)) }.getOrElse { LATIN.toByteArray(Charsets.ISO_8859_1) }
                val junk = byteArrayOf(0x80.toByte(), 0xFF.toByte(), 0xD8.toByte(), 0x00, 0x41, 0x00)
                for (body in listOf(encoded, encoded + junk)) addJsonObject {
                    val bytes = "<?xml version=\"1.0\" encoding=\"$name\"?><r>".encodeToByteArray() + body + "</r>".encodeToByteArray()
                    put("encoding", name)
                    put("hex", bytes.toHexString())
                    put("text", xerces(bytes)?.let(::JsonPrimitive) ?: JsonNull)
                }
            }
        }
    }
}
