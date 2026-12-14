package wordperch.intelligence.sandbox

import java.time.Duration
import java.time.Instant
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledExecutorService
import java.util.concurrent.TimeUnit

/**
 * One agent program the server keeps an image for: its recipe, where its bytes come from, the files around it, and
 * the qualification smoke test a new image must pass. [unmanaged] marks a program the owner installed themselves,
 * which WordPerch still checks and sandboxes but does not update ("Unmanaged: updates are your responsibility").
 */
class HarnessPlan(
    val recipe: ImageRecipe,
    val source: ProgramSource,
    val layout: (ByteArray) -> ImageLayout,
    val smoke: SmokeTest,
    val unmanaged: Boolean = false,
)

/** The last check of one program: when it ran, what it did, and why it failed when it did. Shown to the owner. */
data class UpdateRecord(val at: Instant, val outcome: Outcome, val image: String?, val reasons: List<String> = emptyList()) {
    enum class Outcome { UPDATED, UNCHANGED, FAILED, WAITING_FOR_IDLE }
}

/**
 * The owner's update schedule (#154): once a day, and only when the program is idle. Each check builds the recipe's
 * image if it changed, verifies it and runs its smoke test, through [RecipeImages]; a failed check keeps the working
 * image and is recorded for the owner. While a program has a container running, its check waits and is retried
 * every [retry], so an update never replaces an image under a reader's request. [checkNow] is the owner's manual update.
 */
class ImageUpdates(
    private val images: RecipeImages,
    private val plans: () -> List<HarnessPlan>,
    private val busy: (program: String) -> Boolean,
    private val clock: () -> Instant = Instant::now,
    val interval: Duration = Duration.ofDays(1),
    val retry: Duration = Duration.ofMinutes(15),
) : AutoCloseable {
    private val records = ConcurrentHashMap<String, UpdateRecord>()
    private val due = ConcurrentHashMap<String, Instant>()
    private var executor: ScheduledExecutorService? = null

    /** The last check of each program. */
    val last: Map<String, UpdateRecord> get() = records.toMap()

    /** Checks every program that is due and idle. Returns what it did this time. Safe to call from a timer. */
    @Synchronized
    fun tick(): Map<String, UpdateRecord> {
        val now = clock()
        val done = mutableMapOf<String, UpdateRecord>()
        for (plan in plans()) {
            val program = plan.recipe.program
            if (due[program]?.isAfter(now) == true) continue
            done[program] = check(plan, now)
        }
        return done
    }

    /** The owner's manual update for one program; it still waits for idle. */
    @Synchronized
    fun checkNow(program: String): UpdateRecord {
        val plan = plans().firstOrNull { it.recipe.program == program } ?: throw SandboxRefused("No recipe for $program")
        return check(plan, clock())
    }

    private fun check(plan: HarnessPlan, now: Instant): UpdateRecord {
        val program = plan.recipe.program
        val record = if (runCatching { busy(program) }.getOrDefault(true)) {
            due[program] = now + retry
            UpdateRecord(now, UpdateRecord.Outcome.WAITING_FOR_IDLE, images.current(program))
        } else {
            due[program] = now + interval
            when (val update = images.update(plan.recipe, plan.source, plan.layout, plan.smoke)) {
                is ImageUpdate.Updated -> UpdateRecord(now, UpdateRecord.Outcome.UPDATED, update.image)
                is ImageUpdate.Unchanged -> UpdateRecord(now, UpdateRecord.Outcome.UNCHANGED, update.image)
                is ImageUpdate.Failed -> UpdateRecord(now, UpdateRecord.Outcome.FAILED, update.kept, update.reasons)
            }
        }
        records[program] = record
        return record
    }

    /** The owner's rollback (#177), never at the same time as an update. Returns the image now in use. */
    @Synchronized
    fun rollback(program: String): String = images.rollback(program)

    /** Each program's current and previous image, for the owner. */
    fun images(): Map<String, ProgramImages> = plans().associate { it.recipe.program to images.describe(it.recipe.program) }

    /** Starts the schedule on a daemon thread: a first check after [delay], then every few minutes for what is due. */
    @Synchronized
    fun start(delay: Duration = Duration.ofMinutes(2), every: Duration = Duration.ofMinutes(5)) {
        if (executor != null) return
        executor = Executors.newSingleThreadScheduledExecutor { Thread(it, "agent-image-updates").apply { isDaemon = true } }.also {
            it.scheduleWithFixedDelay({ runCatching { tick() } }, delay.toMillis(), every.toMillis(), TimeUnit.MILLISECONDS)
        }
    }

    @Synchronized
    override fun close() {
        executor?.shutdownNow()
        executor = null
    }
}
