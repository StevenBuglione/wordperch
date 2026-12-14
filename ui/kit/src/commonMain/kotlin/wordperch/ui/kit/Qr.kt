package wordperch.ui.kit

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import kotlin.math.abs
import kotlin.math.floor

/**
 * A QR code (ISO/IEC 18004: byte mode, error correction M, versions 1 to 10), drawn here so a
 * pairing address never goes to an outside service. The same encoder as the web app's qr-svg.ts.
 */
class QrMatrix(val size: Int, private val modules: BooleanArray) {
    operator fun get(row: Int, col: Int) = modules[row * size + col]
}

private class QrVersion(val version: Int, val ecPerBlock: Int, val blocks: List<Pair<Int, Int>>, val alignment: List<Int>) {
    val dataCodewords = blocks.sumOf { it.first * it.second }
}

private val versions = listOf(
    QrVersion(1, 10, listOf(1 to 16), listOf()),
    QrVersion(2, 16, listOf(1 to 28), listOf(6, 18)),
    QrVersion(3, 26, listOf(1 to 44), listOf(6, 22)),
    QrVersion(4, 18, listOf(2 to 32), listOf(6, 26)),
    QrVersion(5, 24, listOf(2 to 43), listOf(6, 30)),
    QrVersion(6, 16, listOf(4 to 27), listOf(6, 34)),
    QrVersion(7, 18, listOf(4 to 31), listOf(6, 22, 38)),
    QrVersion(8, 22, listOf(2 to 38, 2 to 39), listOf(6, 24, 42)),
    QrVersion(9, 22, listOf(3 to 36, 2 to 37), listOf(6, 26, 46)),
    QrVersion(10, 26, listOf(4 to 43, 1 to 44), listOf(6, 28, 50)),
)

private val gfExp = IntArray(512)
private val gfLog = IntArray(256)

private fun gfReady() {
    if (gfExp[1] != 0) return
    var value = 1
    for (i in 0 until 255) {
        gfExp[i] = value
        gfLog[value] = i
        value = value shl 1
        if (value and 0x100 != 0) value = value xor 0x11d
    }
    for (i in 255 until 512) gfExp[i] = gfExp[i - 255]
}

private fun gfMul(a: Int, b: Int) = if (a == 0 || b == 0) 0 else gfExp[gfLog[a] + gfLog[b]]

private fun rsRemainder(data: IntArray, ecCount: Int): IntArray {
    var gen = intArrayOf(1)
    for (i in 0 until ecCount) {
        val next = IntArray(gen.size + 1)
        for (j in gen.indices) {
            next[j] = next[j] xor gen[j]
            next[j + 1] = next[j + 1] xor gfMul(gen[j], gfExp[i])
        }
        gen = next
    }
    val rem = IntArray(ecCount)
    for (byte in data) {
        val factor = byte xor rem[0]
        for (i in 0 until ecCount - 1) rem[i] = rem[i + 1]
        rem[ecCount - 1] = 0
        if (factor != 0) for (i in 0 until ecCount) rem[i] = rem[i] xor gfMul(gen[i + 1], factor)
    }
    return rem
}

private fun bch(value: Int, bits: Int, generator: Int): Int {
    var rem = value shl bits
    val top = 1 shl bits
    for (shift in 16 downTo 0) if (rem and (top shl shift) != 0) rem = rem xor (generator shl shift)
    return rem
}

private fun formatBits(mask: Int): Int = (((mask and 7) shl 10) or bch(mask and 7, 10, 0x537)) xor 0x5412

private fun codewords(bytes: ByteArray, spec: QrVersion): IntArray {
    val bits = ArrayList<Int>()
    fun push(value: Int, width: Int) { for (i in width - 1 downTo 0) bits += (value ushr i) and 1 }
    push(0b0100, 4)
    push(bytes.size, if (spec.version <= 9) 8 else 16)
    for (b in bytes) push(b.toInt() and 0xff, 8)
    val total = spec.dataCodewords * 8
    var n = 0
    while (n < 4 && bits.size < total) { bits += 0; n++ }
    while (bits.size % 8 != 0) bits += 0
    val data = IntArray(spec.dataCodewords)
    var out = 0
    for (i in bits.indices step 8) data[out++] = (0 until 8).fold(0) { acc, b -> (acc shl 1) or bits[i + b] }
    var pad = 0
    while (out < data.size) data[out++] = if (pad++ % 2 == 0) 0xec else 0x11
    val dataBlocks = ArrayList<IntArray>()
    var offset = 0
    for ((count, length) in spec.blocks) repeat(count) {
        dataBlocks += data.copyOfRange(offset, offset + length)
        offset += length
    }
    val ecBlocks = dataBlocks.map { rsRemainder(it, spec.ecPerBlock) }
    val result = ArrayList<Int>()
    for (i in 0 until dataBlocks.maxOf { it.size }) for (block in dataBlocks) if (i < block.size) result += block[i]
    for (i in 0 until spec.ecPerBlock) for (block in ecBlocks) result += block[i]
    return result.toIntArray()
}

private fun masked(mask: Int, r: Int, c: Int): Boolean = when (mask) {
    0 -> (r + c) % 2 == 0
    1 -> r % 2 == 0
    2 -> c % 3 == 0
    3 -> (r + c) % 3 == 0
    4 -> (r / 2 + c / 3) % 2 == 0
    5 -> (r * c) % 2 + (r * c) % 3 == 0
    6 -> ((r * c) % 2 + (r * c) % 3) % 2 == 0
    else -> ((r + c) % 2 + (r * c) % 3) % 2 == 0
}

private fun penalty(m: BooleanArray, size: Int): Int {
    var score = 0
    fun at(r: Int, c: Int) = m[r * size + c]
    for (horizontal in listOf(true, false)) for (a in 0 until size) {
        var run = 1
        for (b in 1 until size) {
            val same = if (horizontal) at(a, b) == at(a, b - 1) else at(b, a) == at(b - 1, a)
            if (same) run++ else { if (run >= 5) score += run - 2; run = 1 }
        }
        if (run >= 5) score += run - 2
    }
    for (r in 0 until size - 1) for (c in 0 until size - 1) {
        val v = at(r, c)
        if (v == at(r, c + 1) && v == at(r + 1, c) && v == at(r + 1, c + 1)) score += 3
    }
    val pa = booleanArrayOf(true, false, true, true, true, false, true, false, false, false, false)
    val pb = booleanArrayOf(false, false, false, false, true, false, true, true, true, false, true)
    for (horizontal in listOf(true, false)) for (a in 0 until size) for (b in 0..size - 11) {
        var ma = true
        var mb = true
        for (i in 0 until 11) {
            val v = if (horizontal) at(a, b + i) else at(b + i, a)
            if (v != pa[i]) ma = false
            if (v != pb[i]) mb = false
        }
        if (ma || mb) score += 40
    }
    val percent = m.count { it } * 100.0 / (size * size)
    score += floor(abs(percent - 50) / 5).toInt() * 10
    return score
}

fun qrMatrix(text: String): QrMatrix {
    gfReady()
    val bytes = text.encodeToByteArray()
    val spec = versions.firstOrNull { 4 + (if (it.version <= 9) 8 else 16) + bytes.size * 8 <= it.dataCodewords * 8 }
        ?: throw IllegalArgumentException("QR payload too long (${bytes.size} bytes)") // i18n-ignore: developer error
    val size = 17 + 4 * spec.version
    val words = codewords(bytes, spec)
    val base = BooleanArray(size * size)
    val func = BooleanArray(size * size)
    fun set(r: Int, c: Int, dark: Boolean) {
        if (r !in 0 until size || c !in 0 until size) return
        base[r * size + c] = dark
        func[r * size + c] = true
    }
    for ((top, left) in listOf(0 to 0, 0 to size - 7, size - 7 to 0)) {
        for (dr in -1..7) for (dc in -1..7) {
            val d = maxOf(abs(dr - 3), abs(dc - 3))
            set(top + dr, left + dc, d != 2 && d != 4)
        }
    }
    for (i in 8 until size - 8) { set(6, i, i % 2 == 0); set(i, 6, i % 2 == 0) }
    val centers = spec.alignment
    for (i in centers.indices) for (j in centers.indices) {
        if ((i == 0 && j == 0) || (i == 0 && j == centers.lastIndex) || (i == centers.lastIndex && j == 0)) continue
        for (dr in -2..2) for (dc in -2..2) set(centers[i] + dr, centers[j] + dc, maxOf(abs(dr), abs(dc)) != 1)
    }
    for (i in 0..8) if (i != 6) { func[8 * size + i] = true; func[i * size + 8] = true }
    for (i in size - 8 until size) { func[8 * size + i] = true; func[i * size + 8] = true }
    if (spec.version >= 7) {
        val bits = (spec.version shl 12) or bch(spec.version, 12, 0x1f25)
        for (i in 0 until 18) {
            val dark = (bits ushr i) and 1 == 1
            set(size - 11 + i % 3, i / 3, dark)
            set(i / 3, size - 11 + i % 3, dark)
        }
    }
    var bit = 0
    var upward = true
    var col = size - 1
    while (col >= 1) {
        if (col == 6) col = 5
        for (step in 0 until size) {
            val row = if (upward) size - 1 - step else step
            for (dx in 0..1) {
                val idx = row * size + col - dx
                if (func[idx]) continue
                base[idx] = bit < words.size * 8 && (words[bit ushr 3] ushr (7 - (bit and 7))) and 1 == 1
                bit++
            }
        }
        upward = !upward
        col -= 2
    }
    fun writeFormat(grid: BooleanArray, mask: Int) {
        val bits = formatBits(mask)
        fun put(r: Int, c: Int, i: Int) { grid[r * size + c] = (bits ushr i) and 1 == 1 }
        for (i in 0..5) put(8, i, 14 - i)
        put(8, 7, 8); put(8, 8, 7); put(7, 8, 6)
        for (i in 0..5) put(5 - i, 8, 5 - i)
        for (i in 0..6) put(size - 1 - i, 8, 14 - i)
        grid[(size - 8) * size + 8] = true
        for (i in 0..7) put(8, size - 8 + i, 7 - i)
    }
    var best = base
    var bestScore = Int.MAX_VALUE
    for (mask in 0 until 8) {
        val candidate = base.copyOf()
        for (r in 0 until size) for (c in 0 until size) {
            val idx = r * size + c
            if (!func[idx] && masked(mask, r, c)) candidate[idx] = !candidate[idx]
        }
        writeFormat(candidate, mask)
        val score = penalty(candidate, size)
        if (score < bestScore) { bestScore = score; best = candidate }
    }
    return QrMatrix(size, best)
}

/** Draws [text] as a QR code filling the modifier's square, dark modules on a transparent ground. */
@Composable
fun WpQrCode(text: String, description: String, modifier: Modifier = Modifier, color: Color = Color(0xFF0B0B0C)) {
    val matrix = remember(text) { runCatching { qrMatrix(text) }.getOrNull() } ?: return
    Canvas(modifier.semantics { contentDescription = description }) {
        val cell = minOf(size.width, size.height) / matrix.size
        for (r in 0 until matrix.size) {
            var c = 0
            while (c < matrix.size) {
                if (!matrix[r, c]) { c++; continue }
                val start = c
                while (c < matrix.size && matrix[r, c]) c++
                // A hair of overlap keeps the modules from showing seams when scaled.
                drawRect(color, Offset(start * cell, r * cell), Size((c - start) * cell + 0.5f, cell + 0.5f))
            }
        }
    }
}
