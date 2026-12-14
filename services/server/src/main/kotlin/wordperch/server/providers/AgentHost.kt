package wordperch.server.providers

import wordperch.intelligence.codex.CodexContainers
import wordperch.intelligence.codex.CodexFailure
import wordperch.intelligence.codex.CodexProblem
import wordperch.intelligence.opencode.OpenCodeContainers
import wordperch.intelligence.opencode.OpenCodeFailure
import wordperch.intelligence.opencode.OpenCodeProblem
import wordperch.intelligence.opencode.buildBundledRelayImage
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineFailure
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.PrepareImage
import wordperch.intelligence.sandbox.SandboxRefused
import wordperch.server.vault.CredentialVault
import java.nio.file.Path

/**
 * What every agent program on this server runs on (#175, #170): one rootless engine with readers' volumes named by
 * the key kept in the state folder, the volume helper image that ships with the server, the images [images] verified
 * (#177) and each program's egress proxy (#176). [runtime] is null when no rootless engine is ready, and every
 * program is then refused with [AgentClaude.NO_ENGINE]'s reason. Nothing ever falls back to a host process.
 */
internal class AgentHost(
    val runtime: AgentRuntime?,
    val images: AgentImages,
    val egress: AgentEgress,
    val runs: AgentRuns,
    prepare: (() -> String)? = null,
    relay: (() -> String)? = null,
    trustStore: Path = Path.of("/etc/ssl/certs/ca-certificates.crt"),
) {
    /** The volume helper image, built once when a program first needs it. */
    val prepare: () -> String = prepare ?: runtime?.let { r -> AgentEgress.lazyImage { PrepareImage.bundled(r) } }
        ?: { throw SandboxRefused(AgentClaude.NO_ENGINE) }

    /** The key relay's image (#157), built once from the relay that ships with the server. */
    val relay: () -> String = relay ?: runtime?.let { r -> AgentEgress.lazyImage { r.buildBundledRelayImage(trustStore) } }
        ?: { throw SandboxRefused(AgentClaude.NO_ENGINE) }

    /**
     * Readers' OpenRouter keys through OpenCode on this host (#157): each task gets the image verified just then and a
     * fresh key relay, behind OpenRouter's own proxy. A refusal is recorded in the owner's run log with its reason.
     */
    fun openCode(router: OpenRouterProvider, forReader: (String) -> OpenRouterProvider = { router }): OpenCodeProvider =
        OpenCodeProvider(router, { openCodeContainers() }, runs, forReader = forReader)

    private fun openCodeContainers(): OpenCodeContainers = try {
        val engine = runtime ?: throw SandboxRefused(AgentClaude.NO_ENGINE.replace("Claude", "OpenCode"))
        OpenCodeContainers(engine, images.verified(OpenCodeProvider.PROGRAM).image, relay(), { egress.url(OpenCodeContainers.PROVIDER) })
    } catch (refused: SandboxRefused) {
        runs.refused(OpenCodeProvider.PROGRAM, "other", refused.message ?: "Refused")
        throw OpenCodeFailure(OpenCodeProblem.SANDBOX, refused.message ?: "refused")
    } catch (failure: EngineFailure) {
        runs.refused(OpenCodeProvider.PROGRAM, "other", failure.message ?: "The container engine did not answer")
        throw OpenCodeFailure(OpenCodeProblem.SANDBOX, failure.message ?: "engine")
    }

    /** Readers' Claude on this host (#175). */
    fun claude(): ClaudeHosting = runtime?.let { AgentClaude(it, images, egress, prepare, runs) }
        ?: AgentClaude.unavailable(AgentClaude.NO_ENGINE, runs)

    /**
     * The operator's Codex on this host (#170): each step gets the image verified just then, behind Codex's own proxy.
     * A refusal is recorded in the owner's run log with its reason, and so is what became of each refreshed sign-in.
     */
    fun codex(vault: CredentialVault): CodexProvider = CodexProvider({ codexContainers() }, vault,
        credentials = { outcome, reason -> runs.credentials(CODEX, outcome, reason) })

    private fun codexContainers(): CodexContainers = try {
        val engine = runtime ?: throw SandboxRefused(AgentClaude.NO_ENGINE.replace("Claude", "Codex"))
        CodexContainers(engine, images.verified(CODEX).image, prepare()) { egress.url(CODEX) }
    } catch (refused: SandboxRefused) {
        runs.refused(CODEX, "other", refused.message ?: "Refused")
        throw CodexFailure(CodexProblem.SANDBOX, refused.message ?: "refused")
    } catch (failure: EngineFailure) {
        runs.refused(CODEX, "other", failure.message ?: "The container engine did not answer")
        throw CodexFailure(CodexProblem.SANDBOX, failure.message ?: "engine")
    }

    companion object {
        const val CODEX = CodexContainers.PROVIDER

        /** The server's own: the rootless engine at its standard place, if one is ready. */
        fun system(env: Map<String, String>, state: Path, images: AgentImages, egress: AgentEgress, runs: AgentRuns): AgentHost {
            val status = runCatching { EngineDiscovery.detect(EngineDiscovery.standard(env = { env[it]?.takeIf(String::isNotBlank) }), allowRootful = false) }
                .getOrNull() as? EngineStatus.Ready
            val trust = env["WORDPERCH_OPENCODE_TRUST_STORE"]?.trim()?.takeIf(String::isNotEmpty) ?: "/etc/ssl/certs/ca-certificates.crt"
            return AgentHost(status?.let { AgentRuntime(it, AgentClaude.volumeKey(state)) }, images, egress, runs, trustStore = Path.of(trust))
        }
    }
}
