package wordperch.server.providers

import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import java.security.MessageDigest
import java.util.concurrent.ConcurrentHashMap
import wordperch.intelligence.PassagePlan
import wordperch.intelligence.claude.*
import wordperch.server.install.secretToken
import wordperch.server.install.verifier
import wordperch.server.library.ReaderFailure
import wordperch.study.providers.*

/**
 * Each reader's own Claude plan, hosted on the household server (#69). The server runs Anthropic's unmodified
 * Claude binary with a separate `0700` profile per reader. Every method takes the signed-in reader and acts only
 * on that reader's profile. No method names another reader, so an administrator, another reader or a household
 * default cannot use a connection. There is no pooling, borrowing or fallback.
 *
 * Sign-in is Claude's own `claude auth login`: the reader opens Claude's page on their own device, and the one-time
 * code it shows is passed once to that reader's login process. A TV can only show a QR reference that the same
 * reader redeems on another device ([SignInStep]). Nothing here stores, logs or returns a credential or code.
 */
internal class ClaudeReaders(
    root: Path,
    private val binaries: ClaudeBinaries,
    private val now: () -> Long = { System.currentTimeMillis() / 1000 },
    private val session: (ClaudeInstall, ClaudeProfile) -> ClaudeSession = { install, profile -> ClaudeSession(install, profile) },
    /** Developer lab only: the raw Explain stream for canary checks. Never set by the server. */
    private val transcript: ((String) -> Unit)? = null,
) {
    private val root: Path = root.toAbsolutePath().normalize()
    private val flows = ConcurrentHashMap<String, Flow>()
    private val handoffs = ConcurrentHashMap<String, Handoff>()
    private val running = ConcurrentHashMap<String, ClaudeExplain>()

    private class Flow(val owner: String, val id: String, val signIn: ClaudeSignIn, val expires: Long)
    private class Handoff(val owner: String, val digest: ByteArray, val expires: Long)

    /** What a reader's device may show. The address is Claude's own page, never a WordPerch URL with a secret. */
    data class Pending(val id: String, val authorizeUrl: String, val domain: String, val expiresAt: Long) {
        override fun toString() = "Pending(redacted)"
    }

    data class QrReference(val reference: String, val expiresAt: Long) {
        override fun toString() = "QrReference(redacted)"
    }

    init {
        Files.createDirectories(this.root, PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")))
        require(!Files.isSymbolicLink(this.root))
        Files.setPosixFilePermissions(this.root, PosixFilePermissions.fromString("rwx------"))
    }

    /** One profile per reader, named by a digest so no reader identifier becomes a path. */
    private fun directory(reader: String): Path {
        ReaderConnection(Provider.CLAUDE, reader)
        val digest = MessageDigest.getInstance("SHA-256").digest("wordperch-claude-profile\u0000$reader".encodeToByteArray())
        return root.resolve(digest.joinToString("") { "%02x".format(it) }.take(32))
    }

    private fun profile(reader: String, create: Boolean): ClaudeProfile? {
        val path = directory(reader)
        if (!Files.exists(path, LinkOption.NOFOLLOW_LINKS)) {
            if (!create) return null
            Files.createDirectory(path, PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")))
        }
        return ClaudeProfile(path)
    }

    private fun install(): ClaudeInstall = try { binaries.resolve() } catch (_: ClaudeBinaryRefused) {
        throw ReaderFailure("claude_unavailable")
    }

    private fun prune() {
        val time = now()
        flows.values.filter { it.expires <= time }.forEach { flows.remove(it.id)?.signIn?.cancel() }
        handoffs.entries.removeIf { it.value.expires <= time }
    }

    fun status(reader: String): ClaudeAccount {
        val profile = profile(reader, create = false) ?: return ClaudeAccount.SIGNED_OUT
        return session(install(), profile).account()
    }

    /**
     * For a screen that can't open Claude's page itself, the TV included: a single-use reference for a QR code. It
     * carries no token, code or personal data and is bound to this reader. Showing it is the only step a TV takes.
     */
    fun handoff(reader: String, surface: SignInSurface): QrReference {
        check(SignInStep.SHOW_HANDOFF.allowedOn(surface))
        ReaderConnection(Provider.CLAUDE, reader)
        prune()
        if (handoffs.values.count { it.owner == reader } >= 3) throw ReaderFailure("claude_sign_in_busy")
        val reference = secretToken()
        val expires = now() + HANDOFF_SECONDS
        handoffs[reference.take(8)] = Handoff(reader, verifier(reference), expires)
        return QrReference(reference, expires)
    }

    /** The phone that scanned the QR code. A different signed-in reader, a reused or expired reference, or a TV fails. */
    fun redeem(reader: String, surface: SignInSurface, reference: String): Pending {
        if (!SignInStep.OPEN_PROVIDER.allowedOn(surface)) throw ReaderFailure("claude_sign_in_on_tv")
        prune()
        val key = reference.take(8)
        val held = handoffs[key]
        if (held == null || !MessageDigest.isEqual(held.digest, verifier(reference)) || !handoffs.remove(key, held))
            throw ReaderFailure("claude_handoff_invalid")
        if (held.owner != reader) throw ReaderFailure("claude_handoff_other_reader")
        return begin(reader, surface)
    }

    /** Starts Claude's own sign-in for this reader. One pending sign-in per reader at a time. */
    fun begin(reader: String, surface: SignInSurface): Pending {
        if (!SignInStep.OPEN_PROVIDER.allowedOn(surface)) throw ReaderFailure("claude_sign_in_on_tv")
        prune()
        flows.values.filter { it.owner == reader }.forEach { flows.remove(it.id)?.signIn?.cancel() }
        val profile = profile(reader, create = true)!!
        val flow = try { session(install(), profile).beginSignIn() } catch (_: ClaudeFailure) {
            throw ReaderFailure("claude_sign_in_failed")
        }
        val id = secretToken()
        val expires = now() + SIGN_IN_SECONDS
        flows[id] = Flow(reader, id, flow, expires)
        return Pending(id, flow.authorizeUrl, "claude.ai", expires)
    }

    /** Passes the reader's one-time code once to their own login process. Returns only the account category. */
    fun complete(reader: String, surface: SignInSurface, id: String, code: String): ClaudeAccount {
        if (!SignInStep.RELAY_CODE.allowedOn(surface)) throw ReaderFailure("claude_sign_in_on_tv")
        prune()
        val flow = flows[id]
        if (flow == null || flow.owner != reader || !flows.remove(id, flow)) throw ReaderFailure("claude_sign_in_invalid")
        return try { flow.signIn.submit(code) } catch (_: ClaudeFailure) { throw ReaderFailure("claude_sign_in_failed") }
    }

    fun cancelSignIn(reader: String, id: String) {
        val flow = flows[id] ?: return
        if (flow.owner == reader && flows.remove(id, flow)) flow.signIn.cancel()
    }

    /**
     * Claude's own sign-out in this reader's profile, then a status check. The profile is removed only when Claude
     * reports signed out. Returns false when sign-out is unconfirmed, so the reader can sign out at claude.ai.
     */
    fun disconnect(reader: String): Boolean {
        flows.values.filter { it.owner == reader }.forEach { flows.remove(it.id)?.signIn?.cancel() }
        running.remove(reader)?.cancel()
        val profile = profile(reader, create = false) ?: return true
        val after = runCatching { session(install(), profile).signOut() }.getOrNull()
        if (after != ClaudeAccount.SIGNED_OUT) return false
        profile.directory.toFile().deleteRecursively()
        return true
    }

    /** One approved passage for this reader, in this reader's profile only. One request per reader at a time. */
    fun explain(reader: String, passage: String): PassagePlan.Answer {
        val connection = ReaderConnection(Provider.CLAUDE, reader)
        if (!connection.permits(reader, Capability.explain, textOnly, setOf(Capability.explain)))
            throw ReaderFailure("intelligence_conflict")
        val profile = profile(reader, create = false) ?: throw ReaderFailure("claude_signed_out")
        val request = session(install(), profile).explain(transcript = transcript)
        if (running.putIfAbsent(reader, request) != null) throw ReaderFailure("claude_busy")
        try {
            return request.run(passage)
        } catch (failure: ClaudeFailure) {
            throw ReaderFailure(when (failure.problem) {
                ClaudeProblem.SIGNED_OUT -> "claude_signed_out"
                ClaudeProblem.ACCOUNT -> "claude_account"
                ClaudeProblem.CANCELLED -> "claude_cancelled"
                else -> "claude_failed"
            })
        } finally {
            running.remove(reader, request)
        }
    }

    fun cancel(reader: String) { running[reader]?.cancel() }

    companion object {
        const val SIGN_IN_SECONDS = 600L
        const val HANDOFF_SECONDS = 300L
    }
}
