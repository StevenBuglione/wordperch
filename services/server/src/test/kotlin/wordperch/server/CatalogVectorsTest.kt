package wordperch.server

import io.ktor.serialization.kotlinx.json.DefaultJson
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import wordperch.server.intelligence.AiModelCatalog
import wordperch.server.intelligence.OpenRouterModels
import wordperch.study.AiModel
import wordperch.study.AiModelAccount
import wordperch.study.IntelligencePreferences
import wordperch.study.ModelOption
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.Test

/**
 * The model catalogue's vectors (#268), `tests/fixtures/intelligence/catalog.json`: OpenRouter's public list as
 * [OpenRouterModels.parse] reads it (the synthetic `openrouter-models.json`, which tests/integration/router.py also
 * serves, and some broken bodies), and the account lines [AiModelCatalog] shows for each kind of account, encoded as
 * the routes encode them (Ktor's default JSON).
 */
class CatalogVectorsTest {
    private val models = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/intelligence/openrouter-models.json")

    @Test fun vectors() {
        val body = Files.readString(models)
        val listed = OpenRouterModels.parse(body)
        val saved = AiModelCatalog.openRouter
        val vectors = try {
            buildJsonObject {
                put("parsed", DefaultJson.encodeToJsonElement(ListSerializer(AiModel.serializer()), listed))
                put("broken", JsonArray(BROKEN.map { input ->
                    val out = runCatching { OpenRouterModels.parse(input).map { it.id } }
                    buildJsonObject {
                        put("body", input)
                        val ids = out.getOrNull()
                        if (ids != null) put("ids", DefaultJson.encodeToJsonElement(ListSerializer(String.serializer()), ids))
                        else put("refused", true)
                    }
                }))
                put("accounts", JsonArray(OPTIONS.map { option ->
                    buildJsonObject { put("option", option.json()); put("account", AiModelCatalog.account(option).json()) }
                }))
                put("openRouterAccounts", JsonArray(listOf(true, false).flatMap { catalogue ->
                    AiModelCatalog.openRouter = OpenRouterModels(fetch = { if (catalogue) body else null })
                    ROUTER_OPTIONS.flatMap { option ->
                        SETTINGS.map { settings ->
                            buildJsonObject {
                                put("catalogue", catalogue); put("option", option.json()); put("settings", DefaultJson.encodeToJsonElement(IntelligencePreferences.serializer(), settings))
                                put("account", AiModelCatalog.openRouterAccount(option, settings).json())
                            }
                        }
                    }
                }))
            }
        } finally {
            AiModelCatalog.openRouter = saved
        }
        IntelligenceVectors.check("catalog.json", vectors)
    }

    private fun ModelOption.json() = buildJsonObject {
        put("id", id); put("label", label); put("service", service); put("destination", destination)
        put("status", status); put("billing", billing)
    }

    private fun AiModelAccount.json() = DefaultJson.encodeToJsonElement(AiModelAccount.serializer(), this)

    private companion object {
        val BROKEN = listOf("{}", """{"data":{}}""", """{"data":[]}""", """{"data":null}""", "[]", "not json",
            """{"data":[{"id":"ok/model","name":7,"description":["x"],"context_length":"12","pricing":{"prompt":1,"completion":"x"}}]}""")

        val OPTIONS = listOf("ready", "needs_sign_in", "unreachable").flatMap { status ->
            listOf(
                ModelOption("account:claude", "claude-sonnet-4", "Claude", "anthropic", listOf("ask"), status, "allowance"),
                ModelOption("account:codex", "gpt-5-codex", "ChatGPT", "openai", listOf("ask"), status, "allowance"),
                ModelOption("account:openrouter", "synthetic/lantern-small:free", "OpenRouter", "openrouter", listOf("ask"), status, "credits"),
                ModelOption("account:openrouter", "synthetic/lantern-large", "OpenRouter", "OpenRouter", listOf("ask"), status, "credits"),
                ModelOption("account:other", "local-model", "Home model", "local", listOf("ask"), status, "none"),
            )
        }

        val ROUTER_OPTIONS = listOf("ready", "needs_sign_in").flatMap { status ->
            listOf(
                ModelOption("account:openrouter", "synthetic/lantern-small:free", "OpenRouter", "openrouter", listOf("ask"), status, "credits"),
                ModelOption("account:openrouter", "synthetic/not-listed", "OpenRouter", "openrouter", listOf("ask"), status, "credits"),
            )
        }

        val SETTINGS = listOf(
            IntelligencePreferences(),
            IntelligencePreferences(openRouterFreeOnly = false),
            IntelligencePreferences(openRouterFreeModel = "synthetic/apple:free"),
            IntelligencePreferences(openRouterFreeOnly = false, openRouterFreeModel = "synthetic/apple:free"),
            IntelligencePreferences(openRouterFreeModel = "synthetic/lantern-large"),
        )
    }
}
