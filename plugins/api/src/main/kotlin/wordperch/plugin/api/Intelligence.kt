package wordperch.plugin.api

import kotlinx.serialization.Serializable

/**
 * An AI provider (#96): one way to run reading tasks on a model, built in, from a container recipe (#154) or,
 * later, as a WebAssembly component (#94).
 *
 * The split follows the core boundary (docs/v2.0/platform/core-boundary.md). **Core** chooses and fences the
 * passage, checks grants and consent, decides which surfaces may sign in, holds sign-in flows, their expiry and any
 * QR handoff, runs at most one task per reader and provider, validates every draft and writes the receipt.
 * **The provider** runs one bounded task for one reader, with that reader's own account, and manages that account
 * with the provider's own sign-in and sign-out. It never sees the library, the database or another reader.
 */
interface IntelligenceProvider {
    val declaration: ProviderDeclaration

    /** Present exactly when [ProviderDeclaration.account] is per reader. */
    val accounts: ReaderAccounts? get() = null

    /**
     * Runs one task the declaration lists. Cancelling the calling coroutine must stop the work and close the
     * upstream request. Throws [ProviderFailure] for anything else; a failure never carries passage text, model
     * output, a code or a credential.
     */
    suspend fun run(request: TaskRequest): TaskResult

    /**
     * The models [reader] may choose now, as [ProviderDeclaration.models] says where they come from (#202): its declared
     * list, the one model this server's settings name, or the list the reader's own account has at the provider. Each id
     * is what core passes back as [TaskRequest.model]. Listing reads no passage and sends none. Throws [ProviderFailure]
     * with [ProviderProblem.SIGNED_OUT] when an account list needs a sign-in the reader doesn't have.
     */
    suspend fun models(reader: String): List<ModelInfo> = declaration.models?.models.orEmpty()

    /**
     * The provider's own record of a request it already sent for [reader], read again without sending anything:
     * how a task that was cancelled or ended unclear is billed only as the provider reports (#17). [reference] is
     * what [TaskRequest.onReference] received. Null while the provider has no record, or when it keeps none.
     */
    suspend fun usage(reader: String, reference: String): Usage? = null
}

/** What a provider is, shown on approval and consent screens. Plugin metadata can narrow access, never widen it. */
@Serializable
data class ProviderDeclaration(
    val id: String,
    val label: String,
    val execution: Execution,
    /** Where the text goes: [Destination.LOCAL] is this server or the household's own machine. */
    val destination: Destination,
    /** Who receives the text, such as `local`, `anthropic` or `openrouter`. Matches the inference path. */
    val recipient: String,
    /** Who pays, such as `local`, `claude-plan` or `personal-credits`. Matches the inference path. */
    val payer: String,
    val account: AccountModel,
    val tasks: List<TaskCapability>,
    val disclosure: Disclosure,
    /** Required for [Execution.HARNESS], absent otherwise. */
    val recipe: HarnessRecipe? = null,
    /**
     * The provider's own device sign-in (RFC 8628), which core runs for each reader (#101): its endpoints, the one host
     * they live on, and how this household gets a client. Only for [AccountModel.READER_SIGN_IN].
     */
    val deviceSignIn: DeviceSignInEndpoints? = null,
    /**
     * Every host a remote in-process provider contacts, such as `openrouter.ai`; `*.` covers subdomains (#71). Each host
     * a task reports in [Usage.destinations] must be one of these. A harness lists its hosts in [HarnessRecipe.egress]
     * instead, and a local provider reaches only the address its owner configured.
     */
    val hosts: List<String> = emptyList(),
    /** How core shows the provider in Settings and the model picker (#202). Null draws a plain badge from [label]. */
    val branding: Branding? = null,
    /** Where the models a reader may choose come from (#202). Null offers only the provider's own default. */
    val models: ModelDiscovery? = null,
    /**
     * The reader actions it may propose, each from one task (#202). Core checks and performs every one, or not: a provider
     * never acts on the library itself. Declaring voice never implies an action, and an action never implies voice.
     */
    val actions: List<ActionCapability> = emptyList(),
) {
    /** The reasons this declaration cannot be registered; empty when it is valid. */
    fun problems(): List<String> = buildList {
        if (!ID.matches(id)) add("id must be a lowercase word, such as openrouter")
        if (label.isBlank() || label.length > 40) add("label must be 1 to 40 characters")
        if (!WORD.matches(recipient)) add("recipient must be a lowercase word")
        if (!WORD.matches(payer)) add("payer must be a lowercase word")
        if (tasks.isEmpty()) add("declare at least one task")
        if (tasks.map { it.task }.toSet().size != tasks.size) add("tasks repeat")
        tasks.forEach { addAll(it.problems()) }
        addAll(disclosure.problems(account))
        deviceSignIn?.let {
            if (account != AccountModel.READER_SIGN_IN) add("only a reader sign-in has device sign-in endpoints")
            addAll(it.problems())
        }
        when (execution) {
            Execution.HARNESS -> recipe?.let { addAll(it.problems(destination, account)) } ?: add("a harness needs a recipe")
            Execution.IN_PROCESS -> if (recipe != null) add("only a harness has a recipe")
        }
        if (destination == Destination.LOCAL && account == AccountModel.READER_SIGN_IN) add("a local model has no reader sign-in")
        for (host in hosts) if (!HOST.matches(host)) add("host '$host' is invalid")
        if (hosts.toSet().size != hosts.size) add("hosts repeat")
        when {
            execution == Execution.HARNESS && hosts.isNotEmpty() -> add("a harness lists its hosts in its recipe's egress")
            destination == Destination.LOCAL && hosts.isNotEmpty() -> add("a local provider reaches only its configured address")
            execution == Execution.IN_PROCESS && destination == Destination.REMOTE && hosts.isEmpty() ->
                add("a remote provider declares the hosts it contacts")
        }
        branding?.let { addAll(it.problems(this@ProviderDeclaration)) }
        models?.let { addAll(it.problems(this@ProviderDeclaration)) }
        for (action in actions) addAll(action.problems(tasks.map { it.task }))
        if (actions.toSet().size != actions.size) add("actions repeat")
    }

    /** Whether [site] is a host this provider declares, or under the same domain as one, such as `platform.openai.com`. */
    fun reaches(site: String): Boolean = declares(site) || (hosts + recipe?.egress.orEmpty()).map { it.removePrefix("*.") }.any {
        val parent = it.substringAfter('.', "")
        parent.contains('.') && (site == parent || site.endsWith(".$parent"))
    }

    /** Whether [host], as a task reported it, is one this provider declared: in [hosts], its recipe's egress or sign-in. */
    fun declares(host: String): Boolean = (hosts + recipe?.egress.orEmpty()).any { within(it, host) } ||
        deviceSignIn?.within(host) == true

    companion object {
        private val ID = Regex("[a-z][a-z0-9-]{1,39}")
        private val WORD = Regex("[a-z][a-z0-9-]{0,39}")
        private val HOST = Regex("(\\*\\.)?[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+")

        private fun within(declared: String, host: String): Boolean {
            val name = host.lowercase()
            return if (declared.startsWith("*.")) name.endsWith(declared.substring(1)) else name == declared
        }
    }
}

/**
 * A provider's OAuth device authorization endpoints (#101). Every endpoint and the page the reader is sent to must be
 * https on [host] or one of its subdomains; core refuses a sign-in that names anything else, at registration and again
 * on every answer. Exactly one of [clientId] and [registrationEndpoint]: a public client the provider publishes for
 * self-hosted apps, or an endpoint where core registers this household once as a public client (RFC 7591) and keeps
 * the id it is given. WordPerch never holds a client secret.
 */
@Serializable
data class DeviceSignInEndpoints(
    val host: String,
    val deviceEndpoint: String,
    val tokenEndpoint: String,
    /** The page the reader enters the code on, such as `example.com` for `https://example.com/device`. */
    val verificationHost: String,
    val scope: String? = null,
    val clientId: String? = null,
    val registrationEndpoint: String? = null,
) {
    fun problems(): List<String> = buildList {
        if (!HOST.matches(host)) add("device sign-in host '$host' is invalid")
        for ((name, address) in listOfNotNull("deviceEndpoint" to deviceEndpoint, "tokenEndpoint" to tokenEndpoint,
                registrationEndpoint?.let { "registrationEndpoint" to it })) {
            val at = runCatching { java.net.URI(address) }.getOrNull()
            if (at == null || at.scheme != "https" || at.rawUserInfo != null || at.port !in setOf(-1, 443) || !within(at.host))
                add("$name must be an https address on $host")
        }
        if (!within(verificationHost)) add("verificationHost must be $host or under it")
        if (scope != null && !Regex("[A-Za-z0-9:/._ -]{1,200}").matches(scope)) add("scope is invalid")
        if ((clientId == null) == (registrationEndpoint == null)) add("give exactly one of clientId and registrationEndpoint")
        if (clientId != null && !CLIENT.matches(clientId)) add("clientId is invalid")
    }

    /** Whether [name] is [host] or a subdomain of it. */
    fun within(name: String?): Boolean = name != null && (name.equals(host, true) || name.lowercase().endsWith("." + host.lowercase()))

    companion object {
        private val HOST = Regex("[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+")
        val CLIENT = Regex("[A-Za-z0-9._~:-]{1,200}")
    }
}

enum class Execution {
    /** Runs in the server: an HTTP API or a household model. */
    IN_PROCESS,
    /** An agent program in a managed container that core builds and runs from a [HarnessRecipe] (#154). */
    HARNESS,
}

enum class AccountModel {
    /** No account, such as a household model. */
    NONE,
    /** One key the owner configures for the household. */
    HOUSEHOLD_KEY,
    /** Each reader signs in with the provider's own flow. The provider keeps that reader's sign-in. */
    READER_SIGN_IN,
    /** Each reader enters their own key, which core keeps in that reader's vault (#91). */
    READER_KEY;

    val perReader get() = this == READER_SIGN_IN || this == READER_KEY
}

enum class Modality { TEXT, IMAGE, VOICE }

/** One task and the exact modalities it accepts. Text in and text out never implies images or voice. */
@Serializable
data class TaskCapability(
    val task: String,
    val input: List<Modality> = listOf(Modality.TEXT),
    val output: List<Modality> = listOf(Modality.TEXT),
    val live: Boolean = false,
    /**
     * Ask only: the provider also answers in prose when [TaskRequest.prose] is set, as a [Draft.Prose] in plain Markdown
     * with numbered markers for the passages it uses. A conversation asks for prose wherever it is offered (#211, #215).
     */
    val prose: Boolean = false,
) {
    fun problems(): List<String> = buildList {
        if (task !in TASKS && task !in MODALITY_TASKS) add("unknown task '$task'")
        if (input.isEmpty() || output.isEmpty()) add("task '$task' needs an input and an output")
        if (live && (Modality.VOICE !in input || Modality.VOICE !in output)) add("a live task '$task' needs voice both ways")
        if (prose && task != "ask") add("only Ask answers in prose, not '$task'")
        // A live conversation is the only live task, and the conversation is only ever live voice (#202).
        if (live && task != CONVERSATION) add("only the conversation is live, not '$task'")
        // Describing an image is image input. Making one is not a capability any task has, so it stays unavailable.
        if (Modality.IMAGE in output) add("task '$task' can't make images")
        MODALITY_TASKS[task]?.let { (from, to) ->
            if (input.toSet() != from || output.toSet() != to || live != (task == CONVERSATION))
                add("task '$task' takes ${from.sorted()} and gives ${to.sorted()}" + if (task == CONVERSATION) ", live" else "")
        }
    }

    companion object {
        /**
         * The reading task names core knows, all text in and text out. They match the shared `IntelligenceTask` wire
         * names, except the conversation, which is live voice and so one of the [MODALITY_TASKS].
         */
        val TASKS = setOf("explain", "ask", "recap", "quiz", "xray", "word", "study_prompt", "chapter_summary")

        /**
         * The modality tasks (#71), each with the exact input and output it takes: speech for Listen (#104), transcription
         * for dictation and image description for figures (#72). Each has its own provider interface, in Modalities.kt.
         */
        val MODALITY_TASKS: Map<String, Pair<Set<Modality>, Set<Modality>>> = mapOf(
            SPEECH to (setOf(Modality.TEXT) to setOf(Modality.VOICE)),
            TRANSCRIPTION to (setOf(Modality.VOICE) to setOf(Modality.TEXT)),
            IMAGE_DESCRIPTION to (setOf(Modality.TEXT, Modality.IMAGE) to setOf(Modality.TEXT)),
            // A live spoken conversation (#170, #202): the reader's speech in, the voice's speech out, and nothing else.
            CONVERSATION to (setOf(Modality.VOICE) to setOf(Modality.VOICE)),
        )
        const val SPEECH = "speech"
        const val TRANSCRIPTION = "transcription"
        const val IMAGE_DESCRIPTION = "image_description"
        const val CONVERSATION = "conversation"
    }
}

/**
 * How core shows a provider (#202). Core draws every badge in its own style: it never loads a provider's logo, colors or
 * page, so a provider can't restyle WordPerch or make one service look like another. The name is the declaration's
 * [ProviderDeclaration.label].
 */
@Serializable
data class Branding(
    /** One or two letters or digits for the provider's badge, such as `OR` for OpenRouter. */
    val monogram: String,
    /**
     * The provider's own site, where the reader manages their account or key, such as `openrouter.ai`. It must be a host
     * the provider declares, or under the same domain as one. Null for a local provider, whose site is this server.
     */
    val site: String? = null,
    /**
     * The program that carries the requests when it isn't the provider itself: a harness's agent, such as `OpenCode`
     * for OpenRouter keys (#157). Shown as "OpenRouter through OpenCode", never in place of the provider.
     */
    val via: String? = null,
) {
    fun problems(declaration: ProviderDeclaration): List<String> = buildList {
        if (!MONOGRAM.matches(monogram)) add("monogram must be one or two letters or digits")
        site?.let { site ->
            if (declaration.destination == Destination.LOCAL) add("a local provider has no site of its own")
            else if (!SITE.matches(site) || !declaration.reaches(site)) add("site '$site' is not a host the provider declares")
        }
        via?.let { via ->
            if (declaration.execution != Execution.HARNESS) add("only a harness carries requests through another program")
            if (via.isBlank() || via.length > 40 || via.equals(declaration.label, ignoreCase = true)) add("via must name another program")
        }
    }

    /** What Settings shows: the provider, and the program that carries its requests when there is one. */
    fun name(label: String) = if (via == null) label else "$label through $via"

    companion object {
        private val MONOGRAM = Regex("[A-Za-z0-9]{1,2}")
        private val SITE = Regex("[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+")
    }
}

/**
 * Where the models a reader may choose come from (#202). [IntelligenceProvider.models] lists them; core shows them in
 * the picker and passes the chosen id back as [TaskRequest.model]. A provider refuses any other model with
 * [ProviderProblem.UNSUPPORTED] before sending anything.
 */
@Serializable
data class ModelDiscovery(
    val source: ModelSource,
    /** Every model, for [ModelSource.DECLARED]. Empty for the others, which list theirs when asked. */
    val models: List<ModelInfo> = emptyList(),
) {
    fun problems(declaration: ProviderDeclaration): List<String> = buildList {
        val tasks = declaration.tasks.map { it.task }
        when (source) {
            ModelSource.DECLARED -> if (models.isEmpty()) add("declared models need at least one model")
            else -> if (models.isNotEmpty()) add("only declared models are listed in the declaration")
        }
        if (source == ModelSource.ACCOUNT && !declaration.account.perReader) add("an account's models need an account for each reader")
        models.forEach { addAll(it.problems(tasks)) }
        if (models.map { it.id }.toSet().size != models.size) add("models repeat")
    }
}

enum class ModelSource {
    /** The provider's own default, which it names in [Usage.model]. The reader chooses no model; requests name none. */
    DEFAULT,
    /** Exactly the declaration's [ModelDiscovery.models]. */
    DECLARED,
    /**
     * The one model this server's settings name for the reader: the owner's choice for a household model or key, or
     * the model a reader chose for the recipe route, which pins one model per session (#160). It lists exactly that one.
     */
    CONFIGURED,
    /** The models the reader's own account has at the provider, read with that reader's sign-in or key when asked. */
    ACCOUNT,
}

/** One model a reader may choose: its id, as [TaskRequest.model] names it, and a short label for the picker. */
@Serializable
data class ModelInfo(
    val id: String,
    val label: String,
    /** The declared tasks this model runs. Empty means all of them. */
    val tasks: List<String> = emptyList(),
) {
    fun problems(declared: List<String>): List<String> = buildList {
        if (!ID.matches(id)) add("model id '$id' is invalid")
        if (label.isBlank() || label.length > 60) add("model label must be 1 to 60 characters")
        for (task in tasks) if (task !in declared) add("model '$id' runs '$task', which the provider doesn't declare")
    }

    companion object {
        private val ID = Regex("[A-Za-z0-9][A-Za-z0-9._:/@+-]{0,127}")
    }
}

/**
 * One reader action a provider may propose, and the task it comes from (#202). Core decides whether to take it: only an
 * action it offered in that session, for a turn the reader finished, once ([ActionGate]).
 */
@Serializable
data class ActionCapability(val action: String, val task: String) {
    fun problems(declared: List<String>): List<String> = buildList {
        val from = ACTIONS[action]
        when {
            from == null -> add("unknown action '$action'")
            task !in from -> add("action '$action' comes only from ${from.sorted()}, not '$task'")
            task !in declared -> add("action '$action' needs the '$task' task declared")
        }
    }

    companion object {
        /** Save a bookmark where the reader is: the one action qualified so far, from a live conversation (#59). */
        const val BOOKMARK = "bookmark"

        /** The actions core knows, each with the tasks that may propose it. They match the shared `ReadingAction`. */
        val ACTIONS: Map<String, Set<String>> = mapOf(BOOKMARK to setOf(TaskCapability.CONVERSATION))
    }
}

/** Plain sentences for consent and approval screens. */
@Serializable
data class Disclosure(
    val cost: String,
    val dataHandling: String,
    val licensing: String,
    /** How a reader signs in. Required when each reader has an account. */
    val signIn: String? = null,
) {
    fun problems(account: AccountModel): List<String> = buildList {
        for ((name, text) in listOf("cost" to cost, "dataHandling" to dataHandling, "licensing" to licensing, "signIn" to signIn)) {
            if (text != null && (text.isBlank() || text.length > 400)) add("$name must be 1 to 400 characters")
        }
        if (account.perReader && signIn == null) add("describe how a reader signs in")
    }
}

/**
 * How core builds and runs an agent program (#154). A recipe carries no code that runs in the server. Core builds the
 * image from the vendor's official download, checks it, runs it as a non-root user with a read-only root, no
 * capabilities, a tmpfs work folder and only the reader's own volume, and lets it reach [egress] hosts through its
 * proxy. Every tool not in [tools] is denied.
 */
@Serializable
data class HarnessRecipe(
    /** The program's name, such as `claude`. */
    val program: String,
    val version: String,
    /** The vendor's official download or installer, over https. */
    val source: String,
    /** The vendor's published SHA-256 of the download. Exactly one of this and [signature]. */
    val sha256: String? = null,
    /** Where the vendor publishes a signature for the download, over https. */
    val signature: String? = null,
    /** A minimal base image pinned by digest, as `name@sha256:...`, or null to build from scratch. */
    val baseImage: String? = null,
    val launch: LaunchMode,
    /** Hosts the program may reach through core's proxy, on port 443 only. `*.` covers subdomains. */
    val egress: List<String>,
    /** WordPerch MCP tools (`wordperch:<name>`) and `files:/work`. Empty means no tools. */
    val tools: List<String> = emptyList(),
    val signIn: SignInMethod,
    /** The vendor's terms require the unmodified program, so a changed binary is refused. */
    val unmodified: Boolean = true,
    val memoryMiB: Int = 1024,
    val processes: Int = 256,
) {
    fun problems(destination: Destination, account: AccountModel): List<String> = buildList {
        if (!Regex("[a-z][a-z0-9-]{0,39}").matches(program)) add("program must be a lowercase word")
        if (!Regex("[0-9A-Za-z][0-9A-Za-z.+-]{0,39}").matches(version)) add("version is invalid")
        if (!source.startsWith("https://")) add("source must be an https address")
        if ((sha256 == null) == (signature == null)) add("give exactly one of sha256 and signature")
        if (sha256 != null && !Regex("[0-9a-f]{64}").matches(sha256)) add("sha256 must be 64 lowercase hex digits")
        if (signature != null && !signature.startsWith("https://")) add("signature must be an https address")
        if (baseImage != null && !Regex("[a-z0-9./_-]+@sha256:[0-9a-f]{64}").matches(baseImage)) add("baseImage must be pinned by digest")
        if (egress.isEmpty() && destination == Destination.REMOTE) add("a remote harness needs egress hosts")
        for (host in egress) if (!HOST.matches(host)) add("egress host '$host' is invalid")
        for (tool in tools) if (!TOOL.matches(tool)) add("tool '$tool' is not allowed")
        if (account == AccountModel.READER_SIGN_IN && signIn == SignInMethod.NONE) add("a reader sign-in needs a method")
        if (memoryMiB !in 128..8192 || processes !in 16..4096) add("limits are out of range")
    }

    companion object {
        private val HOST = Regex("(\\*\\.)?[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+")
        private val TOOL = Regex("wordperch:[a-z][a-z0-9_]{0,39}|files:/work")
    }
}

enum class LaunchMode { ACP, STREAM_JSON, APP_SERVER }

/** Sign-in flows that need no inbound connection to the server. */
enum class SignInMethod { NONE, PASTE_CODE, DEVICE_CODE, OAUTH_RELAY }

/**
 * Each reader's own account with the provider. Every call names the reader it acts for and touches only that
 * reader's sign-in. Core has already checked that the caller is that reader and may sign in from where they are.
 */
interface ReaderAccounts {
    suspend fun status(reader: String): AccountStatus

    /** Starts the provider's own sign-in for this reader. Core holds the flow, its expiry and any QR handoff. */
    suspend fun beginSignIn(reader: String): SignIn

    /** The provider's own sign-out, then removal of this reader's state once sign-out is confirmed. */
    suspend fun disconnect(reader: String): Disconnection
}

/** One reader's sign-in in progress. The address is the provider's own page; nothing here is stored or logged. */
interface SignIn {
    val authorizeUrl: String
    /** The host the reader will see, such as `claude.ai`. */
    val domain: String

    /**
     * For a device-code sign-in ([SignInMethod.DEVICE_CODE]): the one-time code the reader types on the provider's
     * page. The reader pastes nothing back: [prepare] accepts only an empty confirmation, and [submit] waits until
     * the provider reports the sign-in finished. Null for a sign-in that ends with a pasted code.
     */
    val userCode: String? get() = null

    /**
     * For a device-code sign-in: null while the reader hasn't finished at the provider, true once they are signed in,
     * false once the provider refused or the code expired. Lets the screen say what happened without waiting on [submit].
     */
    val finished: Boolean? get() = null

    /**
     * Returns [pasted] cleaned and ready to [submit], or throws [ProviderFailure] with
     * [ProviderProblem.SIGN_IN_CODE_FORMAT]. A refused shape leaves the sign-in open for another paste.
     */
    fun prepare(pasted: String): String

    /** Passes the code once to the provider's own sign-in. */
    suspend fun submit(code: String): AccountStatus

    fun cancel()
}

enum class AccountStatus { SIGNED_OUT, CONNECTED, OTHER_ACCOUNT }

enum class Disconnection {
    /** The provider confirmed sign-out and the reader's state is gone. */
    REMOVED,
    /** Sign-out could not be confirmed, so the state is kept and the reader finishes at the provider. */
    UNCONFIRMED,
}

/**
 * One task for one reader. [passages] are already fenced and approved by core. A provider refuses a request that lacks
 * what its task needs ([question] for Ask, [question] and [subject] for X-Ray, [word] for Word, [study] for a study set)
 * with [ProviderProblem.UNSUPPORTED].
 */
class TaskRequest(
    val reader: String,
    val task: String,
    val passages: List<String>,
    val language: String = "en",
    /** The provider's model id core resolved, or null for the provider's qualified default. */
    val model: String? = null,
    /** Core's reference for where the passages come from, such as a chapter's href. Never a title or more text. */
    val locator: String? = null,
    /** Ask: the reader's question. X-Ray: the question core asks about [subject], such as "Who is Mara?". */
    val question: String? = null,
    /** Ask: the reader's earlier question, when this one follows it. */
    val previous: String? = null,
    /** X-Ray: the name of the person or place, exactly as the book writes it. */
    val subject: String? = null,
    /** Word: the word the reader picked. The only passage is the sentence it sits in. */
    val word: String? = null,
    /** Word: the language to translate into, by name (such as "Spanish"), or null to define the word. */
    val translateTo: String? = null,
    /**
     * Recap, quiz, and Explain with a lens: what kind of study set to make. Explain without it is one [Draft.Explanation].
     * Study sets are optional: a provider that declares these tasks but makes no study sets refuses a request with this
     * set as [ProviderProblem.UNSUPPORTED].
     */
    val study: StudySpec? = null,
    /**
     * Optional. A provider that drafts in steps may pass each complete partial [Draft.StudySet] here. Core checks a
     * partial set exactly like the final draft before showing any of it.
     */
    val progress: (suspend (Draft) -> Unit)? = null,
    /**
     * Called at most once, as soon as the provider knows its own reference for the request and before the result, so
     * core can still reconcile a task that is cancelled or ends unclear afterwards ([IntelligenceProvider.usage]).
     * It carries no text.
     */
    val onReference: (String) -> Unit = {},
    /**
     * The most this request may cost, in millionths of a US dollar, from the reader's own spend bound (#17). A provider
     * that prices a request before sending refuses one whose ceiling is higher with [ProviderProblem.QUOTA]. Null when
     * no bound applies.
     */
    val maxCost: Long? = null,
    /**
     * Ask: answer in prose, a [Draft.Prose], rather than a structured [Draft.Answer]. Only a provider whose Ask
     * capability declares [TaskCapability.prose] is sent one.
     */
    val prose: Boolean = false,
    /** Prose: each piece of the answer's text as the provider streams it, if it streams. Core shows it at once. */
    val onText: (String) -> Unit = {},
    /**
     * Prose: each piece of the model's own reasoning as the provider returns it, if it returns any, and whether it is a
     * summary of the thinking rather than the thinking itself. Never made up: a provider without it never calls this.
     */
    val onReasoning: (text: String, summary: Boolean) -> Unit = { _, _ -> },
) {
    init { require(passages.isNotEmpty() && (maxCost == null || maxCost > 0) && (!prose || task == "ask")) }
    override fun toString() = "TaskRequest($task)"

    /** This request on [model], the one the reader picked for it (#241). */
    fun withModel(model: String) = TaskRequest(reader, task, passages, language, model, locator, question, previous, subject,
        word, translateTo, study, progress, onReference, maxCost, prose, onText, onReasoning)

    /** The same request with core's spend bound and reference callback (#17). */
    fun bounded(maxCost: Long?, onReference: (String) -> Unit) = TaskRequest(reader, task, passages, language, model, locator,
        question, previous, subject, word, translateTo, study, progress, onReference, maxCost, prose, onText, onReasoning)
}

/** A study set: which [mode], how much and, for Explain, through which lens. */
class StudySpec(
    /** `recap`, `quiz` or `explain`. */
    val mode: String,
    /** Quiz: how many questions the reader asked for. */
    val count: Int = 5,
    /** Explain: `meaning`, `simple`, `context`, `people`, `reason`, `terms` or `analogy`. */
    val lens: String? = null,
    /** Recap: `quick`, `standard` or `deep`. */
    val depth: String? = null,
    /** Quiz: skills the reader found hard, such as `Motivation`, to revisit. */
    val focus: List<String> = emptyList(),
) {
    init { require(mode in setOf("recap", "quiz", "explain") && count in 1..12) }
}

/**
 * A draft core still validates before anything reaches a reader. Core applies one grounding check to every kind:
 * a quote or evidence must be an exact substring of an approved passage, and a citation must name one.
 */
sealed interface Draft {
    class Explanation(val meaning: String, val evidence: String) : Draft
    class Question(val question: String, val quote: String) : Draft
    class Summary(val summary: String, val quote: String) : Draft

    /** Ask: a short answer cited to the passages it comes from. */
    class Answer(
        /** The name or thing asked about, as the passages write it. */
        val title: String,
        /** Who or what it is, in a few words. */
        val subtitle: String = "",
        /** Up to three short plain facts from the passages. */
        val facts: List<String> = emptyList(),
        /** The direct answer, in one or two sentences. */
        val because: String = "",
        val citations: List<Citation> = emptyList(),
        /** Up to three questions the reader might ask next. */
        val followUps: List<String> = emptyList(),
        /** How the answer is best laid out, or null for core's default. */
        val form: AnswerForm? = null,
    ) : Draft

    /** X-Ray: one person or place, described only from the passages and cited to them. */
    class Entity(
        val name: String,
        /** Who or what it is, in a few words. */
        val role: String = "",
        /** One or two sentences about it. */
        val description: String = "",
        val facts: List<String> = emptyList(),
        val citations: List<Citation> = emptyList(),
    ) : Draft

    /** Word: what the word means as it is used in its sentence, or its translation. */
    class Definition(
        /** The word's grammatical role in the sentence, such as `noun`. */
        val partOfSpeech: String = "",
        val definition: String = "",
        /** The word translated, when [TaskRequest.translateTo] was set. */
        val translation: String = "",
        /** The whole sentence translated, when [TaskRequest.translateTo] was set. */
        val sentence: String = "",
    ) : Draft

    /** Recap, quiz and Explain with a lens: items, each from one passage. */
    class StudySet(val items: List<StudyItem>) : Draft

    /**
     * Ask in prose ([TaskRequest.prose]): the answer in plain Markdown, citing passages with markers such as `[2]`,
     * numbered from 1 as the passages were given. [reasoning] is the model's own, only as the provider returned it.
     */
    class Prose(val text: String, val reasoning: String = "") : Draft
}

/**
 * The grounding check core applies to every draft, and the contract suite applies to every provider: one rule set for
 * all kinds. A quote or evidence must be an exact substring of an approved passage, or the draft is refused. Citations
 * and study items must name a passage that exists, or they are dropped. A study item's quote is kept only when its
 * passage contains it (ignoring case and outer spaces), the same test the study page applies.
 */
object Grounding {
    /** A prose answer's marker for one passage, numbered from 1: `[2]`. */
    val MARKER = Regex("""\[(\d{1,3})]""")
    private val SPACED_MARKER = Regex("""(\s*)\[(\d{1,3})]""")

    /** [draft] with what cannot be grounded removed. Throws [ProviderFailure] with [ProviderProblem.FAILED] otherwise. */
    fun check(request: TaskRequest, draft: Draft): Draft {
        val passages = request.passages
        fun quoted(text: String) = text.isNotBlank() && passages.any { text in it }
        fun cited(list: List<Citation>) = list.filter { it.passage in passages.indices && it.label.isNotBlank() }
        fun refuse(): Nothing = throw ProviderFailure(ProviderProblem.FAILED, "ungrounded")
        return when (draft) {
            is Draft.Explanation -> if (quoted(draft.evidence) && draft.meaning.isNotBlank()) draft else refuse()
            is Draft.Question -> if (quoted(draft.quote) && draft.question.isNotBlank()) draft else refuse()
            is Draft.Summary -> if (quoted(draft.quote) && draft.summary.isNotBlank()) draft else refuse()
            is Draft.Answer -> if (draft.title.isBlank()) refuse() else Draft.Answer(draft.title, draft.subtitle, draft.facts,
                draft.because, cited(draft.citations), draft.followUps, draft.form)
            is Draft.Entity -> if (draft.name.isBlank()) refuse() else Draft.Entity(draft.name, draft.role, draft.description,
                draft.facts, cited(draft.citations))
            is Draft.Definition -> draft
            // Prose must say something. A marker for a passage that wasn't given is removed; prose whose every marker
            // names one is ungrounded. Prose with no markers at all stands, such as "The passages don't say".
            is Draft.Prose -> {
                val markers = MARKER.findAll(draft.text).map { it.groupValues[1].toInt() }.toList()
                if (markers.isNotEmpty() && markers.none { it in 1..passages.size }) refuse()
                val text = SPACED_MARKER.replace(draft.text) { m -> if (m.groupValues[2].toInt() in 1..passages.size) m.value else "" }.trim()
                if (text.isBlank()) refuse() else Draft.Prose(text, draft.reasoning.trim())
            }
            is Draft.StudySet -> Draft.StudySet(draft.items.filter { it.passage in passages.indices }.map { item ->
                val kept = item.quote.trim().takeIf { it.isNotEmpty() && passages[item.passage].contains(it, ignoreCase = true) }
                if (kept != null || item.quote.isEmpty()) item else StudyItem(item.passage, item.kind, item.point, item.prompt)
            })
        }
    }
}

/** A pointer to one passage, by its index in [TaskRequest.passages], with a short label for what happens there. */
class Citation(val passage: Int, val label: String)

/** One study item from [passage]: a [point], an optional [prompt], and a [quote] copied exactly from that passage. */
class StudyItem(
    val passage: Int,
    /** `Meaning`, `Definition`, `Motivation`, `Context`, `Analogy`, `Reasoning`, `Recap` or `TurningPoint`. */
    val kind: String,
    val point: String,
    val prompt: String = "",
    val quote: String = "",
)

/** The layouts an [Draft.Answer] can ask for. Core draws them; a provider only chooses. */
enum class AnswerForm { SUMMARY_SOURCES, TRAIL_SUMMARY, RECALL, COMPARE, TRAIL_PRACTICE, SOURCES_PRACTICE }

class TaskResult(val draft: Draft, val usage: Usage = Usage()) {
    override fun toString() = "TaskResult(${draft::class.simpleName})"
}

/** What core records on the reader's receipt. Unknown fields stay null rather than estimated. */
class Usage(
    val model: String? = null,
    val inputUnits: Long? = null,
    val outputUnits: Long? = null,
    /** In millionths of [currency]. */
    val cost: Long? = null,
    val currency: String? = null,
    /** The provider's own reference for this request, for reconciliation. */
    val reference: String? = null,
    /** True when [cost] is the provider's estimate, such as credits, rather than usage it measured. */
    val estimated: Boolean = false,
    /** Every host contacted for this task, including web requests an agent made. */
    val destinations: List<String> = emptyList(),
)

/** A category only. [detail] is safe for an operator and never holds passage text, output, a code or a credential. */
class ProviderFailure(val problem: ProviderProblem, val detail: String? = null, cause: Throwable? = null) :
    RuntimeException(problem.name, cause)

enum class ProviderProblem(val wire: String) {
    SIGNED_OUT("signed_out"),
    /** Signed in, but with an account the route does not accept, such as an API account for a plan route. */
    ACCOUNT("account"),
    CANCELLED("cancelled"),
    /** The program, sandbox or upstream cannot run now. */
    UNAVAILABLE("unavailable"),
    FAILED("failed"),
    SIGN_IN_FAILED("sign_in_failed"),
    SIGN_IN_CODE_FORMAT("sign_in_code_format"),
    /**
     * The account must turn a setting on at the provider before this sign-in can start, such as device code sign-in
     * in ChatGPT's security settings. The provider's own words say where; nothing was stored.
     */
    SIGN_IN_SETTING("sign_in_setting"),
    /** A task, modality or model the declaration does not list. */
    UNSUPPORTED("unsupported"),
    /** The reader's credit or key limit can't cover the task's price ceiling. Nothing was sent. */
    CREDIT("credit"),
    /**
     * The request was sent, but whether it ran, or what it cost, can't be confirmed: a dropped connection, a server
     * error after dispatch or a provider record that doesn't match. Nothing is retried and no usage is made up.
     */
    OUTCOME_UNKNOWN("outcome_unknown"),
    /** The account's allowance or credits are used up. The provider did not run the task. */
    QUOTA("quota"),
}
