package wordperch.connector

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.File
import java.security.KeyStore
import java.util.concurrent.TimeUnit
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.RequestBody.Companion.toRequestBody
import wordperch.study.providers.*

/** A handset or tablet is its own OAuth client. No app cookies or server-side credential relay. */
internal class AndroidAccounts(context: Context, server: String, private val reader: String) : PersonalAccounts {
    override val supported = setOf(Provider.CHATGPT, Provider.OPENROUTER)
    override val supportsPlanModels = true
    private val runtime = PersonalRuntime(server, reader, AndroidVault(context), Browser { target ->
        require(target.scheme == "https" && target.host in setOf("auth.openai.com", "openrouter.ai"))
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(target.toASCIIString()))
            .addCategory(Intent.CATEGORY_BROWSABLE).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }, ::AndroidTransport)

    override suspend fun perform(provider: Provider, action: AccountAction, slot: Int) = withContext(Dispatchers.IO) {
        runtime.run(AccountCommand(reader, provider, action, slot))
    }

    override suspend fun preferPlanModel(slot: Int, choice: String) = withContext(Dispatchers.IO) {
        runtime.run(AccountCommand(reader, Provider.CHATGPT, AccountAction.PREFER_MODEL, slot, choice))
    }
}

private class AndroidTransport(private val route: Route) : Transport {
    override fun send(call: Call): String = checked(Problem.NETWORK) {
        val endpoint = call.endpoint
        require(route.permits(endpoint))
        val request = Request.Builder().url(endpoint.url).header("Accept", "application/json")
            .header("Cache-Control", "no-store")
        call.body?.let { request.post(it.toRequestBody(requireNotNull(endpoint.contentType).toMediaType())) }
        call.bearer?.let { request.header("Authorization", "Bearer $it") }
        client.newCall(request.build()).execute().use { reply ->
            when (reply.code) {
                200 -> Unit
                400, 401 -> throw ProviderFailure(Problem.SIGN_IN)
                403 -> throw ProviderFailure(Problem.PLAN)
                402, 429 -> throw ProviderFailure(Problem.LIMIT)
                else -> throw ProviderFailure(Problem.NETWORK)
            }
            val source = reply.body.source()
            if (source.request(1048577)) throw ProviderFailure(Problem.INCOMPATIBLE)
            val bytes = source.readByteArray()
            try { bytes.decodeToString(throwOnInvalidSequence = true) } finally { bytes.fill(0) }
        }
    }

    companion object {
        private val client = OkHttpClient.Builder().followRedirects(false).followSslRedirects(false)
            .retryOnConnectionFailure(false).callTimeout(18, TimeUnit.SECONDS).build()
    }
}

/** Slot-bound AES-GCM records. Keystore keys stay non-exportable. No backup or preferences. */
internal class AndroidVault(private val context: Context) : Vault {
    private val key by lazy {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        store.getKey(ALIAS, null) as? SecretKey ?: KeyGenerator.getInstance("AES", "AndroidKeyStore").run {
            init(KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setKeySize(256).setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build())
            generateKey()
        }
    }
    private fun file(slot: String): AtomicFile {
        require(slot.matches(Regex("[A-Za-z0-9_-]{43}")))
        return AtomicFile(File(context.noBackupFilesDir, "account-$slot"))
    }
    override fun <T> exclusive(block: () -> T): T = synchronized(lock) { block() }
    override fun read(slot: String): String? {
        val file = file(slot)
        if (!file.baseFile.exists()) return null
        val record = file.readFully()
        require(record.size in 28..65564)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, record, 0, 12))
        cipher.updateAAD(slot.encodeToByteArray())
        val plain = cipher.doFinal(record, 12, record.size - 12)
        return try { plain.decodeToString(throwOnInvalidSequence = true) } finally { plain.fill(0) }
    }
    override fun replace(slot: String, value: String) {
        val file = file(slot)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key)
        require(cipher.iv.size == 12)
        cipher.updateAAD(slot.encodeToByteArray())
        val plain = value.encodeToByteArray()
        val encrypted = try { require(plain.size <= 65536); cipher.doFinal(plain) } finally { plain.fill(0) }
        val stream = file.startWrite()
        try {
            stream.write(cipher.iv)
            stream.write(encrypted)
            file.finishWrite(stream)
        } catch (failure: Exception) {
            file.failWrite(stream)
            throw failure
        }
        check(read(slot) == value)
    }
    override fun remove(slot: String) {
        file(slot).delete()
        check(read(slot) == null)
    }
    companion object {
        private const val ALIAS = "wordperch.personal.v1"
        private val lock = Any()
    }
}
