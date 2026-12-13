package wordperch.connector

import java.io.Console
import java.time.Instant

/** Separate from LoginTransport. This opt-in test can only send the fixed WordPerch fixture. */
internal object ExplainLab {
    fun run(screen: Console, vault: Vault, account: Account, provider: ChatGpt) {
        val models = provider.visible(account).filter { it.supportsPlanExplain(true) }
        check(models.isNotEmpty())
        screen.printf("%nUsing ChatGPT plan • Choose one model%n")
        models.forEachIndexed { index, model -> screen.printf("  %d  %s (%s)%n", index + 1, model.title, model.slug) }
        val number = screen.readLine("Model number, or Enter to cancel  ")?.toIntOrNull() ?: return
        val selected = models.getOrNull(number - 1) ?: return
        fun now() = Instant.now().epochSecond
        val task = PlanExplain.prepare(vault, account, selected, now())
        screen.printf("%nExplain with %s • ChatGPT plan or available credits%n%s%n", selected.title, task.passage)
        val approved = screen.confirmExplanation()
        if (!approved) return
        var stage = "model check"
        try {
            val text = task.runOnce(vault, account, approved, ::now, { provider.visible(account) }) { token, packet ->
                stage = "HTTPS request"
                val result = exchange(token, packet) { status, size, mime, encoding ->
                    stage = "stream decoding"
                    screen.printf("HTTP %d • %d bytes • %s • %s%n", status, size, mime, encoding)
                }
                stage = "event validation"
                val frames = result.lineSequence().filter { it.startsWith("data:") }.count()
                screen.printf("Stream frames  %d%n", frames)
                result
            }
            screen.printf("%nStream and model verified for %s. Review the meaning and usefulness separately.%n%s%n", selected.slug, text)
        } catch (failure: Exception) {
            screen.printf("Stopped during %s. No retry.%n", stage)
            throw failure
        }
    }

    fun exchange(token: String, packet: String, report: (Int, Int, String, String) -> Unit) =
        PlanResponses.exchange(token, packet, report)

    fun decodeStream(bytes: ByteArray, encoding: String) = PlanResponses.decodeStream(bytes, encoding)
}
