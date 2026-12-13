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
        val host = PassageHost(origin, vault, PassageReview { slot, model, passage, _ ->
            check(slot == 1 && model == "Birch" && passage == text)
            println("review")
            readln() == "allow"
        }, { ChatGpt(vault, transport).visible(it) }) { token, packet ->
            check(token == "fixture-plan-access" && count.incrementAndGet() == 1)
            val request = Json.parseToJsonElement(packet).jsonObject
            check(request.keys == setOf("model", "instructions", "input", "store", "stream"))
            check(request["model"] == JsonPrimitive("internal-birch"))
            check(request["store"] == JsonPrimitive(false) && request["stream"] == JsonPrimitive(true))
            check(request["instructions"] == JsonPrimitive(PassagePlan.instructions))
            check(request["input"] == Json.parseToJsonElement("""[{"role":"user","content":"$text"}]"""))
            val answer = JsonPrimitive("""{"meaning":"Elin passed the blue atlas to Rowan before the ferry sailed.","evidence":"the blue atlas to Rowan"}""")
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
                        println("revoked")
                        finished.countDown()
                    }
                }
            }
        }.use { desktop ->
            println(desktop.launch)
            check(finished.await(180, TimeUnit.SECONDS))
            readlnOrNull()
        }
    }
}
