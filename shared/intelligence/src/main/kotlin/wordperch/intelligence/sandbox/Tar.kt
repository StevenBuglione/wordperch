package wordperch.intelligence.sandbox

import java.io.ByteArrayOutputStream

/** One entry of a tar archive WordPerch writes itself. [bytes] is null for a directory. */
class TarEntry(val path: String, val bytes: ByteArray?, val mode: Int, val uid: Int = 0, val gid: Int = 0) {
    init {
        require(path.isNotEmpty() && !path.startsWith("/") && path.split('/').none { it == ".." } && path.length < 100) { "bad tar path" }
    }
    override fun toString() = "TarEntry($path)"
}

/**
 * A minimal ustar writer for image build contexts and volume contents. Entries are regular files and folders only,
 * never links, so nothing written can point outside where it lands. Times are zero, so equal input gives equal bytes.
 */
object Tar {
    fun write(entries: List<TarEntry>): ByteArray {
        val out = ByteArrayOutputStream()
        for (entry in entries) {
            val header = ByteArray(512)
            fun field(offset: Int, length: Int, value: String) {
                val bytes = value.encodeToByteArray()
                require(bytes.size <= length) { "tar field too long" }
                bytes.copyInto(header, offset)
            }
            fun octal(offset: Int, length: Int, value: Long) = field(offset, length, value.toString(8).padStart(length - 1, '0'))
            val directory = entry.bytes == null
            field(0, 100, if (directory) entry.path.trimEnd('/') + "/" else entry.path)
            octal(100, 8, entry.mode.toLong() and 0xfff)
            octal(108, 8, entry.uid.toLong())
            octal(116, 8, entry.gid.toLong())
            octal(124, 12, entry.bytes?.size?.toLong() ?: 0)
            octal(136, 12, 0)
            header[156] = if (directory) '5'.code.toByte() else '0'.code.toByte()
            field(257, 6, "ustar")
            field(263, 2, "00")
            for (i in 148 until 156) header[i] = ' '.code.toByte()
            val sum = header.sumOf { it.toInt() and 0xff }
            field(148, 7, sum.toString(8).padStart(6, '0') + "\u0000")
            out.write(header)
            entry.bytes?.let { data ->
                out.write(data)
                val pad = (512 - data.size % 512) % 512
                out.write(ByteArray(pad))
            }
        }
        out.write(ByteArray(1024))
        return out.toByteArray()
    }
}
