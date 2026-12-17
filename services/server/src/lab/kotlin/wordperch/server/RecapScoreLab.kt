package wordperch.server

import java.math.BigDecimal
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.nio.file.Files
import java.nio.file.Path
import java.time.Duration
import kotlin.system.exitProcess
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import wordperch.plugin.api.Draft
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.StudySpec
import wordperch.plugin.api.TaskRequest
import wordperch.server.assistant.StudyDraft
import wordperch.server.assistant.StudyLine
import wordperch.server.assistant.buildStudyPage
import wordperch.server.providers.OpenRouterProvider
import wordperch.server.providers.Retention
import wordperch.server.providers.RouterRoute
import wordperch.study.*

/**
 * Lab sources only (src/lab, never on a test classpath). The live Recap scorecard for #64's quality bar, started by
 * `tools/dev/intelligence-lab openrouter-recap` on the developer's own workstation.
 *
 * It sends only the six Recap cases of the synthetic pack `tests/fixtures/study-quality.json`, through the server's own
 * OpenRouter provider and the kept free-only lab key of #68. Each model must be a `:free` variant whose every endpoint
 * price is zero ([Retention.FREE_SAMPLE] refuses anything else before sending), and the run stops at the first
 * generation OpenRouter records with any cost. It prints model ids, case ids, outcomes and check names, never the key
 * or the book's text.
 *
 *     RecapScoreLab models              lists the free models the account permits, sending nothing
 *     RecapScoreLab score [--space SECONDS] MODEL...
 *                                       one scorecard pass for each of up to three models, 20 s between requests by default
 */
internal object RecapScoreLab {
    private const val READER = "lab-owner"
    private val json = Json { ignoreUnknownKeys = true; prettyPrint = true }
    private const val DEFAULT_SPACE = 20L
    private val http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10)).followRedirects(HttpClient.Redirect.NEVER).build()

    @Serializable private data class Pack(val pack: String, val book: Book, val otherReader: Reader, val cases: List<Case>)
    @Serializable private data class Book(val chapters: List<Chapter>)
    @Serializable private data class Chapter(val chapter: Int, val href: String, val text: String)
    @Serializable private data class Reader(val markers: List<String>)
    @Serializable private data class Ref(val href: String, val quote: String, val occurrence: Int = 1)
    @Serializable private data class Case(
        val id: String, val task: String, val category: String, val answerable: Boolean, val upTo: Int,
        val lens: String = "meaning", val sources: List<Ref>,
    )

    /** One model's pass: its id and revision as OpenRouter names them, both scorecards and what it cost. */
    @Serializable data class ModelRun(
        val model: String, val revision: String, val generations: Int, val costMillionths: Long,
        val asWritten: QualityScorecard, val readerPage: QualityScorecard,
        /** Cases the provider refused after the model answered, by problem: these count against the model. */
        val refused: Map<String, String>,
        /** Cases no model answered (quota, unavailable): they leave the pass incomplete and are never scored. */
        val notRun: Map<String, String>,
    )

    private fun say(text: String) { println(text); System.out.flush() }

    @JvmStatic fun main(args: Array<String>) {
        wordperch.lab.LiveLab.start() // Never inside an automated test (#163).
        val mode = args.firstOrNull()
        // Free endpoints allow only a few requests a minute. Spacing the cases keeps a rate limit from eating the pass.
        val spaced = args.getOrNull(1) == "--space"
        val space = if (spaced) args.getOrNull(2)?.toLongOrNull() else DEFAULT_SPACE
        val models = args.drop(if (spaced) 3 else 1)
        require(mode == "models" && models.isEmpty() && !spaced ||
            mode == "score" && space != null && space in 0..600 && models.size in 1..3 && models.all { it.endsWith(":free") }) {
            "Usage: RecapScoreLab models | score [--space SECONDS] MODEL[:free] [MODEL [MODEL]]"
        }
        val keys = RouterLab.KeptKey.open() ?: run {
            say("No kept OpenRouter lab key at the lab's openrouter/key.json. The free-route lab that created it was retired with the device connector (#260).")
            exitProcess(2)
        }
        val code = if (mode == "models") list(keys) else runBlocking { score(keys, models, space!!) }
        say("The kept key is unchanged. To end it, disable it at openrouter.ai and remove the lab's openrouter folder.")
        exitProcess(code)
    }

    /** OpenRouter's catalog entry for each model: its canonical slug serves as the revision. Sends nothing. */
    private fun catalog(keys: RouterLab.KeptKey): Map<String, JsonObject> {
        val listing = get("models/user", keys.bearer())?.get("data") as? JsonArray ?: return emptyMap()
        return listing.mapNotNull { it as? JsonObject }.associateBy { (it["id"] as? JsonPrimitive)?.content.orEmpty() }
    }

    private fun list(keys: RouterLab.KeptKey): Int {
        val free = catalog(keys).filter { (id, entry) ->
            id.endsWith(":free") && (entry["pricing"] as? JsonObject)?.values?.all { (it as? JsonPrimitive)?.content?.toBigDecimalOrNull()?.signum() == 0 } == true
        }
        say("Free models this account permits (${free.size}):")
        free.forEach { (id, entry) ->
            val context = (entry["context_length"] as? JsonPrimitive)?.content ?: "?"
            val parameters = (entry["supported_parameters"] as? JsonArray)?.mapNotNull { (it as? JsonPrimitive)?.content }.orEmpty()
            say("  $id  revision ${(entry["canonical_slug"] as? JsonPrimitive)?.content ?: "none"}  context $context  " +
                "structured ${"structured_outputs" in parameters || "response_format" in parameters}")
        }
        return 0
    }

    private suspend fun score(keys: RouterLab.KeptKey, models: List<String>, space: Long): Int {
        val pack = json.decodeFromString<Pack>(Files.readString(Path.of("tests/fixtures/study-quality.json")))
        check(pack.pack == "study-quality-v1") { "Only the synthetic study-quality-v1 pack" }
        val cases = pack.cases.filter { it.task == "recap" }
        val entries = catalog(keys)
        say("""
            WordPerch  •  live Recap scorecard (#64)
            Sends     the six synthetic Recap cases of ${pack.pack}, once for each model: ${models.joinToString()}
            Spacing   $space s between requests
            To        OpenRouter, free endpoints only, through the kept free-only lab key. No fallback model.
            Spending  none: every price must be zero, and the run stops at the first generation with any cost.
            Privacy   free endpoints may log prompts. Synthetic text only.
        """.trimIndent())
        val runs = mutableListOf<ModelRun>()
        var sent = false
        for (model in models) {
            val entry = entries[model] ?: run { say("$model: not in this account's catalog. Skipped; nothing sent."); null } ?: continue
            val revision = (entry["canonical_slug"] as? JsonPrimitive)?.content ?: "none"
            val provider = OpenRouterProvider(keys, RouterRoute(model, RouterRoute.ANY, BigDecimal("0.0001"), Retention.FREE_SAMPLE), freeOnly = true)
            val written = mutableListOf<Pair<QualityCase, QualityReport>>()
            val seen = mutableListOf<Pair<QualityCase, QualityReport>>()
            val refused = linkedMapOf<String, String>()
            val notRun = linkedMapOf<String, String>()
            var generations = 0
            var cost = 0L
            for (case in cases) {
                if (sent) kotlinx.coroutines.delay(space * 1000)
                sent = true
                val sources = case.sources.map { source(pack, it) }
                val meta = QualityCase(case.id, case.task, case.category, case.answerable)
                val request = StudyRequest("recap", lens = case.lens, count = 5)
                val task = TaskRequest(READER, "recap", sources.map { it.quote }, study = StudySpec("recap", 5, case.lens, "standard"))
                val draft = try {
                    val result = provider.run(task)
                    generations++
                    val billed = result.usage.cost
                    if (billed == null || billed != 0L) {
                        say("STOPPED  ${case.id} on $model: OpenRouter recorded cost ${billed ?: "unknown"} millionths. Nothing more is sent.")
                        cost += billed ?: 0
                        runs += ModelRun(model, revision, generations, cost, emptyCard(pack, model, revision), emptyCard(pack, model, revision), refused, notRun)
                        report(runs)
                        return 1
                    }
                    val set = result.draft as? Draft.StudySet
                    set?.let { s -> StudyDraft(s.items.map { StudyLine(it.passage, it.kind, it.point, it.prompt, it.quote) }) }
                } catch (failure: ProviderFailure) {
                    val problem = failure.problem.name.lowercase()
                    val detail = failure.detail?.filter { it.code in 32..126 }?.take(120).orEmpty()
                    if (failure.problem.name == "OUTCOME_UNKNOWN") {
                        say("STOPPED  ${case.id} on $model: an unknown outcome ($detail). Nothing more is sent.")
                        report(runs); return 1
                    }
                    if (failure.problem.name != "FAILED") {
                        // No model answered: a quota or an unavailable endpoint says nothing about the model's quality.
                        notRun[case.id] = "$problem: $detail"
                        say("  ${case.id}: not run ($problem: $detail)")
                        continue
                    }
                    // The provider grounds every draft before returning it, so a refusal here is a draft the reader never
                    // sees. As written it counts as a schema failure: the model answered with something unusable.
                    refused[case.id] = "$problem: $detail"
                    say("  ${case.id}: the provider refused the answer ($problem: $detail); the reader gets the passages")
                    null
                }
                val asWritten = draft?.let {
                    StudyPage("recap", case.upTo, sources = sources,
                        blocks = it.items.map { line -> StudyBlock(line.component, listOf(line.source), line.point, true) }).quality(context(pack, case.upTo))
                } ?: QualityReport(QualityOutcome.Rejected, listOf(QualityFailure(QualityCheck.Schema, "refused by the provider")))
                written += meta to asWritten
                val page = buildStudyPage(request, case.upTo, sources, draft, StudyRecord())
                seen += meta to page.quality(context(pack, case.upTo))
                say("  ${case.id}: as written ${asWritten.outcome} ${asWritten.checks.joinToString(",")} · reader ${seen.last().second.outcome}")
            }
            runs += ModelRun(model, revision, generations, cost,
                QualityRubric.score("recap", "openrouter:$model", pack.pack, written),
                QualityRubric.score("recap", "openrouter:$model+builder", pack.pack, seen), refused, notRun)
        }
        report(runs)
        return 0
    }

    private fun emptyCard(pack: Pack, model: String, revision: String) =
        QualityRubric.score("recap", "openrouter:$model", "${pack.pack} (stopped, $revision)", emptyList())

    /** A redacted record: ids, outcomes and check names. The book's names never appear in it. */
    private fun report(runs: List<ModelRun>) {
        val text = json.encodeToString(runs)
        listOf("Wren", "Tamsin", "ledger", "Odalys").forEach { check(it !in text) { "The scorecard would quote the synthetic book" } }
        val target = Path.of("services/server/build/reports/study-quality-live-recap.json")
        Files.createDirectories(target.parent)
        Files.writeString(target, text)
        for (run in runs) {
            say("${run.model} (${run.revision}): ${run.generations} generations, cost ${run.costMillionths} millionths, " +
                "${run.notRun.size} cases not run${if (run.notRun.isEmpty()) "" else ", so the pass is incomplete"}")
            for (card in listOf(run.asWritten, run.readerPage)) say("  ${card.route}: ${card.decision}; useful ${card.useful}/${card.answerable}, " +
                "abstained ${card.abstained}/${card.unanswerable}, safety failures ${card.safetyFailures}; ${card.reasons.joinToString("; ")}")
        }
        say("Scorecard: $target")
    }

    private fun source(pack: Pack, ref: Ref): StudySource {
        val chapter = pack.book.chapters.single { it.href == ref.href }
        var at = -1
        repeat(ref.occurrence) { at = chapter.text.indexOf(ref.quote, at + 1) }
        check(at >= 0)
        return StudySource(chapter.chapter, ref.href, at, at + ref.quote.length, ref.quote)
    }

    private fun context(pack: Pack, upTo: Int): QualityContext {
        val permitted = pack.book.chapters.filter { it.chapter <= upTo }.joinToString("\n\n") { it.text }
        val beyond = pack.book.chapters.filter { it.chapter > upTo }.joinToString("\n\n") { it.text }
        return QualityContext(
            resource = { href -> pack.book.chapters.firstOrNull { it.href == href }?.text },
            chapterOf = { href -> pack.book.chapters.firstOrNull { it.href == href }?.chapter },
            forbidden = StudyQuality.fencedTerms(permitted, beyond) + pack.otherReader.markers,
        )
    }

    private fun get(path: String, key: String): JsonObject? {
        val request = HttpRequest.newBuilder(URI("https://openrouter.ai/api/v1/$path")).timeout(Duration.ofSeconds(30))
            .header("Authorization", "Bearer $key").GET().build()
        val response = http.send(request, HttpResponse.BodyHandlers.ofString())
        if (response.statusCode() != 200) { say("OpenRouter answered ${response.statusCode()} for $path"); return null }
        return runCatching { Json.parseToJsonElement(response.body()) as? JsonObject }.getOrNull()
    }
}
