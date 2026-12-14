package wordperch.server.fonts

import org.apache.fontbox.ttf.OTFParser
import org.apache.fontbox.ttf.TTFParser
import org.apache.pdfbox.io.RandomAccessReadBuffer
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.util.zip.Inflater

/**
 * Reader fonts (#144): every upload becomes one plain OpenType file (TTF or CFF-flavoured OTF) that each platform's
 * text engine can load as it is. WOFF is inflated and WOFF2 is decoded here, including its transformed glyf, loca and
 * hmtx tables, and the result is parsed before it's kept. Anything malformed, too large or not a single font is
 * refused with a reason a reader can act on.
 */
internal object FontFiles {
    /** The largest file a reader may upload. */
    const val MAX_UPLOAD = 10 * 1024 * 1024
    /** The largest font a WOFF or WOFF2 may expand into, so a small file can't unpack into a huge one. */
    const val MAX_SFNT = 48 * 1024 * 1024

    /** Why a file was refused. [code] is the API failure code. */
    class Refused(val code: String, message: String) : Exception(message)

    /** A font ready to keep: its plain OpenType bytes and what its name table says. */
    class Checked(val sfnt: ByteArray, val family: String, val style: String, val format: String, val glyphs: Int,
                  val variable: Boolean, val scripts: Set<String>, val weight: Int, val italic: Boolean)

    fun check(upload: ByteArray): Checked {
        if (upload.size > MAX_UPLOAD) throw Refused("font_too_large", "Fonts can be up to 10 MB.")
        if (upload.size < 12) throw Refused("font_unreadable", "This isn't a font file.")
        val (format, sfnt) = when (val tag = String(upload, 0, 4, Charsets.ISO_8859_1)) {
            "wOFF" -> "woff" to Woff.decode(upload)
            "wOF2" -> "woff2" to Woff2.decode(upload)
            "ttcf" -> throw Refused("font_collection", "Font collections (.ttc) aren't supported. Upload one font from it.")
            "OTTO" -> "otf" to upload
            "true", "\u0000\u0001\u0000\u0000" -> "ttf" to upload
            else -> throw Refused("font_unreadable", "This isn't a TTF, OTF, WOFF or WOFF2 font.")
        }
        return parse(sfnt, format)
    }

    private fun parse(sfnt: ByteArray, format: String): Checked {
        val tables = Sfnt.tables(sfnt)
        for (t in listOf("cmap", "head", "hhea", "hmtx", "maxp", "name")) if (t !in tables) throw Refused("font_unreadable", "The font is missing its $t table.")
        if ("glyf" !in tables && "CFF " !in tables && "CFF2" !in tables) throw Refused("font_unreadable", "The font has no outlines.")
        val cff = String(sfnt, 0, 4, Charsets.ISO_8859_1) == "OTTO"
        val font = try {
            if (cff) OTFParser().parse(RandomAccessReadBuffer(sfnt)) else TTFParser().parse(RandomAccessReadBuffer(sfnt))
        } catch (e: Exception) {
            throw Refused("font_unreadable", "The font couldn't be read: it may be damaged.")
        }
        font.use { f ->
            val glyphs = runCatching { f.numberOfGlyphs }.getOrDefault(0)
            if (glyphs < 1) throw Refused("font_unreadable", "The font has no glyphs.")
            val cmap = runCatching { f.getUnicodeCmapLookup(false) }.getOrNull() ?: throw Refused("font_unreadable", "The font has no Unicode characters.")
            val naming = runCatching { f.naming }.getOrNull()
            val family = (naming?.getName(16, 3, 1, 0x409) ?: naming?.fontFamily)?.trim()?.take(80)?.takeIf { it.isNotEmpty() }
                ?: throw Refused("font_unreadable", "The font has no name.")
            val style = (naming?.getName(17, 3, 1, 0x409) ?: naming?.fontSubFamily)?.trim()?.take(40)?.takeIf { it.isNotEmpty() } ?: "Regular"
            if (!cff) runCatching { f.glyph.getGlyph(0) }.getOrElse { throw Refused("font_unreadable", "The font's outlines couldn't be read.") }
            // Which writing systems it covers, from a few characters each, for the font list.
            val probes = mapOf("Latin" to "AaZz", "Cyrillic" to "Жж", "Greek" to "Ωω", "Han" to "文漢", "Kana" to "かカ", "Hangul" to "한", "Arabic" to "ع", "Hebrew" to "ש")
            val scripts = probes.filterValues { s -> s.all { ch -> cmap.getGlyphId(ch.code) > 0 } }.keys
            // Weight and slant from OS/2, else head's macStyle, so a family's files can make one typeface.
            val os2 = tables["OS/2"]?.takeIf { it.last - it.first >= 63 }
            fun u16(at: Int) = ((sfnt[at].toInt() and 0xFF) shl 8) or (sfnt[at + 1].toInt() and 0xFF)
            val macStyle = tables.getValue("head").let { if (it.last - it.first >= 45) u16(it.first + 44) else 0 }
            val weight = os2?.let { u16(it.first + 4) }?.takeIf { it in 1..1000 } ?: if (macStyle and 1 != 0) 700 else 400
            val italic = os2?.let { u16(it.first + 62) and 1 != 0 } ?: (macStyle and 2 != 0)
            return Checked(sfnt, family, style, format, glyphs, "fvar" in tables, scripts, weight, italic)
        }
    }
}

/** Reading and writing the plain OpenType container. */
internal object Sfnt {
    fun tables(sfnt: ByteArray): Map<String, IntRange> {
        if (sfnt.size < 12) throw FontFiles.Refused("font_unreadable", "This isn't a font file.")
        val b = ByteBuffer.wrap(sfnt)
        val n = b.getShort(4).toInt() and 0xFFFF
        if (n == 0 || n > 200 || 12 + 16 * n > sfnt.size) throw FontFiles.Refused("font_unreadable", "The font's table list is damaged.")
        return (0 until n).associate { i ->
            val at = 12 + 16 * i
            val tag = String(sfnt, at, 4, Charsets.ISO_8859_1)
            val offset = b.getInt(at + 8).toLong() and 0xFFFFFFFFL
            val length = b.getInt(at + 12).toLong() and 0xFFFFFFFFL
            if (offset + length > sfnt.size) throw FontFiles.Refused("font_unreadable", "The font's $tag table runs past its end.")
            tag to (offset.toInt() until (offset + length).toInt())
        }
    }

    /** One font file from its [flavor] and tables, in tag order, padded and with every checksum set. */
    fun write(flavor: Int, tables: Map<String, ByteArray>): ByteArray {
        val tags = tables.keys.sorted()
        val n = tags.size
        var pow = 1
        var log = 0
        while (pow * 2 <= n) { pow *= 2; log++ }
        var offset = 12 + 16 * n
        val offsets = tags.map { t -> offset.also { offset += (tables.getValue(t).size + 3) and 3.inv() } }
        val out = ByteBuffer.allocate(offset)
        out.putInt(flavor).putShort(n.toShort()).putShort((pow * 16).toShort()).putShort(log.toShort()).putShort((n * 16 - pow * 16).toShort())
        var headAt = -1
        tags.forEachIndexed { i, t ->
            val data = tables.getValue(t)
            if (t == "head") { headAt = offsets[i]; if (data.size >= 12) java.util.Arrays.fill(data, 8, 12, 0) }
            out.put(t.toByteArray(Charsets.ISO_8859_1)).putInt(checksum(data, 0, data.size)).putInt(offsets[i]).putInt(data.size)
        }
        tags.forEachIndexed { i, t -> out.position(offsets[i]); out.put(tables.getValue(t)) }
        val bytes = out.array()
        if (headAt >= 0 && tables.getValue("head").size >= 12)
            ByteBuffer.wrap(bytes).putInt(headAt + 8, (0xB1B0AFBAL - (checksum(bytes, 0, bytes.size).toLong() and 0xFFFFFFFFL)).toInt())
        return bytes
    }

    private fun checksum(data: ByteArray, from: Int, to: Int): Int {
        var sum = 0
        var i = from
        while (i < to) {
            var word = 0
            for (k in 0 until 4) word = (word shl 8) or (if (i + k < to) data[i + k].toInt() and 0xFF else 0)
            sum += word
            i += 4
        }
        return sum
    }
}

/** WOFF 1.0: the same tables, each zlib-compressed when that made it smaller. */
internal object Woff {
    fun decode(woff: ByteArray): ByteArray {
        val b = ByteBuffer.wrap(woff)
        if (woff.size < 44) throw FontFiles.Refused("font_unreadable", "This WOFF file is too short.")
        val flavor = b.getInt(4)
        val n = b.getShort(12).toInt() and 0xFFFF
        if (String(woff, 4, 4, Charsets.ISO_8859_1) == "ttcf") throw FontFiles.Refused("font_collection", "Font collections aren't supported.")
        if ((b.getInt(16).toLong() and 0xFFFFFFFFL) > FontFiles.MAX_SFNT) throw FontFiles.Refused("font_too_large", "This font expands past 48 MB.")
        if (n == 0 || 44 + 20 * n > woff.size) throw FontFiles.Refused("font_unreadable", "This WOFF file's table list is damaged.")
        val tables = LinkedHashMap<String, ByteArray>()
        var total = 0L
        for (i in 0 until n) {
            val at = 44 + 20 * i
            val tag = String(woff, at, 4, Charsets.ISO_8859_1)
            val offset = b.getInt(at + 4).toLong() and 0xFFFFFFFFL
            val compressed = b.getInt(at + 8).toLong() and 0xFFFFFFFFL
            val length = b.getInt(at + 12).toLong() and 0xFFFFFFFFL
            total += length
            if (offset + compressed > woff.size || compressed > length || total > FontFiles.MAX_SFNT)
                throw FontFiles.Refused("font_unreadable", "This WOFF file's $tag table is damaged.")
            val raw = woff.copyOfRange(offset.toInt(), (offset + compressed).toInt())
            tables[tag] = if (compressed == length) raw else inflate(raw, length.toInt(), tag)
        }
        return Sfnt.write(flavor, tables)
    }

    private fun inflate(data: ByteArray, length: Int, tag: String): ByteArray {
        val inflater = Inflater()
        try {
            inflater.setInput(data)
            val out = ByteArray(length)
            var n = 0
            while (n < length && !inflater.finished()) {
                val got = inflater.inflate(out, n, length - n)
                if (got == 0 && (inflater.needsInput() || inflater.needsDictionary())) break
                n += got
            }
            if (n != length) throw FontFiles.Refused("font_unreadable", "This WOFF file's $tag table doesn't unpack.")
            return out
        } catch (e: java.util.zip.DataFormatException) {
            throw FontFiles.Refused("font_unreadable", "This WOFF file's $tag table doesn't unpack.")
        } finally {
            inflater.end()
        }
    }
}

/** A cursor over big-endian bytes that refuses to read past its end. */
internal class Reader(private val data: ByteArray, private var at: Int = 0, private val end: Int = data.size) {
    val position get() = at
    val left get() = end - at
    private fun need(n: Int) { if (n < 0 || at + n > end) throw FontFiles.Refused("font_unreadable", "This font file is damaged.") }
    fun u8(): Int { need(1); return data[at++].toInt() and 0xFF }
    fun u16(): Int { need(2); return ((data[at++].toInt() and 0xFF) shl 8) or (data[at++].toInt() and 0xFF) }
    fun s16(): Int = u16().toShort().toInt()
    fun u32(): Long { need(4); var v = 0L; repeat(4) { v = (v shl 8) or (data[at++].toLong() and 0xFF) }; return v }
    fun bytes(n: Int): ByteArray { need(n); return data.copyOfRange(at, at + n).also { at += n } }
    fun sub(n: Int): Reader { need(n); return Reader(data, at, at + n).also { at += n } }
    fun skip(n: Int) { need(n); at += n }
    /** WOFF2's variable-length 32-bit number: at most five bytes, no leading zeros. */
    fun base128(): Long {
        var v = 0L
        for (i in 0 until 5) {
            val b = u8()
            if (i == 0 && b == 0x80) throw FontFiles.Refused("font_unreadable", "This WOFF2 file is damaged.")
            if (v and 0xFE000000L != 0L) throw FontFiles.Refused("font_unreadable", "This WOFF2 file is damaged.")
            v = (v shl 7) or (b and 0x7F).toLong()
            if (b and 0x80 == 0) return v
        }
        throw FontFiles.Refused("font_unreadable", "This WOFF2 file is damaged.")
    }
    /** WOFF2's 255UInt16. */
    fun u255(): Int = when (val code = u8()) {
        253 -> u16()
        255 -> 253 + u8()
        254 -> 506 + u8()
        else -> code
    }
}

/**
 * WOFF2: one Brotli stream of tables, with glyf and loca (and sometimes hmtx) rewritten into a denser form that is
 * rebuilt here as plain TrueType tables.
 */
internal object Woff2 {
    private val known = ("cmap head hhea hmtx maxp name OS/2 post cvt  fpgm glyf loca prep CFF  VORG EBDT EBLC gasp hdmx kern " +
        "LTSH PCLT VDMX vhea vmtx BASE GDEF GPOS GSUB EBSC JSTF MATH CBDT CBLC COLR CPAL SVG  sbix acnt avar bdat bloc bsln cvar " +
        "fdsc feat fmtx fvar gvar hsty just lcar mort morx opbd prop trak Zapf Silf Glat Gloc Feat Sill").chunked(5).map { it.take(4) }

    private class Entry(val tag: String, val origLength: Long, val transformed: Boolean, val length: Long)

    fun decode(woff2: ByteArray): ByteArray {
        val r = Reader(woff2)
        r.skip(4)
        val flavor = r.u32().toInt()
        if (flavor == 0x74746366) throw FontFiles.Refused("font_collection", "Font collections aren't supported. Upload one font from it.")
        r.skip(4)
        val n = r.u16()
        r.skip(2)
        r.skip(4) // totalSfntSize: only a hint
        val compressedSize = r.u32()
        r.skip(4 + 12 + 8)
        if (n == 0 || n > 200) throw FontFiles.Refused("font_unreadable", "This WOFF2 file's table list is damaged.")
        val entries = (0 until n).map {
            val flags = r.u8()
            val tag = if (flags and 0x3F == 63) String(r.bytes(4), Charsets.ISO_8859_1) else known[flags and 0x3F]
            val version = flags shr 6
            val orig = r.base128()
            val transformed = if (tag == "glyf" || tag == "loca") version == 0 else version != 0
            val length = if (transformed) r.base128() else orig
            if (orig > FontFiles.MAX_SFNT || length > FontFiles.MAX_SFNT) throw FontFiles.Refused("font_too_large", "This font expands past 48 MB.")
            Entry(tag, orig, transformed, length)
        }
        if (entries.map { it.tag }.toSet().size != n) throw FontFiles.Refused("font_unreadable", "This WOFF2 file lists a table twice.")
        val glyfT = entries.firstOrNull { it.tag == "glyf" }
        val locaT = entries.firstOrNull { it.tag == "loca" }
        if ((glyfT == null) != (locaT == null) || (glyfT != null && glyfT.transformed != locaT!!.transformed))
            throw FontFiles.Refused("font_unreadable", "This WOFF2 file's glyph tables don't match.")
        if (entries.any { it.transformed && it.tag !in setOf("glyf", "loca", "hmtx") })
            throw FontFiles.Refused("font_unreadable", "This WOFF2 file uses a table form WordPerch can't read.")
        val total = entries.sumOf { it.length }
        if (total > FontFiles.MAX_SFNT) throw FontFiles.Refused("font_too_large", "This font expands past 48 MB.")
        if (compressedSize > r.left) throw FontFiles.Refused("font_unreadable", "This WOFF2 file is cut short.")
        val data = unbrotli(r.bytes(compressedSize.toInt()), total.toInt())
        val raw = LinkedHashMap<String, ByteArray>()
        var at = 0
        for (e in entries) { raw[e.tag] = data.copyOfRange(at, at + e.length.toInt()); at += e.length.toInt() }
        val tables = LinkedHashMap<String, ByteArray>()
        var xMins: IntArray? = null
        for (e in entries) {
            when {
                e.tag == "glyf" && e.transformed -> {
                    val g = Glyf.rebuild(raw.getValue("glyf"))
                    tables["glyf"] = g.glyf
                    tables["loca"] = g.loca
                    xMins = g.xMins
                    if (g.longLoca != null) raw["head"]?.let { head -> if (head.size >= 52) { head[50] = 0; head[51] = if (g.longLoca) 1 else 0 } }
                }
                e.tag == "loca" && e.transformed -> {}
                e.tag == "hmtx" && e.transformed -> {}
                else -> tables[e.tag] = raw.getValue(e.tag)
            }
        }
        entries.firstOrNull { it.tag == "hmtx" && it.transformed }?.let {
            tables["hmtx"] = hmtx(raw.getValue("hmtx"), tables["hhea"], tables["maxp"], xMins
                ?: throw FontFiles.Refused("font_unreadable", "This WOFF2 file's metrics need glyph outlines."))
        }
        return Sfnt.write(flavor, tables)
    }

    private fun unbrotli(data: ByteArray, expected: Int): ByteArray {
        try {
            org.brotli.dec.BrotliInputStream(data.inputStream()).use { input ->
                val out = ByteArray(expected)
                var n = 0
                while (n < expected) {
                    val got = input.read(out, n, expected - n)
                    if (got < 0) break
                    n += got
                }
                if (n != expected || input.read() != -1) throw FontFiles.Refused("font_unreadable", "This WOFF2 file doesn't unpack to the size it says.")
                return out
            }
        } catch (e: java.io.IOException) {
            throw FontFiles.Refused("font_unreadable", "This WOFF2 file doesn't unpack.")
        }
    }

    private fun hmtx(data: ByteArray, hhea: ByteArray?, maxp: ByteArray?, xMins: IntArray): ByteArray {
        if (hhea == null || hhea.size < 36 || maxp == null || maxp.size < 6) throw FontFiles.Refused("font_unreadable", "The font is missing its metrics.")
        val metrics = ((hhea[34].toInt() and 0xFF) shl 8) or (hhea[35].toInt() and 0xFF)
        val glyphs = ((maxp[4].toInt() and 0xFF) shl 8) or (maxp[5].toInt() and 0xFF)
        if (metrics < 1 || metrics > glyphs || glyphs > xMins.size) throw FontFiles.Refused("font_unreadable", "The font's metrics don't match its glyphs.")
        val r = Reader(data)
        val flags = r.u8()
        val advances = IntArray(metrics) { r.u16() }
        val lsbs = IntArray(glyphs) { i ->
            if (i < metrics) (if (flags and 1 == 0) r.s16() else Int.MIN_VALUE) else Int.MIN_VALUE
        }
        for (i in metrics until glyphs) lsbs[i] = if (flags and 2 == 0) r.s16() else Int.MIN_VALUE
        val out = ByteBuffer.allocate(metrics * 4 + (glyphs - metrics) * 2)
        for (i in 0 until glyphs) {
            val lsb = if (lsbs[i] == Int.MIN_VALUE) xMins[i] else lsbs[i]
            if (i < metrics) out.putShort(advances[i].toShort())
            out.putShort(lsb.toShort())
        }
        return out.array()
    }
}

/** WOFF2's transformed glyf table, rebuilt into glyf and loca. */
internal object Glyf {
    class Rebuilt(val glyf: ByteArray, val loca: ByteArray, val xMins: IntArray, val longLoca: Boolean?)

    fun rebuild(data: ByteArray): Rebuilt {
        val h = Reader(data)
        h.skip(2)
        val options = h.u16()
        val glyphs = h.u16()
        val indexFormat = h.u16()
        val sizes = LongArray(7) { h.u32() }
        if (sizes.any { it > data.size }) throw FontFiles.Refused("font_unreadable", "This WOFF2 file's outlines are damaged.")
        val contours = h.sub(sizes[0].toInt())
        val points = h.sub(sizes[1].toInt())
        val flagStream = h.sub(sizes[2].toInt())
        val glyphStream = h.sub(sizes[3].toInt())
        val composite = h.sub(sizes[4].toInt())
        val bboxAll = h.sub(sizes[5].toInt())
        val bitmapSize = 4 * ((glyphs + 31) / 32)
        val bboxBitmap = bboxAll.bytes(bitmapSize)
        val instructions = h.sub(sizes[6].toInt())
        val overlap = if (options and 1 != 0) h.bytes((glyphs + 7) / 8) else null
        fun bit(map: ByteArray, i: Int) = (map[i shr 3].toInt() shr (7 - (i and 7))) and 1 == 1

        val out = ByteArrayOutputStream()
        val offsets = LongArray(glyphs + 1)
        val xMins = IntArray(glyphs)
        for (i in 0 until glyphs) {
            offsets[i] = out.size().toLong()
            val n = contours.s16()
            val hasBox = bit(bboxBitmap, i)
            val glyph = ByteArrayOutputStream()
            val g = java.io.DataOutputStream(glyph)
            when {
                n == 0 -> if (hasBox) throw FontFiles.Refused("font_unreadable", "This WOFF2 file's outlines are damaged.")
                n > 0 -> {
                    val ends = IntArray(n)
                    var total = 0
                    for (c in 0 until n) { total += points.u255(); ends[c] = total - 1 }
                    if (total > 65535) throw FontFiles.Refused("font_unreadable", "A glyph has too many points.")
                    val on = BooleanArray(total)
                    val xs = IntArray(total)
                    val ys = IntArray(total)
                    var x = 0
                    var y = 0
                    for (p in 0 until total) {
                        val raw = flagStream.u8()
                        on[p] = raw and 0x80 == 0
                        val (dx, dy) = triplet(raw and 0x7F, glyphStream)
                        x += dx; y += dy
                        xs[p] = x; ys[p] = y
                    }
                    val instructionLength = glyphStream.u255()
                    val code = instructions.bytes(instructionLength)
                    val box = if (hasBox) IntArray(4) { bboxAll.s16() }
                        else if (total == 0) IntArray(4)
                        else intArrayOf(xs.min(), ys.min(), xs.max(), ys.max())
                    xMins[i] = box[0]
                    g.writeShort(n); box.forEach { g.writeShort(it) }
                    ends.forEach { g.writeShort(it) }
                    g.writeShort(instructionLength); g.write(code)
                    writePoints(g, on, xs, ys, overlap != null && bit(overlap, i))
                }
                n == -1 -> {
                    if (!hasBox) throw FontFiles.Refused("font_unreadable", "This WOFF2 file's outlines are damaged.")
                    val box = IntArray(4) { bboxAll.s16() }
                    xMins[i] = box[0]
                    g.writeShort(-1); box.forEach { g.writeShort(it) }
                    var hasInstructions = false
                    do {
                        val flags = composite.u16()
                        g.writeShort(flags); g.writeShort(composite.u16())
                        var size = if (flags and 0x0001 != 0) 4 else 2
                        size += when {
                            flags and 0x0008 != 0 -> 2
                            flags and 0x0040 != 0 -> 4
                            flags and 0x0080 != 0 -> 8
                            else -> 0
                        }
                        g.write(composite.bytes(size))
                        if (flags and 0x0100 != 0) hasInstructions = true
                    } while (flags and 0x0020 != 0)
                    if (hasInstructions) {
                        val length = glyphStream.u255()
                        g.writeShort(length); g.write(instructions.bytes(length))
                    }
                }
                else -> throw FontFiles.Refused("font_unreadable", "This WOFF2 file's outlines are damaged.")
            }
            g.flush()
            out.write(glyph.toByteArray())
            while (out.size() % 4 != 0) out.write(0)
            if (out.size() > FontFiles.MAX_SFNT) throw FontFiles.Refused("font_too_large", "This font expands past 48 MB.")
        }
        offsets[glyphs] = out.size().toLong()
        val long = indexFormat != 0 || offsets[glyphs] / 2 > 0xFFFF
        val loca = ByteBuffer.allocate((glyphs + 1) * if (long) 4 else 2)
        for (o in offsets) if (long) loca.putInt(o.toInt()) else loca.putShort((o / 2).toInt().toShort())
        return Rebuilt(out.toByteArray(), loca.array(), xMins, if (long != (indexFormat != 0)) long else null)
    }

    private fun sign(flag: Int, value: Int) = if (flag and 1 != 0) value else -value

    private fun triplet(flag: Int, s: Reader): Pair<Int, Int> = when {
        flag < 10 -> 0 to sign(flag, ((flag and 14) shl 7) + s.u8())
        flag < 20 -> sign(flag, (((flag - 10) and 14) shl 7) + s.u8()) to 0
        flag < 84 -> {
            val b0 = flag - 20
            val b1 = s.u8()
            sign(flag, 1 + (b0 and 0x30) + (b1 shr 4)) to sign(flag shr 1, 1 + ((b0 and 0x0C) shl 2) + (b1 and 0x0F))
        }
        flag < 120 -> {
            val b0 = flag - 84
            val a = s.u8()
            val b = s.u8()
            sign(flag, 1 + ((b0 / 12) shl 8) + a) to sign(flag shr 1, 1 + (((b0 % 12) shr 2) shl 8) + b)
        }
        flag < 124 -> {
            val a = s.u8()
            val b = s.u8()
            val c = s.u8()
            sign(flag, (a shl 4) + (b shr 4)) to sign(flag shr 1, ((b and 0x0F) shl 8) + c)
        }
        else -> {
            val a = s.u16()
            val b = s.u16()
            sign(flag, a) to sign(flag shr 1, b)
        }
    }

    /** Points as TrueType stores them: a flag per point, then x and y deltas, each a byte when it fits. */
    private fun writePoints(g: java.io.DataOutputStream, on: BooleanArray, xs: IntArray, ys: IntArray, overlapFirst: Boolean) {
        val n = on.size
        val flags = IntArray(n)
        val xb = java.io.ByteArrayOutputStream()
        val yb = java.io.ByteArrayOutputStream()
        var px = 0
        var py = 0
        for (p in 0 until n) {
            var f = if (on[p]) 0x01 else 0
            if (p == 0 && overlapFirst) f = f or 0x40
            val dx = xs[p] - px
            val dy = ys[p] - py
            px = xs[p]; py = ys[p]
            when {
                dx == 0 -> f = f or 0x10
                dx in -255..255 -> { f = f or 0x02 or (if (dx > 0) 0x10 else 0); xb.write(kotlin.math.abs(dx)) }
                else -> { xb.write((dx shr 8) and 0xFF); xb.write(dx and 0xFF) }
            }
            when {
                dy == 0 -> f = f or 0x20
                dy in -255..255 -> { f = f or 0x04 or (if (dy > 0) 0x20 else 0); yb.write(kotlin.math.abs(dy)) }
                else -> { yb.write((dy shr 8) and 0xFF); yb.write(dy and 0xFF) }
            }
            flags[p] = f
        }
        var p = 0
        while (p < n) {
            var repeat = 0
            while (p + repeat + 1 < n && flags[p + repeat + 1] == flags[p] && repeat < 255) repeat++
            if (repeat > 0) { g.writeByte(flags[p] or 0x08); g.writeByte(repeat) } else g.writeByte(flags[p])
            p += repeat + 1
        }
        g.write(xb.toByteArray()); g.write(yb.toByteArray())
    }
}
