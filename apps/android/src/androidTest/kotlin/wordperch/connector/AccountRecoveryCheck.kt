package wordperch.connector

import android.app.Activity
import android.app.Instrumentation
import android.os.Bundle
import com.wordperch.app.BuildConfig

/** Each invocation starts a fresh app process. The test APK has no sign-in or network code. */
class AccountRecoveryCheck : Instrumentation() {
    private lateinit var phase: String

    override fun onCreate(arguments: Bundle) {
        phase = requireNotNull(arguments.getString("phase"))
        start()
    }

    override fun onStart() {
        val passed = runCatching {
            check(BuildConfig.DEBUG)
            checkRecovery(AndroidVault(targetContext), phase)
        }.isSuccess
        finish(if (passed) Activity.RESULT_OK else Activity.RESULT_CANCELED, Bundle().apply {
            putString("recovery", if (passed) "passed" else "failed")
            putInt("process", android.os.Process.myPid())
        })
    }
}
