package com.wordperch.app

import android.app.Activity
import android.content.Context
import android.content.pm.PackageManager
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.hardware.fingerprint.FingerprintManager
import android.os.Build
import android.os.CancellationSignal
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.annotation.RequiresApi
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.security.GeneralSecurityException
import java.security.KeyFactory
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.PrivateKey
import java.security.UnrecoverableKeyException
import java.security.spec.MGF1ParameterSpec
import java.security.spec.X509EncodedKeySpec
import java.util.concurrent.Executors
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.OAEPParameterSpec
import javax.crypto.spec.PSource
import javax.crypto.spec.SecretKeySpec

class BiometricsBridge(private val activity: Activity, messenger: BinaryMessenger) {
    private val channel = MethodChannel(messenger, "wordperch/biometrics")
    private val work = Executors.newSingleThreadExecutor()
    private val sealed = activity.getSharedPreferences("wordperch.biometrics", Context.MODE_PRIVATE)
    private var prompt: CancellationSignal? = null

    val prompting: Boolean get() = prompt != null

    init {
        channel.setMethodCallHandler(::handle)
    }

    fun dispose() {
        channel.setMethodCallHandler(null)
        prompt?.cancel()
        prompt = null
        work.shutdown()
    }

    private fun handle(call: MethodCall, reply: MethodChannel.Result) {
        val reason = call.argument<String>("reason")
        val name = call.argument<String>("name")
        val secret = call.argument<String>("secret")
        when {
            call.method == "available" -> reply.success(kind())
            Build.VERSION.SDK_INT < Build.VERSION_CODES.P ->
                reply.success(if (call.method == "release" || call.method == "forget") null else false)
            call.method == "confirm" && reason != null -> ask(reason, null) { passed, _ -> reply.success(passed) }
            call.method == "keep" && name != null && secret != null -> inBackground({ keep(name, secret) }, reply::success)
            call.method == "release" && name != null && reason != null -> release(name, reason, reply)
            call.method == "forget" && name != null -> inBackground({ forget(name) }) { reply.success(null) }
            call.method == "kept" && name != null -> inBackground({ opener(name) != null }, reply::success)
            else -> reply.notImplemented()
        }
    }

    private fun <T> inBackground(job: () -> T, done: (T) -> Unit) {
        work.execute {
            val value = job()
            activity.runOnUiThread { done(value) }
        }
    }

    private fun kind(): String {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.P) return "none"
        val fingerprint = hasFingerprint()
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return if (fingerprint) "fingerprint" else "none"
        val strong = activity.getSystemService(BiometricManager::class.java)
            ?.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG)
        return when {
            strong != BiometricManager.BIOMETRIC_SUCCESS -> "none"
            fingerprint -> "fingerprint"
            activity.packageManager.hasSystemFeature(PackageManager.FEATURE_FACE) -> "face"
            else -> "none"
        }
    }

    @Suppress("DEPRECATION")
    private fun hasFingerprint(): Boolean = try {
        activity.getSystemService(FingerprintManager::class.java)
            ?.let { it.isHardwareDetected && it.hasEnrolledFingerprints() } == true
    } catch (unavailable: SecurityException) {
        false
    }

    @RequiresApi(Build.VERSION_CODES.P)
    private fun ask(reason: String, cipher: Cipher?, done: (Boolean, Cipher?) -> Unit) {
        prompt?.cancel()
        val signal = CancellationSignal()
        prompt = signal
        var answered = false
        fun finish(passed: Boolean, opened: Cipher?) {
            if (answered) return
            answered = true
            if (prompt === signal) prompt = null
            done(passed, opened)
        }
        val builder = BiometricPrompt.Builder(activity)
            .setTitle(reason)
            .setNegativeButton(activity.getString(android.R.string.cancel), activity.mainExecutor) { _, _ ->
                finish(false, null)
            }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) builder.setConfirmationRequired(cipher == null)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            builder.setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG)
        }
        val answers = object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) =
                finish(true, result.cryptoObject?.cipher)

            override fun onAuthenticationError(code: Int, message: CharSequence?) = finish(false, null)
        }
        val dialog = builder.build()
        if (cipher == null) {
            dialog.authenticate(signal, activity.mainExecutor, answers)
        } else {
            dialog.authenticate(BiometricPrompt.CryptoObject(cipher), signal, activity.mainExecutor, answers)
        }
    }

    @RequiresApi(Build.VERSION_CODES.P)
    private fun release(name: String, reason: String, reply: MethodChannel.Result) {
        inBackground({ opener(name) }) { cipher ->
            if (cipher == null) {
                reply.success(null)
            } else {
                ask(reason, cipher) { _, opened -> reply.success(opened?.let { unseal(name, it) }) }
            }
        }
    }

    private fun alias(name: String) = "wordperch.biometrics.$name"

    private fun keys(): KeyStore = KeyStore.getInstance(STORE).apply { load(null) }

    private fun forget(name: String) {
        sealed.edit().remove(name).commit()
        try {
            keys().deleteEntry(alias(name))
        } catch (unavailable: GeneralSecurityException) {
            return
        }
    }

    @RequiresApi(Build.VERSION_CODES.P)
    private fun keep(name: String, secret: String): Boolean = try {
        forget(name)
        val rules = KeyGenParameterSpec.Builder(alias(name), KeyProperties.PURPOSE_DECRYPT)
            .setKeySize(2048)
            .setDigests(KeyProperties.DIGEST_SHA256)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_RSA_OAEP)
            .setUserAuthenticationRequired(true)
            .setInvalidatedByBiometricEnrollment(true)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            rules.setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG)
        }
        val pair = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_RSA, STORE)
            .apply { initialize(rules.build()) }.generateKeyPair()
        val open = KeyFactory.getInstance("RSA").generatePublic(X509EncodedKeySpec(pair.public.encoded))
        val content = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()
        val wrapped = Cipher.getInstance(WRAP).apply { init(Cipher.ENCRYPT_MODE, open, PADDING) }.doFinal(content.encoded)
        val sealing = Cipher.getInstance(SEAL).apply { init(Cipher.ENCRYPT_MODE, content) }
        val parts = listOf(wrapped, sealing.iv, sealing.doFinal(secret.toByteArray()))
        sealed.edit().putString(name, parts.joinToString(".") { Base64.encodeToString(it, Base64.NO_WRAP) }).commit()
    } catch (unavailable: GeneralSecurityException) {
        forget(name)
        false
    } catch (unavailable: IllegalStateException) {
        forget(name)
        false
    }

    private fun opener(name: String): Cipher? {
        if (!sealed.contains(name)) return null
        return try {
            val key = keys().getKey(alias(name), null) as? PrivateKey
            if (key == null) {
                forget(name)
                null
            } else {
                Cipher.getInstance(WRAP).apply { init(Cipher.DECRYPT_MODE, key, PADDING) }
            }
        } catch (changed: KeyPermanentlyInvalidatedException) {
            forget(name)
            null
        } catch (changed: UnrecoverableKeyException) {
            forget(name)
            null
        } catch (unavailable: GeneralSecurityException) {
            null
        }
    }

    private fun unseal(name: String, cipher: Cipher): String? = try {
        val (wrapped, iv, content) = sealed.getString(name, null).orEmpty().split(".")
            .map { Base64.decode(it, Base64.NO_WRAP) }
        val key = SecretKeySpec(cipher.doFinal(wrapped), "AES")
        String(Cipher.getInstance(SEAL).apply { init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, iv)) }.doFinal(content))
    } catch (unavailable: GeneralSecurityException) {
        null
    } catch (damaged: IllegalArgumentException) {
        null
    } catch (damaged: IndexOutOfBoundsException) {
        null
    }

    private companion object {
        const val STORE = "AndroidKeyStore"
        const val WRAP = "RSA/ECB/OAEPWithSHA-256AndMGF1Padding"
        const val SEAL = "AES/GCM/NoPadding"
        val PADDING = OAEPParameterSpec("SHA-256", "MGF1", MGF1ParameterSpec.SHA1, PSource.PSpecified.DEFAULT)
    }
}
