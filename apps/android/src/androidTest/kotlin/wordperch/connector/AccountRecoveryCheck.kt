package wordperch.connector

import android.app.Activity
import android.app.Instrumentation
import android.os.Bundle
import com.wordperch.app.BuildConfig
import wordperch.study.providers.AccountAction
import wordperch.study.providers.AccountCommand
import wordperch.study.providers.Provider

/** Each invocation starts a fresh app process. The test APK has no sign-in or network code. */
class AccountRecoveryCheck : Instrumentation() {
    private lateinit var options: Bundle

    override fun onCreate(arguments: Bundle) {
        options = arguments
        start()
    }

    override fun onStart() {
        val passed = runCatching {
            check(BuildConfig.DEBUG)
            val vault = AndroidVault(targetContext)
            val phase = requireNotNull(options.getString("phase"))
            if (phase == "departure") seedReminders(vault) else checkRecovery(vault, phase)
        }.isSuccess
        finish(if (passed) Activity.RESULT_OK else Activity.RESULT_CANCELED, Bundle().apply {
            putString("recovery", if (passed) "passed" else "failed")
            putInt("process", android.os.Process.myPid())
        })
    }

    /** Disposable loopback reader only. Never replace an existing account or store a credential. */
    private fun seedReminders(vault: Vault) {
        val port = requireNotNull(options.getString("port")).toInt()
        require(port in 1024..65535)
        val reader = requireNotNull(options.getString("reader"))
        val scope = personalScope("http://127.0.0.1:$port", reader)
        val chat = personalAccount(scope, AccountCommand(reader, Provider.CHATGPT, AccountAction.STATUS, 1))
        val key = personalAccount(scope, AccountCommand(reader, Provider.OPENROUTER, AccountAction.STATUS))
        vault.exclusive {
            check(vault.connection(chat) == null && vault.connection(key) == null)
            vault.save(chat, Connection(recovery = Recovery.CHECK_PROVIDER))
            vault.save(key, Connection(recovery = Recovery.LOCAL_ONLY))
        }
    }
}
