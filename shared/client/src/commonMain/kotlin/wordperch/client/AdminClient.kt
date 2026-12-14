package wordperch.client

import io.ktor.client.call.body
import io.ktor.client.request.HttpRequestBuilder
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.request
import io.ktor.client.request.parameter
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.URLBuilder
import io.ktor.http.contentType
import io.ktor.http.encodeURLParameter
import io.ktor.http.isSuccess
import io.ktor.http.takeFrom

/*
 * First-run setup and the server's admin, for its owner. The owner's session is its own HttpOnly
 * cookie, separate from a reader's; in a browser the page never sees it. Every change carries the
 * server's own origin, which the server checks.
 */

/** Claims an unclaimed server, or signs the owner back in with a recovery code. */
suspend fun WordPerchClient.claim(name: String, code: String) {
    change(HttpMethod.Post, "api/v2/setup/claim") { json(ClaimRequest(name.trim(), code.trim())) }.expect<Unit>()
}

suspend fun WordPerchClient.capabilities(): Capabilities = http.get("api/v2/capabilities").expect()

/** Who this session is, reader or owner; null when it is neither. */
suspend fun WordPerchClient.identity(): SessionIdentity? {
    val response = http.get("api/v2/me")
    return if (response.status.isSuccess()) response.body() else null
}

/** The admin overview; it answers only the owner, so it also tells whether this is the owner. */
suspend fun WordPerchClient.adminOverview(): AdminOverview = http.get("api/v2/admin/overview").expect()

suspend fun WordPerchClient.agentRuntime(): AgentRuntimeStatus = http.get("api/v2/admin/agent-runtime").expect()

/** Switches [program] back to the image kept from its last update (#177). Refused with the server's reason in words. */
suspend fun WordPerchClient.rollBackAgentImage(program: String): AgentRolledBack {
    val response = change(HttpMethod.Post, "api/v2/admin/agent-runtime/$program/rollback") {}
    if (response.status.value == 409) {
        val detail = runCatching { response.body<kotlinx.serialization.json.JsonObject>()["message"]?.let {
            (it as kotlinx.serialization.json.JsonPrimitive).content } }.getOrNull()
        throw AgentRollbackRefused(detail ?: "There is nothing to roll back to.")
    }
    return response.expect()
}

suspend fun WordPerchClient.configureLibrary(origin: String, authKey: String): LibraryConfigured =
    change(HttpMethod.Post, "api/v2/admin/library") { json(LibraryConfiguration(origin.trim(), authKey.trim())) }.expect()

/** Checks a new Kavita before switching to it; the current library stays active. */
suspend fun WordPerchClient.previewReplacement(origin: String, authKey: String): SourceReplacementPreview =
    change(HttpMethod.Post, "api/v2/admin/library/replacement/preview") { json(LibraryConfiguration(origin.trim(), authKey.trim())) }.expect()

suspend fun WordPerchClient.activateReplacement(reviewId: String, authKey: String): SourceReplacementResult =
    change(HttpMethod.Post, "api/v2/admin/library/replacement/activate") { json(SourceReplacementInput(reviewId, authKey.trim())) }.expect()

/** Every library in the owner's order, the one readers sign in to first, and the kinds that can be added (#186). */
suspend fun WordPerchClient.adminLibraries(): AdminLibraries = http.get("api/v2/admin/libraries").expect()

/** Adds a library beside the first, last in the order. The server checks that it answers before it is added. */
suspend fun WordPerchClient.addLibrary(library: NewLibrary): AdminLibraries =
    change(HttpMethod.Post, "api/v2/admin/libraries") { json(library) }.expect()

/** Puts the libraries beside the first in [ids]' order; the first library stays first. */
suspend fun WordPerchClient.orderLibraries(ids: List<String>): AdminLibraries =
    change(HttpMethod.Put, "api/v2/admin/libraries/order") { json(LibraryOrder(ids)) }.expect()

suspend fun WordPerchClient.enableLibrary(id: String, enabled: Boolean): AdminLibraries =
    change(HttpMethod.Put, "api/v2/admin/libraries/${id.encodeURLParameter()}") { json(LibraryChange(enabled = enabled)) }.expect()

/** Whether readers link their own accounts on a library whose kind has them. Their links stay when this is turned off. */
suspend fun WordPerchClient.setReaderAccounts(id: String, on: Boolean): AdminLibraries =
    change(HttpMethod.Put, "api/v2/admin/libraries/${id.encodeURLParameter()}") { json(LibraryChange(readerAccounts = on)) }.expect()

/** Takes a library off the list. What readers made with its books stays, and adding the same place again brings it back. */
suspend fun WordPerchClient.removeLibrary(id: String): AdminLibraries =
    change(HttpMethod.Delete, "api/v2/admin/libraries/${id.encodeURLParameter()}").expect()

/** Books that may be one work in several libraries: automatic links, likely pairs and the owner's decisions (#187). */
suspend fun WordPerchClient.workMatches(): WorkMatches = http.get("api/v2/admin/works/matches").expect()

/** Splits a copy that joined [work] by itself into a work of its own; the two are then recorded as different books. */
suspend fun WordPerchClient.splitWorkCopy(work: String, copy: String): WorkSplit =
    change(HttpMethod.Post, "api/v2/admin/works/${work.encodeURLParameter()}/copies/${copy.encodeURLParameter()}/split").expect()

/** Records that works [a] and [b] are different books, so they are never suggested as one again. */
suspend fun WordPerchClient.decideDifferentWorks(a: String, b: String): Unit =
    change(HttpMethod.Post, "api/v2/admin/works/decisions") { json(WorkPair(a, b)) }.expect()

/** Takes back the decision about [a] and [b]. */
suspend fun WordPerchClient.reverseWorkDecision(a: String, b: String): Unit =
    change(HttpMethod.Delete, "api/v2/admin/works/decisions/${a.encodeURLParameter()}/${b.encodeURLParameter()}").expect()

suspend fun WordPerchClient.adminReaders(): AdminReaders = http.get("api/v2/admin/readers").expect()

/** A one-time invitation for the Kavita user [upstreamName]. */
/** Where the household's setup stands (#76). */
suspend fun WordPerchClient.setupProgress(): SetupProgress = http.get("api/v2/admin/setup").expect()

/** Skips a setup step, marks Preview done, takes a skipped step back up ("resume"), or finishes setup ("dismiss"). */
suspend fun WordPerchClient.changeSetup(step: String?, action: String): SetupProgress =
    change(HttpMethod.Post, "api/v2/admin/setup") { json(SetupChange(step, action)) }.expect()

suspend fun WordPerchClient.inviteReader(upstreamName: String): ReaderInvitation =
    change(HttpMethod.Post, "api/v2/admin/reader-invitations") { json(InviteReaderRequest(upstreamName.trim())) }.expect()

suspend fun WordPerchClient.adminModels(): List<wordperch.study.ModelOption> = http.get("api/v2/admin/intelligence").expect()

suspend fun WordPerchClient.providerGrants(model: String? = null): List<LocalProviderGrant> =
    http.get("api/v2/admin/local-provider/grants") { model?.let { parameter("model", it) } }.expect()

suspend fun WordPerchClient.changeProviderGrant(id: String, update: LocalProviderGrantUpdate, model: String? = null): LocalProviderGrant =
    change(HttpMethod.Put, "api/v2/admin/local-provider/grants/$id") {
        model?.let { parameter("model", it) }
        json(update)
    }.expect()

suspend fun WordPerchClient.adminFeedback(): FeedbackList = http.get("api/v2/admin/feedback").expect()

/** Marks what a reader sent as new, read or done. */
suspend fun WordPerchClient.markFeedback(id: String, state: String) {
    change(HttpMethod.Patch, "api/v2/admin/feedback/$id") { json(FeedbackChange(state)) }.expect<Unit>()
}

/** Answers what a reader sent; it reaches their Inbox, held back until [upToChapter] when it talks about the book that far. */
suspend fun WordPerchClient.replyFeedback(id: String, body: String, upToChapter: Int?) {
    change(HttpMethod.Post, "api/v2/admin/feedback/$id/reply") { json(FeedbackReply(body, upToChapter)) }.expect<Unit>()
}

/** Every job on the server for its owner (#150): waiting, running, paused and failed, then the last week's finished. */
suspend fun WordPerchClient.adminServerJobs(): List<ServerJob> = http.get("api/v2/admin/jobs").expect<ServerJobs>().jobs

/** Pauses, resumes, cancels or moves a job ([action]: pause, resume, cancel, up or down); the jobs after the change. */
suspend fun WordPerchClient.controlJob(id: String, action: String): List<ServerJob> =
    change(HttpMethod.Post, "api/v2/admin/jobs/$id/$action").expect<ServerJobs>().jobs

/** Queues a backup of the database and originals; the jobs with it. */
suspend fun WordPerchClient.startBackup(): List<ServerJob> = change(HttpMethod.Post, "api/v2/admin/jobs/backup").expect<ServerJobs>().jobs

suspend fun WordPerchClient.serverSettings(): ServerSettings = http.get("api/v2/admin/settings").expect()

suspend fun WordPerchClient.changeServerSettings(settings: ServerSettings): ServerSettings =
    change(HttpMethod.Put, "api/v2/admin/settings") { json(settings) }.expect()

// Plugins load and unload while the server runs, so each change applies on the next request.

suspend fun WordPerchClient.adminPlugins(): List<AdminPlugin> = http.get("api/v2/admin/plugins").expect<AdminPlugins>().plugins

/** Allows what [plugin] asks for, which also turns it on. */
suspend fun WordPerchClient.approvePlugin(plugin: AdminPlugin) {
    change(HttpMethod.Post, "api/v2/admin/plugins/${plugin.id}/approve") { json(PluginApproval(plugin.permissions)) }.plugin()
}

suspend fun WordPerchClient.setPluginEnabled(id: String, on: Boolean) {
    change(HttpMethod.Post, "api/v2/admin/plugins/$id/${if (on) "enable" else "disable"}").plugin()
}

suspend fun WordPerchClient.configurePlugin(id: String, values: Map<String, String>) {
    change(HttpMethod.Put, "api/v2/admin/plugins/$id/settings") { json(PluginSettingsChange(values)) }.plugin()
}

/** Removes a plugin. What it kept, and readers' choices to use it, stay for a reinstall unless [deleteData]. */
suspend fun WordPerchClient.removePlugin(id: String, deleteData: Boolean = false) {
    change(HttpMethod.Delete, "api/v2/admin/plugins/$id" + if (deleteData) "?deleteData=true" else "").plugin()
}

suspend fun WordPerchClient.pluginRegistries(): PluginRegistryList = http.get("api/v2/admin/plugin-registries").expect()

/** Trusts a registry: the address of its index and the public keys whose signatures to accept. */
suspend fun WordPerchClient.addPluginRegistry(label: String, url: String, publicKeys: List<String>): PluginRegistry =
    change(HttpMethod.Post, "api/v2/admin/plugin-registries") { json(PluginRegistryInput(label.trim(), url.trim(), publicKeys)) }.pluginBody()

suspend fun WordPerchClient.removePluginRegistry(id: String) {
    change(HttpMethod.Delete, "api/v2/admin/plugin-registries/$id").plugin()
}

/** What [registry] lists now, each package checked against your keys and this server. */
suspend fun WordPerchClient.pluginRegistryListing(registry: String): PluginRegistryListing =
    http.get("api/v2/admin/plugin-registries/$registry/listing").pluginBody()

/** Installs or updates [entry], approving exactly the permissions it shows. */
suspend fun WordPerchClient.installFromRegistry(registry: String, entry: PluginRegistryEntry) {
    change(HttpMethod.Post, "api/v2/admin/plugin-registries/$registry/install") {
        json(PluginRegistryInstall(entry.id, entry.version, entry.permissions))
    }.plugin()
}

/** Installs a plugin file (.jar); it waits for the owner's approval before it runs. */
suspend fun WordPerchClient.installPlugin(jar: ByteArray) {
    change(HttpMethod.Post, "api/v2/admin/plugins") {
        contentType(ContentType("application", "java-archive"))
        setBody(jar)
    }.plugin()
}

// Prepared recaps and X-Ray. The owner's view covers every reader; the rest act as the signed-in reader.

suspend fun WordPerchClient.adminJobs(): AdminJobs = http.get("api/v2/admin/metadata/jobs").expect()

suspend fun WordPerchClient.adminJobAction(id: String, retry: Boolean) {
    change(HttpMethod.Post, "api/v2/admin/metadata/jobs/$id/${if (retry) "retry" else "cancel"}").expect<Unit>()
}

suspend fun WordPerchClient.localProviderStatus(): LocalModelStatus = http.get("api/v2/reader/local-provider").expect()

suspend fun WordPerchClient.startMetadataBatch(input: MetadataBatchInput): MetadataBatch =
    change(HttpMethod.Post, "api/v2/metadata/batches") { json(input) }.expect()

suspend fun WordPerchClient.metadataSchedules(): List<MetadataSchedule> = http.get("api/v2/metadata/schedules").expect()

suspend fun WordPerchClient.scheduleMetadata(input: MetadataScheduleInput): MetadataSchedule =
    change(HttpMethod.Post, "api/v2/metadata/schedules") { json(input) }.expect()

suspend fun WordPerchClient.pauseMetadataSchedule(schedule: MetadataSchedule, paused: Boolean): MetadataSchedule =
    change(HttpMethod.Patch, "api/v2/metadata/schedules/${schedule.id}") { json(MetadataScheduleChange(schedule.etag, paused)) }.expect()

suspend fun WordPerchClient.deleteMetadataSchedule(id: String) {
    change(HttpMethod.Delete, "api/v2/metadata/schedules/$id").expect<Unit>()
}

internal fun WordPerchClient.ownOrigin(): String {
    val url = URLBuilder().takeFrom(baseUrl)
    val default = if (url.protocol.name == "https") 443 else 80
    val port = if (url.port == default || url.port == 0) "" else ":${url.port}"
    return "${url.protocol.name}://${url.host}$port"
}

internal suspend fun WordPerchClient.change(method: HttpMethod, path: String, block: HttpRequestBuilder.() -> Unit = {}): HttpResponse {
    val origin = ownOrigin()
    return http.request(path) {
        this.method = method
        header(HttpHeaders.Origin, origin)
        block()
    }
}

internal inline fun <reified T> HttpRequestBuilder.json(value: T) {
    contentType(ContentType.Application.Json)
    setBody(value)
}

internal suspend inline fun <reified T> HttpResponse.expect(): T {
    if (!status.isSuccess()) {
        val code = runCatching { body<Failure>().code }.getOrDefault("http_${status.value}")
        throw ApiException(status.value, code)
    }
    @Suppress("UNCHECKED_CAST")
    return if (T::class == Unit::class) Unit as T else body()
}

/** A plugin call's answer, or its failure in the server's own words. */
private suspend inline fun <reified T> HttpResponse.pluginBody(): T {
    plugin()
    return body()
}

/** A plugin call's failure, with the server's own words when it gave them. */
@PublishedApi internal suspend fun HttpResponse.plugin() {
    if (status.isSuccess()) return
    val problem = runCatching { body<PluginProblemBody>() }.getOrNull()
    if (problem != null && problem.detail.isNotBlank()) throw PluginRefused(problem.detail)
    throw ApiException(status.value, problem?.code?.ifBlank { null } ?: "http_${status.value}")
}

// The owner's API keys (#149): each carries the admin scope and reaches the everyday parts of Admin.

suspend fun WordPerchClient.adminApiKeys(): ApiKeyList = http.get("api/v2/admin/keys").expect()

suspend fun WordPerchClient.createAdminApiKey(input: ApiKeyInput): ApiKeyCreated =
    change(HttpMethod.Post, "api/v2/admin/keys") { json(input) }.expect()

suspend fun WordPerchClient.revokeAdminApiKey(id: String) {
    change(HttpMethod.Delete, "api/v2/admin/keys/$id").expect<Unit>()
}
