package wordperch.plugin.kit

import java.io.File
import kotlin.system.exitProcess

/**
 * The retired Java plugin system's manifest check (plugin API 1, JARs): prints a report for each plugin folder or
 * plugin.json and fails on any problem. `tools/plugin-kit/check` runs `wordperch-plugin check` for plugin API 2 since
 * #269; this stays for the JAR samples until M10 removes them.
 */
fun main(args: Array<String>) {
    if (args.isEmpty()) {
        System.err.println("usage: kit <JAR plugin folder or plugin.json>...")
        exitProcess(2)
    }
    val reports = args.map { ManifestCheck.check(File(it)) }
    reports.forEach(::println)
    exitProcess(if (reports.all { it.ok }) 0 else 1)
}
