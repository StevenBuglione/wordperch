package wordperch.personal

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.awt.ComposeWindow
import java.awt.Dimension
import java.awt.EventQueue
import java.awt.event.WindowAdapter
import java.awt.event.WindowEvent
import java.time.Instant
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import javax.swing.WindowConstants
import wordperch.connector.PassageReview
import wordperch.connector.launchPersonal
import wordperch.ui.kit.*
import wordperch.ui.tokens.Device

/** The signed request supplies the text and the local vault supplies the label.
 * The browser has no endpoint or ticket that can press Allow once. */
internal object LocalApproval : PassageReview {
    override fun allowOnce(accountNumber: Int, model: String, passage: String, expires: Long): Boolean {
        check(!EventQueue.isDispatchThread())
        val result = CompletableFuture<Boolean>()
        var window: ComposeWindow? = null
        fun decide(allow: Boolean) {
            result.complete(allow && Instant.now().epochSecond < expires)
        }
        EventQueue.invokeLater {
            if (result.isDone) return@invokeLater
            try {
                val frame = ComposeWindow()
                window = frame
                frame.title = "WordPerch Personal"
                frame.defaultCloseOperation = WindowConstants.DO_NOTHING_ON_CLOSE
                frame.addWindowListener(object : WindowAdapter() {
                    override fun windowClosing(event: WindowEvent) = decide(false)
                })
                frame.minimumSize = Dimension(370, 380)
                frame.size = Dimension(512, 560)
                frame.setLocationRelativeTo(null)
                frame.setContent {
                    CompositionLocalProvider(LocalFocusVisible provides true) {
                        WpTheme(Device.PHONE) {
                            PassageApproval(model, passage, real = true, account = accountNumber, decide = ::decide)
                        }
                    }
                }
                if (!result.isDone) frame.isVisible = true
            } catch (_: LinkageError) {
                // Native rendering can fail during window initialization. Deny
                // immediately instead of waiting for an invisible prompt to expire.
                decide(false)
            } catch (_: Exception) {
                decide(false)
            }
        }
        return try {
            result.completeOnTimeout(false, (expires * 1000 - System.currentTimeMillis()).coerceAtLeast(0),
                TimeUnit.MILLISECONDS).get()
        } finally {
            decide(false)
            EventQueue.invokeLater { window?.dispose() }
        }
    }
}

fun main(args: Array<String>) {
    launchPersonal(args.single().toInt(), LocalApproval)
}
