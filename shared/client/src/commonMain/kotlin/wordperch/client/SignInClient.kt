package wordperch.client

import wordperch.library.ProviderId
import io.ktor.client.request.get
import io.ktor.http.HttpMethod
import io.ktor.http.encodeURLParameter
import kotlinx.serialization.Serializable

/*
 * Sign-in with the owner's identity provider, beside the Kavita sign-in, and the permissions the owner sets for
 * each reader. The provider's sign-in runs in the browser: the app navigates to [oidcStartUrl] and the server
 * brings the browser back to the reader app with a short result code, never a token.
 */

@Serializable data class OidcMethod(val name: String)
@Serializable data class SignInMethods(val kavita: Boolean = true, val oidc: OidcMethod? = null)
@Serializable data class OidcLink(val linkedAt: Long, val signedInAt: Long? = null)
@Serializable data class ReaderSignIn(val kavita: Boolean = true, val oidc: OidcMethod? = null, val linked: OidcLink? = null)

/** What the owner lets one reader do. Everything is allowed until the owner narrows it; null libraries means all. */
@Serializable data class ReaderPermissions(
    val libraries: List<ProviderId>? = null,
    val download: Boolean = true,
    val upload: Boolean = true,
    val metadata: Boolean = true,
    val intelligence: Boolean = true,
    /** Requests sent to a model in any 24 hours; null for no limit. */
    val dailyRequests: Int? = null,
    /** Requests sent to a model in any 30 days; null for no limit. */
    val monthlyRequests: Int? = null,
)
@Serializable data class KavitaLibraryChoice(val id: ProviderId, val name: String)
@Serializable data class ReaderPermissionsPage(
    val reader: String,
    val name: String,
    val permissions: ReaderPermissions = ReaderPermissions(),
    val libraries: List<KavitaLibraryChoice> = emptyList(),
    val librariesAvailable: Boolean = true,
    val oidcLinked: Boolean = false,
    /** The reader's totals, for the owner: counts and reported costs only. */
    val usage: wordperch.study.UsageSummary? = null,
    /** The email the owner expects this reader to sign in with at the provider (#138). */
    val signInEmail: String? = null,
    /** "owner" when the owner set these by hand, "groups" when the provider's groups did, or null for the default. */
    val setBy: String? = null,
    /** The provider groups named at the reader's last sign-in. */
    val groups: List<String> = emptyList(),
)

/** What members of a provider group may do (#138). A reader in several groups gets everything any of them allows. */
@Serializable data class GroupPermission(
    val group: String,
    val libraries: List<ProviderId>? = null,
    val download: Boolean = true,
    val upload: Boolean = true,
    val metadata: Boolean = true,
    val intelligence: Boolean = true,
)

/** The owner's identity provider, password sign-in and group permissions. Never the client secret. */
@Serializable data class IdentitySetup(
    /** "environment" when the server's environment sets the provider, "admin" when the owner did, or null. */
    val source: String? = null,
    val issuer: String? = null,
    val clientId: String? = null,
    val name: String? = null,
    val hasSecret: Boolean = false,
    val roleClaim: String = "groups",
    val adminGroups: List<String> = emptyList(),
    val readerGroups: List<String> = emptyList(),
    val redirectUri: String = "",
    val logoutUri: String = "",
    val passwordSignIn: Boolean = true,
    val passwordSignInForced: Boolean = false,
    val groups: List<GroupPermission> = emptyList(),
)

/** A null [clientSecret] keeps the kept one; an empty one removes it. */
@Serializable data class IdentitySetupChange(
    val issuer: String,
    val clientId: String,
    val clientSecret: String? = null,
    val name: String,
    val roleClaim: String = "groups",
    val adminGroups: List<String> = emptyList(),
    val readerGroups: List<String> = emptyList(),
)
@Serializable private data class PasswordSignInChange(val on: Boolean)
@Serializable private data class ReaderSignInEmail(val email: String?)

/** The sign-in methods this server offers, before anyone signs in. */
suspend fun WordPerchClient.signInMethods(): SignInMethods = http.get("api/v2/auth/methods").expect()

/** Where the browser goes to sign in with the identity provider, or to link it to the signed-in reader. */
fun WordPerchClient.oidcStartUrl(link: Boolean = false): String =
    "$baseUrl/api/v2/auth/oidc/start?intent=" + (if (link) "link" else "sign-in").encodeURLParameter()

/** How the signed-in reader can sign in, and whether their provider account is linked. */
suspend fun WordPerchClient.readerSignIn(): ReaderSignIn = http.get("api/v2/me/sign-in").expect()

/** Stops the provider account signing this reader in. Sessions already open stay. */
suspend fun WordPerchClient.unlinkOidc() {
    change(HttpMethod.Delete, "api/v2/me/sign-in/oidc").expect<Unit>()
}

suspend fun WordPerchClient.readerPermissions(reader: String): ReaderPermissionsPage =
    http.get("api/v2/admin/readers/$reader/permissions").expect()

suspend fun WordPerchClient.changeReaderPermissions(reader: String, permissions: ReaderPermissions): ReaderPermissionsPage =
    change(HttpMethod.Put, "api/v2/admin/readers/$reader/permissions") { json(permissions) }.expect()

suspend fun WordPerchClient.identitySetup(): IdentitySetup = http.get("api/v2/admin/sign-in").expect()

/** Saves the owner's provider after the server checks its discovery document. */
suspend fun WordPerchClient.saveIdentitySetup(change: IdentitySetupChange): IdentitySetup =
    change(HttpMethod.Put, "api/v2/admin/sign-in") { json(change) }.expect()

suspend fun WordPerchClient.removeIdentitySetup(): IdentitySetup = change(HttpMethod.Delete, "api/v2/admin/sign-in").expect()

suspend fun WordPerchClient.passwordSignIn(on: Boolean): IdentitySetup =
    change(HttpMethod.Put, "api/v2/admin/sign-in/password") { json(PasswordSignInChange(on)) }.expect()

suspend fun WordPerchClient.groupPermissions(groups: List<GroupPermission>): IdentitySetup =
    change(HttpMethod.Put, "api/v2/admin/sign-in/groups") { json(groups) }.expect()

/** Sets or clears the email the owner expects [reader] to sign in with at the provider. */
suspend fun WordPerchClient.readerSignInEmail(reader: String, email: String?): ReaderPermissionsPage =
    change(HttpMethod.Put, "api/v2/admin/readers/$reader/sign-in") { json(ReaderSignInEmail(email)) }.expect()

/** Unlinks [reader]'s provider account. */
suspend fun WordPerchClient.unlinkReaderOidc(reader: String): ReaderPermissionsPage =
    change(HttpMethod.Delete, "api/v2/admin/readers/$reader/sign-in/oidc").expect()

/** Hands [reader] back to their provider groups, keeping their request limits. */
suspend fun WordPerchClient.useGroupPermissions(reader: String): ReaderPermissionsPage =
    change(HttpMethod.Delete, "api/v2/admin/readers/$reader/permissions").expect()

/** What a `?signin=` result code the server sent the browser back with means, for the reader. Null for success. */
fun signInResultMessage(code: String, provider: String): String? = when (code) {
    "signed_in", "owner_signed_in" -> null
    "oidc_linked" -> "Your $provider account is linked. You can use it to sign in from now on."
    "oidc_not_linked" -> "That $provider account isn't linked to a reader here yet. Ask the owner to add your email, or sign in with Kavita once and link it in Settings."
    "oidc_identity_in_use" -> "That $provider account is already linked to another reader."
    "oidc_role_denied" -> "Your $provider account isn't allowed to use this server. Ask the owner."
    "oidc_cancelled" -> "Sign-in with $provider was cancelled."
    "oidc_state_invalid" -> "That sign-in expired or was started elsewhere. Try again."
    "oidc_reader_inactive" -> "Your reader account is paused. Sign in with Kavita to restore it."
    "oidc_unavailable", "oidc_issuer_mismatch", "oidc_pkce_unsupported", "oidc_misconfigured" -> "$provider isn't answering as expected. Try again, or tell the owner."
    "sign_in_required" -> "Sign in first, then link your $provider account."
    else -> "Sign-in with $provider didn't finish. Try again."
}
