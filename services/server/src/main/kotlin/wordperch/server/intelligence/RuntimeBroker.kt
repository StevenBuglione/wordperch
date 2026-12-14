package wordperch.server.intelligence

import kotlinx.coroutines.Job
import wordperch.study.AiStepKind
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskOrigin
import wordperch.study.AiTaskProvider
import wordperch.study.AiTaskStatus
import wordperch.study.providers.Capability
import wordperch.study.providers.Distribution
import wordperch.study.providers.InferencePath
import wordperch.study.providers.Permission
import wordperch.study.providers.textOnly
import java.security.SecureRandom
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.json.Json
import wordperch.intelligence.*
import wordperch.server.library.ReaderFailure
import wordperch.study.*

/**
 * Practice and fixed trial links use different signed enrollment kinds. Only the
 * dedicated Notes routes can receive a server-verified highlight.
 * All links are intentionally ephemeral. Process restart, restore or session loss requires pairing again.
 */
internal class RuntimeBroker(val planTrials: Boolean = false, val highlightPractice: Boolean = false,
                             val noteTrials: Boolean = false, val companionPractice: Boolean = false,
                             val personalPassages: Boolean = false,
                             private val now: () -> Long = { System.currentTimeMillis() / 1000 }) {
    internal class Actor(val id: String, val session: String, val display: Boolean, val current: () -> Boolean)
    private class Pairing(val owner: Actor, val offer: PairOffer, var key: String? = null, var attempts: Int = 0, var kind: String = "demo")
    private class Device(val owner: Actor, val binding: Binding, var challenge: String, var heartbeat: Long, val kind: String) {
        var revision = ""
        var models: Map<String, String> = emptyMap()
        var operation: String? = null
        var outcome: DemoResult? = null
        var closed = false
        val personal get() = kind != "demo"
        val highlight get() = kind == HighlightPractice.kind || NoteTrial.supported(kind) || kind == PassagePlan.kind
        fun sameReader(who: Actor) = who.id == owner.id && (!personal || !who.display && who.session == owner.session)
    }
    /** The link authorizes an exact recipe and recipient. Account and model
     * capability checks also run independently in the personal runtime. */
    private fun Device.explainPath(): InferencePath? {
        val path = when (kind) {
            PassagePlan.kind -> InferencePath.PLAN.takeIf { personalPassages }
            PlanTrial.live -> InferencePath.PLAN.takeIf { planTrials }
            PlanTrial.fixture -> InferencePath.SIMULATED_PLAN.takeIf { planTrials }
            NoteTrial.live -> InferencePath.PLAN.takeIf { noteTrials }
            NoteTrial.fixture -> InferencePath.SAMPLE.takeIf { noteTrials }
            HighlightPractice.kind -> InferencePath.PRACTICE.takeIf { highlightPractice }
            else -> null
        } ?: return null
        val plan = kind == PlanTrial.live || kind == NoteTrial.live || kind == PassagePlan.kind
        return path.takeIf { owner.current() && !owner.display && it.permits(Capability.explain,
            if (plan) Permission.CHATGPT_PLAN else Permission.PAIRED_PRACTICE,
            if (plan) Distribution.PERSONAL_PREVIEW else Distribution.FIXTURE,
            textOnly, setOf(Capability.explain)) }
    }

    /**
     * Where preview runs are recorded as AI tasks (#212), so Activity lists them with Stop. Set once by the server;
     * null in tests that check the broker alone.
     */
    @Volatile var tasks: AiTaskStore? = null

    private inner class Action(val owner: Actor, val task: PendingTask, val device: String,
                               val highlight: HighlightWork? = null) {
        /** This run as a preview task: waiting while the device or its reader decides, running once claimed. */
        private val record = tasks?.let { store ->
            runCatching {
                store.start(owner.id, task.id, AiTaskKind.PREVIEW, previewTitle(task, highlight != null), AiTaskOrigin.PREVIEW,
                    status = AiTaskStatus.QUEUED,
                    provider = AiTaskProvider("preview:${task.context}", "Your computer", "PC", model = task.model.take(80)))
            }.getOrNull()
        }?.also { handle ->
            handle.step(AiStepKind.WAITING, "Waiting for your computer")
            // Stop from Activity withdraws the request here, as the screen's own Cancel does.
            handle.job = Job().also { stop ->
                stop.invokeOnCompletion { synchronized(this@RuntimeBroker) {
                    if (status in listOf("pending", "claimed")) { status = "cancelled"; highlight?.stop() }
                } }
            }
        }
        var status: String = "pending"
            set(value) {
                field = value
                record?.let { handle -> when (value) {
                    "claimed" -> handle.running(AiStepKind.WRITING, "Writing on your computer")
                    "completed" -> handle.end(AiTaskStatus.DONE)
                    "cancelled" -> handle.end(AiTaskStatus.STOPPED)
                    "declined" -> handle.end(AiTaskStatus.REFUSED, "declined")
                    "pending" -> Unit
                    else -> handle.end(AiTaskStatus.FAILED, value)
                } }
            }
        var answer: String? = null
        var presented = false
        var released = false
    }
    private class HighlightWork(val guard: suspend (Boolean) -> Unit) {
        val result = CompletableDeferred<String>()
        var releasing = false
        fun stop() { result.completeExceptionally(ReaderFailure("intelligence_conflict")) }
    }

    data class HighlightRoute(
        val device: String, val model: String, val revision: String, val binding: String, val choice: TrialChoice,
        val target: HighlightTarget,
    ) { override fun toString() = "HighlightRoute(redacted)" }

    private val pairs = mutableMapOf<String, Pairing>()
    private val devices = mutableMapOf<String, Device>()
    private val actions = mutableMapOf<String, Action>()
    private class Handoff(val requester: Actor, val device: String, val offer: CompanionHandoff,
                          val expires: Long, var closed: String? = null)
    private val handoffs = mutableMapOf<String, Handoff>()
    private val epoch = nonce()
    private val random = SecureRandom()
    private fun deny(): Nothing = throw ReaderFailure("intelligence_conflict")

    private fun previewTitle(task: PendingTask, highlight: Boolean) = when {
        task.context == "demo" -> "Connector sample"
        highlight -> "Explain on your computer"
        else -> "Plan trial"
    }

    private fun prune() {
        val time = now()
        pairs.entries.removeIf { it.value.offer.expires <= time }
        for (request in handoffs.values) {
            if (request.closed != null) continue
            val device = devices[request.device] ?: continue
            val action = actions[request.offer.operation]
            // The connector blocks on the user's decision after it receives a task.
            // During that interval the signed 90-second deadline replaces the idle heartbeat.
            if (action?.presented == true && action.status == "pending") continue
            if (time - device.heartbeat > 20 && time < request.expires &&
                (action == null || action.status in setOf("pending", "claimed"))) {
                request.closed = "offline"
                if (action != null) {
                    action.status = "offline"
                    device.closed = true
                }
            }
        }
        handoffs.entries.removeIf { (_, request) -> request.expires + 120 <= time || request.device !in devices }
        waiting.keys.retainAll(pairs.keys)
        devices.entries.removeIf { (_, device) ->
            time - device.heartbeat > (if (device.personal) 360 else 3600)
        }
        for (action in actions.values) {
            if (action.task.expires <= time && action.status in setOf("pending", "claimed")) {
                action.status = "expired"
                devices[action.device]?.takeIf { it.personal }?.closed = true
            }
        }
        actions.entries.removeIf { (_, action) ->
            if (action.status == "expired" || action.device !in devices) action.highlight?.stop()
            action.task.expires + 120 <= time || action.device !in devices
        }
    }

    @Synchronized fun start(who: Actor, origin: String): LinkCode {
        prune()
        if (who.display || !who.current() || pairs.size >= 100 || devices.size >= 100) deny()
        pairs.entries.removeIf { it.value.owner.session == who.session }
        val alphabet = "23456789BCDFGHJKMNPQRSTVWXYZ"
        val code = (1..12).map { alphabet[random.nextInt(alphabet.length)] }.joinToString("")
        val offer = PairOffer(code, checkedOrigin(origin), epoch, digest("reader", epoch, who.id), now() + 120)
        pairs[code] = Pairing(who, offer)
        return LinkCode(code, offer.expires)
    }

    @Synchronized fun offer(code: String): PairOffer {
        prune()
        val pair = pairs[code] ?: deny()
        if (++pair.attempts > 5 || pair.key != null || !pair.owner.current()) deny()
        return pair.offer
    }

    @Synchronized fun enroll(input: Enrollment): RuntimeReply {
        prune()
        val pair = pairs[input.code] ?: deny()
        if (pair.key != null || ++pair.attempts > 5 || !pair.owner.current()) deny()
        if (personalPassages && input.kind != PassagePlan.kind) deny()
        if (input.kind == PassagePlan.kind) {
            if (!personalPassages || !PlanTrial.origin(pair.offer.origin)) deny()
        } else if (NoteTrial.supported(input.kind)) {
            if (!noteTrials || !PlanTrial.origin(pair.offer.origin)) deny()
        } else if (input.kind == HighlightPractice.kind) {
            if (!highlightPractice || !PlanTrial.origin(pair.offer.origin)) deny()
        } else if (input.kind != "demo" &&
            (!planTrials || !PlanTrial.supported(input.kind) || !PlanTrial.origin(pair.offer.origin))) deny()
        if (!DeviceKey.verifies(input.publicKey, pair.offer.enrollment(input.publicKey, input.kind), input.signature)) deny()
        pair.kind = input.kind
        pair.key = input.publicKey
        val binding = Binding(pair.offer.origin, epoch, pair.offer.reader, nonce(), input.publicKey)
        waiting[input.code] = binding
        return RuntimeReply("confirm", binding = binding)
    }

    private val waiting = mutableMapOf<String, Binding>()

    @Synchronized fun status(who: Actor): LinkCode {
        prune()
        val pair = pairs.values.singleOrNull { it.owner.session == who.session && it.owner.id == who.id } ?: deny()
        if (!who.current() || who.display) deny()
        return LinkCode(pair.offer.code, pair.offer.expires, pair.key?.let { pair.offer.confirmation(it, pair.kind) }, pair.kind)
    }

    @Synchronized fun cancelPairing(who: Actor, code: String) {
        if (status(who).code != code) deny()
        waiting.remove(code)
        pairs.remove(code)
    }

    @Synchronized fun confirm(who: Actor, input: LinkConfirmation): LinkedDevice {
        val status = status(who)
        val pair = pairs[status.code] ?: deny()
        if (++pair.attempts > 5 || status.code != input.code || status.confirmation != input.confirmation) deny()
        val binding = waiting.remove(status.code) ?: deny()
        pairs.remove(status.code)
        // One ephemeral link per reading session. A completed permit may be used for
        // a read-only restore until the reader explicitly requests another explanation.
        if (pair.kind == PassagePlan.kind) {
            devices.entries.removeIf { (_, device) -> device.kind == PassagePlan.kind && device.sameReader(who) &&
                (device.closed || device.operation == null && now() - device.heartbeat > 20) }
            if (devices.values.any { it.kind == PassagePlan.kind && it.sameReader(who) }) deny()
        }
        if (devices.values.any { it.binding.key == binding.key } || devices.values.count { it.owner.id == who.id } >= 4) deny()
        devices[binding.device] = Device(who, binding, nonce(), now() - 21, pair.kind)
        return LinkedDevice(binding.device, false, pair.kind)
    }

    @Synchronized fun list(who: Actor): List<LinkedDevice> {
        prune()
        if (!who.current() || who.display) deny()
        return devices.values.filter { it.sameReader(who) && it.owner.current() }.map { device ->
            val state = device.operation?.let { id -> actions[id]?.let {
                describe(id, it, device, false).let { result ->
                    if (id in handoffs) result.copy(answer = null) else result
                }
            } }
            val online = !device.closed && now() - device.heartbeat <= 20
            val choices = if (online && device.operation == null && device.explainPath() != null) device.models.map { TrialChoice(it.key, it.value) } else emptyList()
            val handoff = if (device.kind == PlanTrial.fixture) offeredTo(device) else null
            LinkedDevice(device.binding.device, online, device.kind, choices, device.closed, state ?: device.outcome, handoff)
        }
    }

    private fun Actor.sameSession(actor: Actor) =
        id == actor.id && session == actor.session && display == actor.display

    private fun offeredTo(device: Device): CompanionHandoff? {
        val request = handoffs.values.singleOrNull { it.device == device.binding.device &&
            it.closed == null && it.expires > now() } ?: return null
        if (!request.requester.current()) {
            request.closed = "cancelled"
            actions[request.offer.operation]?.status = "cancelled"
            if (device.operation != null) device.closed = true
            return null
        }
        return request.offer.copy(status = actions[request.offer.operation]?.status ?: "waiting")
    }

    private fun available(device: Device, requester: Actor): Boolean =
        companionPractice && planTrials && device.kind == PlanTrial.fixture &&
            device.explainPath() == InferencePath.SIMULATED_PLAN &&
            device.owner.id == requester.id && !device.owner.sameSession(requester) &&
            device.owner.current() && device.operation == null && !device.closed && device.models.isNotEmpty() &&
            now() - device.heartbeat <= 20

    private fun companion(who: Actor) = devices.values.singleOrNull { available(it, who) }

    @Synchronized fun canRequest(who: Actor): Boolean {
        prune()
        if (!companionPractice || !who.current()) return false
        val device = companion(who) ?: return false
        return offeredTo(device) == null
    }

    @Synchronized fun requestCompanion(who: Actor, id: String): CompanionHandoff {
        prune()
        if (!wordperch.server.http.uuidFormat.matches(id) || !who.current()) deny()
        if (id in handoffs) return companionStatus(who, id)
        if (id in actions || handoffs.size >= 200) deny()
        val device = companion(who) ?: deny()
        if (offeredTo(device) != null) deny()
        val code = (100000 + random.nextInt(900000)).toString()
        val offer = CompanionHandoff(id, if (who.display) "TV" else "Reader", code)
        handoffs[id] = Handoff(who, device.binding.device, offer, now() + 90)
        return offer
    }

    @Synchronized fun reviewCompanion(who: Actor, input: CompanionReview) {
        prune()
        val invite = handoffs[input.operation] ?: deny()
        val device = devices[invite.device] ?: deny()
        val offer = invite.offer
        if (!device.owner.sameSession(who) || who.display || !who.current() || !invite.requester.current() ||
            invite.closed != null || input.code != offer.code || invite.expires <= now() ||
            offer.operation in actions || !available(device, invite.requester)) deny()
        val model = input.model ?: run { invite.closed = "declined"; return }
        if (model !in device.models || actions.size >= 200) deny()
        val path = device.explainPath() ?: deny()
        val task = PendingTask(offer.operation, device.binding.fingerprint(), "${offer.target} ${offer.code}",
            digest("session", epoch, invite.requester.session), Qualification.recipe, model, path.destination, path.payer,
            device.revision, Qualification.fixtureText, device.kind, invite.expires, nonce())
        if (!PlanTrial.accepts(task, device.kind, device.revision, device.models.keys)) deny()
        device.operation = offer.operation
        actions[offer.operation] = Action(invite.requester, task, invite.device)
    }

    @Synchronized fun companionStatus(who: Actor, id: String, cancel: Boolean = false): CompanionHandoff {
        prune()
        // If the screen closes while its POST is in flight, cancellation may arrive
        // first. Fence that UUID for the same short lifetime as a received offer.
        if (cancel && id !in handoffs && id !in actions && handoffs.size < 200 &&
            wordperch.server.http.uuidFormat.matches(id) && who.current()) {
            val device = companion(who) ?: deny()
            val offer = CompanionHandoff(id, if (who.display) "TV" else "Reader", "000000", "cancelled")
            handoffs[id] = Handoff(who, device.binding.device, offer, now() + 90, "cancelled")
        }
        val invite = handoffs[id] ?: deny()
        val device = devices[invite.device] ?: deny()
        if (!invite.requester.sameSession(who) || !who.current() || !device.owner.current() ||
            !companionPractice || device.kind != PlanTrial.fixture) deny()
        val action = actions[id]
        if (invite.closed == null) {
            if (invite.expires <= now()) invite.closed = "expired"
            else if (cancel && action == null) invite.closed = "cancelled"
        }
        invite.closed?.let { return invite.offer.copy(status = it) }
        if (action == null) return invite.offer
        val state = describe(id, action, device, cancel)
        return invite.offer.copy(status = state.status, answer = state.answer)
    }

    @Synchronized fun disconnect(who: Actor, id: String) {
        if (who.display || !who.current() || devices[id]?.sameReader(who) != true) deny()
        devices.remove(id)
        prune()
    }

    @Synchronized fun prepare(who: Actor, request: DemoRequest): DemoResult {
        prune()
        val device = devices[request.device] ?: deny()
        if (request.operation in handoffs || device.personal || device.owner.id != who.id || !who.current() || !device.owner.current()) deny()
        if (!wordperch.server.http.uuidFormat.matches(request.operation) || actions.size >= 200) deny()
        actions[request.operation]?.let {
            if (it.device != request.device) deny()
            return read(who, request.operation)
        }
        if (now() - device.heartbeat > 20) return DemoResult(request.operation, "offline")
        if (actions.values.any { it.device == request.device && it.status in listOf("pending", "claimed") && it.task.expires > now() }) deny()
        val task = PendingTask(request.operation, device.binding.fingerprint(), if (who.display) "TV" else "Reader",
            digest("session", epoch, who.session), Qualification.recipe, Qualification.fixtureModel,
            "synthetic", "none", "1", Qualification.fixtureText, "demo", now() + 90, nonce())
        actions[request.operation] = Action(who, task, request.device)
        return DemoResult(request.operation, "pending")
    }

    /** One immutable synthetic operation per personal trial. Only the pairing browser session
     * can nominate a model. A request is never an approval to use a ChatGPT plan. */
    @Synchronized fun trial(who: Actor, request: TrialRequest): DemoResult {
        prune()
        val device = devices[request.device] ?: deny()
        if (request.operation in handoffs || offeredTo(device) != null ||
            !planTrials || !PlanTrial.supported(request.kind) || !device.personal || request.kind != device.kind || !device.sameReader(who) ||
            !who.current() || !device.owner.current() || !wordperch.server.http.uuidFormat.matches(request.operation)) deny()
        actions[request.operation]?.let {
            if (it.device != request.device || it.task.model != request.model) deny()
            return read(who, request.operation)
        }
        if (actions.size >= 200 || device.operation != null || device.closed || request.model !in device.models) deny()
        if (now() - device.heartbeat > 20) return DemoResult(request.operation, "offline", kind = device.kind)
        val path = device.explainPath() ?: deny()
        val task = PendingTask(request.operation, device.binding.fingerprint(), "Reader", digest("session", epoch, who.session),
            Qualification.recipe, request.model, path.destination, path.payer,
            device.revision, Qualification.fixtureText, device.kind, now() + 90, nonce())
        device.operation = request.operation
        actions[request.operation] = Action(who, task, request.device)
        return read(who, request.operation)
    }

    @Synchronized fun read(who: Actor, id: String, cancel: Boolean = false): DemoResult {
        prune()
        val action = actions[id] ?: deny()
        val device = devices[action.device] ?: deny()
        if (id in handoffs) {
            // The computer may withdraw a request but never read the remote answer.
            if (!cancel || !device.sameReader(who) || !who.current() || !device.owner.current()) deny()
            return describe(id, action, device, true).copy(answer = null)
        }
        if (action.highlight != null || who.id != action.owner.id || who.session != action.owner.session || who.display != action.owner.display || !who.current() || !device.owner.current() ||
            device.personal && !device.sameReader(who)) deny()
        return describe(id, action, device, cancel)
    }

    private fun describe(id: String, action: Action, device: Device, cancel: Boolean): DemoResult {
        if (action.status in listOf("pending", "claimed")) {
            if (cancel) action.status = "cancelled"
            else if (action.task.expires <= now()) action.status = "expired"
        }
        if (device.personal && action.status !in setOf("pending", "claimed")) device.closed = true
        return DemoResult(id, action.status, action.answer.takeIf { action.status == "completed" },
            device.models[action.task.model], device.kind)
    }

    /** One active link per reader. A link may offer several models. Never
     * choose between devices, expose provider slugs or persist a default. */
    @Synchronized fun highlightRoutes(who: Actor, operation: String? = null): List<HighlightRoute> {
        if (!highlightPractice && !noteTrials && !personalPassages || who.display || !who.current()) return emptyList()
        prune()
        val device = devices.values.singleOrNull {
            it.highlight && it.sameReader(who) && it.owner.current() &&
                it.models.isNotEmpty() && (it.operation == null && !it.closed && now() - it.heartbeat <= 20 ||
                operation != null && it.operation == operation)
        } ?: return emptyList()
        val target = when (device.kind) {
            PassagePlan.kind -> HighlightTarget.PERSONAL
            NoteTrial.live -> HighlightTarget.CHATGPT
            NoteTrial.fixture -> HighlightTarget.SAMPLE
            HighlightPractice.kind -> HighlightTarget.PRACTICE
            else -> deny()
        }
        if (target.path != device.explainPath()) return emptyList()
        val binding = device.binding.fingerprint()
        return device.models.map { (model, label) ->
            val id = target.prefix + digest("choice", binding, device.revision, model, device.kind)
            HighlightRoute(device.binding.device, model, device.revision, binding, TrialChoice(id, label), target)
        }
    }

    fun highlightRoute(who: Actor, operation: String? = null, id: String? = null) =
        highlightRoutes(who, operation).singleOrNull { id == null || it.choice.id == id }

    private fun requireHighlight(who: Actor, operation: String, route: HighlightRoute) {
        if (highlightRoute(who, operation, route.choice.id) != route) deny()
    }

    @Synchronized fun publishHighlight(who: Actor, operation: String, route: HighlightRoute,
                                       publish: () -> StudyPage): StudyPage {
        requireHighlight(who, operation, route)
        return publish()
    }

    /** No text is put in the pairing catalog. Only a prepared run may submit
     * one bounded source. Retain it only while the requester is waiting. */
    suspend fun explain(
        who: Actor, route: HighlightRoute, operation: String, proof: String, passage: String,
        guard: suspend (dispatch: Boolean) -> Unit,
    ): String {
        val work = HighlightWork(guard)
        synchronized(this) {
            requireHighlight(who, operation, route)
            val device = devices[route.device] ?: deny()
            if (device.closed || device.operation != null || operation in handoffs || operation in actions || actions.size >= 200 ||
                !wordperch.server.http.uuidFormat.matches(operation)) deny()
            val task = PendingTask(operation, route.binding, "Reader", digest("session", epoch, who.session),
                when (device.kind) {
                    PassagePlan.kind -> PassagePlan.recipe
                    HighlightPractice.kind -> HighlightPractice.recipe
                    else -> NoteTrial.recipe
                },
                route.model, route.target.destination, route.target.billing, route.revision,
                passage, proof, now() + 70, nonce())
            if (device.kind == PassagePlan.kind) {
                if (!personalPassages || !PassagePlan.accepts(task, route.revision, device.models.keys)) deny()
            } else if (device.kind == HighlightPractice.kind) {
                if (!HighlightPractice.accepts(task)) deny()
            } else if (!NoteTrial.accepts(task, device.kind, route.revision, device.models.keys)) deny()
            device.operation = operation
            actions[operation] = Action(who, task, device.binding.device, highlight = work)
        }
        return try {
            withTimeoutOrNull(70_000) { work.result.await() } ?: deny()
        } finally {
            synchronized(this) {
                if (actions[operation]?.highlight === work) actions.remove(operation)
                devices[route.device]?.closed = true
            }
        }
    }

    /** Authenticate before expensive authorization checks. Never hold the broker
     * monitor over a library request. Recheck the rotating challenge on return. */
    suspend fun receive(event: RuntimeEvent): RuntimeReply {
        val work = synchronized(this) {
            prune()
            val device = devices[event.device] ?: deny()
            if (!device.highlight || event.action !in setOf("poll", "dispatch"))
                return accept(event, null)
            val action = device.operation?.let { actions[it] } ?: return accept(event, null)
            val current = action.highlight ?: deny()
            if (device.closed || event.challenge != device.challenge || event.result.isNotEmpty() ||
                !DeviceKey.verifies(device.binding.key, event.statement(device.binding), event.signature)) deny()
            requireCurrent(device)
            if (event.action == "dispatch") {
                if (action.status != "claimed" || event.plan != action.task.fingerprint() || current.releasing) deny()
                current.releasing = true
            } else if (event.plan.isNotEmpty() || action.status != "pending") deny()
            current
        }
        try {
            work.guard(event.action == "dispatch")
            return accept(event, work)
        } catch (failure: Throwable) {
            work.stop()
            throw failure
        }
    }

    // An invalidated session cannot leave a reader waiting on the full approval timeout.
    private fun requireCurrent(device: Device) {
        if (device.owner.current()) return
        if (device.highlight) {
            devices.remove(device.binding.device)
            prune()
        }
        deny()
    }

    @Synchronized fun challenge(id: String): RuntimeReply {
        prune()
        val device = devices[id] ?: deny()
        requireCurrent(device)
        return RuntimeReply("ready", device.challenge)
    }

    @Synchronized fun event(event: RuntimeEvent): RuntimeReply = accept(event, null)

    @Synchronized private fun accept(event: RuntimeEvent, checked: HighlightWork?): RuntimeReply {
        prune()
        val device = devices[event.device] ?: deny()
        if (event.challenge != device.challenge ||
            !DeviceKey.verifies(device.binding.key, event.statement(device.binding), event.signature)) deny()
        requireCurrent(device)
        if (device.closed && event.action != "disconnect") deny()
        if (device.highlight && event.action in setOf("poll", "dispatch")) {
            val work = device.operation?.let { actions[it]?.highlight }
            if (work !== checked) deny()
        }
        device.challenge = nonce()
        device.heartbeat = now()
        if (event.action == "catalog") {
            if ((!planTrials && !device.highlight) || !device.personal || device.revision.isNotEmpty() ||
                !event.plan.matches(Regex("[A-Za-z0-9_-]{43}")) || event.result.length > 6000) deny()
            val models = runCatching { Json.decodeFromString<Map<String, String>>(event.result) }.getOrNull() ?: deny()
            if (models.size !in 1..32 || models.values.distinct().size != models.size ||
                Json.encodeToString(models) != event.result ||
                models.any { !it.key.matches(Regex("[A-Za-z0-9_-]{43}")) || !PlanTrial.validLabel(it.value) }) deny()
            if (device.kind == PassagePlan.kind && (!personalPassages || models.size != 1)) deny()
            if (device.kind == HighlightPractice.kind && (!highlightPractice ||
                models.size != 1 || models.values.single() != HighlightPractice.label)) deny()
            device.revision = event.plan
            device.models = models
            return RuntimeReply("listed", device.challenge)
        }
        val action = actions.values.singleOrNull {
            it.device == event.device && it.status in listOf("pending", "claimed") && it.task.expires > now()
        }
        if (action != null && !action.owner.current()) {
            action.status = "cancelled"
            action.highlight?.stop()
            deny()
        }
        if (event.action == "poll") {
            val current = action?.takeIf { it.status == "pending" }
            current?.presented = true
            return RuntimeReply("ready", device.challenge, task = current?.task)
        }
        if (event.action == "disconnect") {
            if (device.highlight) {
                devices.remove(event.device)
                prune()
                return RuntimeReply("disconnected")
            }
            // A completed trial stays readable to the initiating session through its brief
            // result window. The reader's explicit DELETE removes it immediately.
            if (device.personal && device.closed) return RuntimeReply("disconnected")
            devices.remove(event.device)
            prune()
            return RuntimeReply("disconnected")
        }
        if (action == null || action.task.fingerprint() != event.plan) deny()
        if (device.personal && device.explainPath()?.matches(action.task.destination, action.task.billing) != true) deny()
        if (device.highlight) {
            if (action.highlight == null) deny()
            if (device.kind == PassagePlan.kind) {
                if (!personalPassages || !PassagePlan.accepts(action.task, device.revision, device.models.keys)) deny()
            } else if (device.kind == HighlightPractice.kind) {
                if (!highlightPractice || !HighlightPractice.accepts(action.task)) deny()
            } else if (!noteTrials || !NoteTrial.accepts(action.task, device.kind, device.revision, device.models.keys)) deny()
            return personalEvent(device, action, event)
        }
        if (device.personal) {
            if (!planTrials || !PlanTrial.accepts(action.task, device.kind, device.revision, device.models.keys)) deny()
            return personalEvent(device, action, event)
        }
        if (!Qualification.approved(action.task)) deny()
        when (event.action) {
            "claim" -> {
                if (action.status != "pending" || event.result.isNotEmpty()) deny()
                action.status = "claimed"
                return RuntimeReply("claimed", device.challenge, dispatch = event.plan)
            }
            "decline" -> if (action.status == "pending") action.status = "declined" else deny()
            "complete" -> {
                if (action.status != "claimed" || event.result != Qualification.fixtureAnswer) deny()
                action.answer = Qualification.fixtureAnswer
                action.status = "completed"
            }
            else -> deny()
        }
        return RuntimeReply(action.status, device.challenge)
    }

    private fun personalEvent(device: Device, action: Action, event: RuntimeEvent): RuntimeReply {
        if (event.action != "complete" && event.result.isNotEmpty()) deny()
        when (event.action) {
            "claim" -> {
                if (action.status != "pending") deny()
                action.status = "claimed"
                return RuntimeReply("claimed", device.challenge, dispatch = event.plan)
            }
            "dispatch" -> {
                if (action.status != "claimed" || action.released) deny()
                action.released = true
                return RuntimeReply("dispatch", device.challenge, dispatch = event.plan)
            }
            "decline" -> if (action.status == "pending") action.status = "declined" else deny()
            "failed", "limit", "changed" -> action.status = event.action
            "complete" -> {
                if (!action.released) deny()
                if (action.highlight != null) {
                    if (device.kind == PassagePlan.kind) {
                        if (!personalPassages || PassagePlan.answer(event.result, action.task.passage) == null) deny()
                    } else if (device.kind == HighlightPractice.kind) {
                        if (event.result != HighlightPractice.answer(action.task.passage)) deny()
                    } else if (!PlanTrial.validAnswer(event.result)) deny()
                } else {
                    if (!PlanTrial.validAnswer(event.result)) deny()
                    action.answer = event.result
                }
                action.status = "completed"
            }
            else -> deny()
        }
        device.closed = true
        if ((NoteTrial.supported(device.kind) || device.kind == PassagePlan.kind) && action.status != "completed") {
            device.outcome = DemoResult(action.task.id, action.status, model = device.models[action.task.model], kind = device.kind)
        }
        action.highlight?.let { if (action.status == "completed") it.result.complete(event.result) else it.stop() }
        return RuntimeReply(action.status, device.challenge)
    }
}
