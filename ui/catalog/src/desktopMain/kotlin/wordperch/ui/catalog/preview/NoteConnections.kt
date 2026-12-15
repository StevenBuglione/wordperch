package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.input.key.*
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.*
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*


private val ignored = setOf("what","with","this","that","then","about","from","into","have","they","there",
    "them","after","before","will","which","would","their","when","chapter","note","notes","your","only",
    "does","were","more","than","could","should","where","these","some","each","also","very","through",
    "first","again","because","other","made","every","another","must","just","being","under","over")
private val token = Regex("[\\p{L}\\p{N}]+")
private fun JournalPage.terms(): Set<String> {
    val writing = listOf(heading.text.toString(),source) + topics +
        order.filter { it.writable && it.kind!="Heading" }.map { it.text.text.toString() }
    return token.findAll(writing.joinToString(" ").lowercase()).map { it.value }
        .filter { it.length>=4 && it !in ignored }.toSet()
}

internal class Match(val page: JournalPage,val reason: String, val score: Int)

/** Transparent lexical matches only. Don't imply a model has evaluated any evidence. */
internal fun Journal.matches(): List<Match> {
    val p=current
    val terms=p.terms()
    if (terms.isEmpty()) return emptyList()
    val candidates=library.filter { it!==p && it !in p.links }
    return candidates.mapNotNull { other ->
        val shared=terms.intersect(other.terms())
        val topics=other.topics.filter { it.lowercase() in terms }
        if (shared.isEmpty() && topics.isEmpty()) return@mapNotNull null
        val reason=if(topics.isNotEmpty()) "Shared topic · "+topics.joinToString(", ")
            else "Both mention "+shared.take(3).joinToString(", ")
        Match(other,reason,shared.size + topics.size*3)
    }.sortedByDescending { it.score }
}

internal class ConnectionPlan(val page: JournalPage,val options: List<Match>) {
    var match by mutableStateOf(options.firstOrNull())
    var link by mutableStateOf(true)
    var tag by mutableStateOf(true)
    var applied by mutableStateOf(false)
    private var linked: JournalPage? = null
    private var added: String? = null
    val topic get() = match?.page?.topics?.firstOrNull { it !in page.topics }
    val possible get() = match!=null && (link || tag && topic!=null)
    fun toggle() {
        if (applied) {
            linked?.let { target ->
                if (page.order.none { it.linked===target || it.research?.sources?.contains(target)==true })
                    page.links.remove(target)
            }
            added?.let { page.extraTags.remove(it) }
            linked=null
            added=null
            applied=false
        } else if (possible) {
            val target=match?.page ?: return
            if (link && target !in page.links) {
                linked=target
                page.links.add(target)
            }
            if (tag) topic?.let { added=it; page.extraTags.add(it) }
            applied=true
        }
    }
}

@Composable
internal fun OrganizePanel(n: Journal) {
    val p=n.current
    val plan=remember(p) { n.connections() }
    val match=plan.match
    WpText(p.name,26f,ink,book=true)
    val query=rememberTextFieldState()
    if (match==null) Prose("No shared terms yet. Search for a page to connect by hand.")
    else {
        ThreadTitle(match.reason,15,color=gold)
        val target=match.page
        Quote(target.name,target.text.text.toString().ifBlank { target.source })
        if (plan.applied) {
            Prose("Updated this page. Your writing is unchanged.")
            ChoicePill("Undo changes") { plan.toggle() }
            Link(WpIcons.check,"Done") { n.panel=null }
            return
        }
        Option("Link the two notes","Show a backlink on the other page",selected=plan.link) { plan.link=!plan.link }
        plan.topic?.let { name ->
            Option("Add the tag",name,selected=plan.tag) { plan.tag=!plan.tag }
        }
        if (plan.possible) ChoicePill("Apply selected",solid=true) { plan.toggle() }
    }
    Section("Other pages")
    Field(query,"Find another note")
    val choices=if (query.text.isBlank()) plan.options else n.library.filter { it!==p && it !in p.links &&
        it.searchable().any { value -> value.contains(query.text.trim(),true) } }.map { Match(it,it.location,0) }
    for (candidate in choices.filter { it.page!==match?.page }.take(6)) {
        Option(candidate.page.name,candidate.reason,WpIcons.link) { plan.match=candidate }
    }
}
