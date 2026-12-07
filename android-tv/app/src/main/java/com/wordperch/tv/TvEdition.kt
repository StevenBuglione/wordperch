package com.wordperch.tv

import org.json.JSONObject

internal data class TvWord(val left: String, val pivot: String, val right: String, val legacy: Int, val offset: Int, val spine: Int)
internal data class WordBlock(val start: Int, val offset: Int, val legacy: Int)
internal data class TvSection(val start: Int, val end: Int, val label: String, val title: String, val part: String,
    val frontMatter: Boolean, val teaser: String, val image: String, val spine: Int, val blocks: List<WordBlock>)
internal data class TvPerson(val name: String, val role: String, val bio: String, val image: String, val evidence: String)

internal class TvEdition(val id: String, val data: JSONObject) {
    val edition = data.getString("edition")
    val title = data.optString("title")
    val base = "/tv/editions/$id/$edition"
    val count = data.getInt("count")
    val hero = art(data.optString("hero"))
    val sections = data.getJSONArray("sections").let { rows -> (0 until rows.length()).map {
        val s = rows.getJSONObject(it)
        TvSection(s.getInt("start"), s.getInt("end"), s.getString("label"), s.getString("title"), s.optString("part"),
            s.optBoolean("frontMatter"), s.optString("teaser"), art(s.optString("image")), s.optInt("spine"),
            s.optJSONArray("blocks")?.let { blocks -> (0 until blocks.length()).map { index ->
                val block = blocks.getJSONObject(index)
                WordBlock(block.getInt("start"), block.getInt("offset"), block.getInt("legacy"))
            } } ?: listOf(WordBlock(s.getInt("start"), 0, 0)))
    } }
    val people = data.getJSONArray("people").let { rows -> (0 until rows.length()).map {
        val p = rows.getJSONObject(it)
        TvPerson(p.getString("name"), p.optString("role"), p.optString("bio"), art(p.getString("image")),
            p.optJSONArray("evidence")?.let { arr -> (0 until arr.length()).joinToString(" … ") { i -> arr.getString(i) } }.orEmpty())
    } }
    val position = data.optJSONObject("position") ?: JSONObject()
    val currentSection get() = sections.firstOrNull { it.spine == position.optInt("spine", -1) && it.label == position.optString("chapter") }
        ?: sections.firstOrNull { it.label == position.optString("chapter") }
        ?: sections.firstOrNull { !it.frontMatter } ?: sections.first()
    private fun art(name: String) = if (name.isEmpty()) "" else "$base/art/$name"
}
