package wordperch.connector

import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.serialization.json.*
import wordperch.intelligence.PassagePlan
import wordperch.study.providers.*

/** Network-isolated browser test only. Exercise the real launcher, catalog, preference,
 * binding, approval, billing, response parser and revocation with an in-memory account. */
internal object PassageFixture {
    private const val text = "Elin handed the blue atlas to Rowan before the ferry sailed."

    @JvmStatic fun main(args: Array<String>) {
        val origin = args.single()
        // Keep native renderer diagnostics out of the three-message test protocol.
        val events = System.out
        System.setOut(System.err)
        val flutter = System.getProperty("wp.fixture.flutter")?.let { PassageWindow(java.nio.file.Path.of(it)) }
        val window = System.getProperty("wp.fixture.display")?.let { display ->
            check(display == System.getenv("DISPLAY") && display.matches(Regex(":[0-9]+")))
            // Optional desktop classpath. The real launcher depends on the connector,
            // so the connector cannot depend on the launcher at compile time.
            Class.forName("wordperch.personal.LocalApproval").getField("INSTANCE").get(null) as PassageReview
        }
        val vault = TestVault()
        val count = AtomicInteger()
        val finished = CountDownLatch(1)
        val transport = Transport { call ->
            when (call.endpoint) {
                Endpoint.MODELS -> {
                    check(call.body == null && call.bearer == "fixture-plan-access")
                    val atlas = """{"visibility":"list","slug":"internal-atlas","display_name":"Atlas"}"""
                    val birch = """{"visibility":"list","slug":"internal-birch","display_name":"Birch","input_modalities":["text"],"output_modalities":["text"]}"""
                    """{"models":[$atlas,$birch]}"""
                }
                Endpoint.REVOKE -> ""
                else -> error("Unexpected provider operation")
            }
        }
        val host = PassageHost(origin, vault, PassageReview { slot, model, passage, expires ->
            check(slot == 1 && model == "Birch" && passage == text)
            events.println("review")
            val allow = readln() == "allow"
            if (flutter != null) {
                flutter.allowOnce(slot, model, passage, expires).also { check(it == allow) }
            } else if (window == null) allow else {
                val keys = java.util.concurrent.CompletableFuture.runAsync { reviewKeys(allow) }
                val decision = window.allowOnce(slot, model, passage, expires)
                keys.get(10, TimeUnit.SECONDS)
                check(decision == allow)
                decision
            }
        }, { ChatGpt(vault, transport).visible(it) }) { token, packet ->
            check(token == "fixture-plan-access" && count.incrementAndGet() == 1)
            val request = Json.parseToJsonElement(packet).jsonObject
            check(request.keys == setOf("model", "instructions", "input", "store", "stream"))
            check(request["model"] == JsonPrimitive("internal-birch"))
            check(request["store"] == JsonPrimitive(false) && request["stream"] == JsonPrimitive(true))
            check(request["instructions"] == JsonPrimitive(PassagePlan.instructions))
            check(request["input"] == Json.parseToJsonElement("""[{"role":"user","content":"$text"}]"""))
            // The former one-word substitution repeated nine of eleven words
            // in a row and correctly triggered the study quality copy check.
            val answer = JsonPrimitive("""{"meaning":"Elin passed the atlas to Rowan before the ferry sailed.","evidence":"the blue atlas to Rowan"}""")
            """
                data: {"type":"response.created","sequence_number":0,"response":{"id":"id"}}

                data: {"type":"response.output_text.delta","sequence_number":1,"delta":$answer}

                data: {"type":"response.completed","sequence_number":2,"response":{"id":"id","model":"internal-birch","status":"completed","output":[{"type":"message","role":"assistant","status":"completed","content":[{"type":"output_text","text":$answer}]}]}}

                data: [DONE]
            """.trimIndent()
        }
        PersonalDesktop(origin, host) { reader ->
            val runtime = PersonalRuntime(origin, reader, vault, Browser { error("No browser") }) { transport }
            AccountHandler { request ->
                if (request.action == AccountAction.CONNECT) {
                    check(request.provider == Provider.CHATGPT && request.slot == 0)
                    val account = personalAccount(personalScope(origin, reader), request)
                    check(vault.connection(account) == null)
                    vault.save(account, Connection(Registration("test-client", "test-user"),
                        Session("fixture-plan-access", Long.MAX_VALUE, "fixture-plan-refresh", plan = true)))
                    AccountResult(AccountState.PLAN, Notice.FIRST_PLAN)
                } else runtime.run(request).also {
                    if (request.action == AccountAction.REVOKE) {
                        check(it.state == AccountState.SIGNED_OUT && it.notice == Notice.REVOKED && count.get() == 1)
                        events.println("revoked")
                        finished.countDown()
                    }
                }
            }
        }.use { desktop ->
            events.println(desktop.launch)
            check(finished.await(180, TimeUnit.SECONDS))
            readlnOrNull()
        }
    }

    /** The Python fixture starts a fresh Xvfb display for this JVM alone. */
    private fun reviewKeys(allow: Boolean) {
        val robot = java.awt.Robot()
        val focus = java.awt.KeyboardFocusManager.getCurrentKeyboardFocusManager()
        val frame = checkNotNull((1..100).firstNotNullOfOrNull {
            Thread.sleep(50)
            (focus.focusedWindow as? java.awt.Frame)?.takeIf { it.title == "WordPerch Personal" }
        })
        robot.delay(900)
        fun press(key: Int) {
            check(focus.focusedWindow === frame)
            robot.keyPress(key)
            robot.keyRelease(key)
            robot.waitForIdle()
        }
        if (allow) press(java.awt.event.KeyEvent.VK_TAB)
        robot.delay(300)
        val name = if (allow) "desktop-allow.png" else "desktop-cancel.png"
        val capture = java.io.File(System.getProperty("wp.fixture.shots"), name)
        check(javax.imageio.ImageIO.write(robot.createScreenCapture(frame.bounds), "png", capture))
        press(java.awt.event.KeyEvent.VK_ENTER)
    }
}
