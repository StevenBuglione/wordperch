package wordperch.plugin.testing.provider

import ch.qos.logback.classic.Logger
import ch.qos.logback.classic.LoggerContext
import ch.qos.logback.classic.spi.ILoggingEvent
import ch.qos.logback.classic.spi.ThrowableProxyUtil
import ch.qos.logback.core.AppenderBase
import java.io.ByteArrayOutputStream
import java.io.OutputStream
import java.io.PrintStream
import java.util.logging.Handler
import java.util.logging.LogRecord
import kotlin.test.assertFalse
import org.slf4j.LoggerFactory

/**
 * What a provider shows outside its results while a check runs: everything it logs through SLF4J or java.util.logging
 * at the levels configured, and everything it prints. The output still reaches the console. [close] puts every sink back.
 */
internal class LogWatch : AutoCloseable {
    private val text = StringBuffer()
    private val out = System.out
    private val err = System.err
    private val julRoot = java.util.logging.Logger.getLogger("")
    private val handler = object : Handler() {
        override fun publish(record: LogRecord) {
            text.append(record.message).append(' ').append(record.parameters?.joinToString(" ").orEmpty()).append('\n')
            record.thrown?.let { text.append(it.stackTraceToString()) }
        }
        override fun flush() {}
        override fun close() {}
    }
    private val root = (LoggerFactory.getILoggerFactory() as? LoggerContext)?.getLogger(org.slf4j.Logger.ROOT_LOGGER_NAME)
    private val appender = object : AppenderBase<ILoggingEvent>() {
        override fun append(event: ILoggingEvent) {
            text.append(event.formattedMessage).append('\n')
            event.throwableProxy?.let { text.append(ThrowableProxyUtil.asString(it)) }
        }
    }

    private fun tee(to: PrintStream) = PrintStream(object : OutputStream() {
        val line = ByteArrayOutputStream()
        override fun write(b: Int) {
            to.write(b)
            line.write(b)
            if (b == '\n'.code) flush()
        }
        override fun flush() {
            text.append(line.toString(Charsets.UTF_8))
            line.reset()
        }
    }, true)

    init {
        System.setOut(tee(out))
        System.setErr(tee(err))
        julRoot.addHandler(handler)
        root?.let { appender.context = it.loggerContext; appender.start(); it.addAppender(appender) }
    }

    fun text(): String {
        System.out.flush()
        System.err.flush()
        return text.toString()
    }

    override fun close() {
        System.out.flush()
        System.err.flush()
        System.setOut(out)
        System.setErr(err)
        julRoot.removeHandler(handler)
        root?.detachAppender(appender)
        appender.stop()
    }
}

/**
 * Collects what a check saw, the logs included, and checks at the end that none of it holds a secret: a sign-in code,
 * a key or a token. Every contract suite in this module checks this after each test.
 */
internal class SecretWatch : AutoCloseable {
    private val logs = LogWatch()
    private val seen = StringBuffer()

    /** Something the provider returned or threw: its text, and for a failure its detail and causes. */
    fun saw(vararg values: Any?) {
        for (value in values) when (value) {
            null -> Unit
            is Throwable -> {
                seen.append(value.toString()).append('\n')
                (value as? wordperch.plugin.api.ProviderFailure)?.detail?.let { seen.append(it).append('\n') }
                value.cause?.let { saw(it) }
            }
            else -> seen.append(value.toString()).append('\n')
        }
    }

    fun check(secrets: Collection<String>) {
        val all = seen.toString() + logs.text()
        for (secret in secrets.filter { it.length >= 6 }) assertFalse(secret in all, "a secret reached a log, a failure or a result")
    }

    override fun close() = logs.close()
}
