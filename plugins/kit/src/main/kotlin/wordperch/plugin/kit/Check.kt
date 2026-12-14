package wordperch.plugin.kit

import java.io.File
import kotlin.system.exitProcess

/** `tools/plugin-kit/check <plugin folder or plugin.json>...`: prints a report for each and fails on any problem. */
fun main(args: Array<String>) {
    if (args.isEmpty()) {
        System.err.println("usage: tools/plugin-kit/check <plugin folder or plugin.json>...")
        exitProcess(2)
    }
    val reports = args.map { ManifestCheck.check(File(it)) }
    reports.forEach(::println)
    exitProcess(if (reports.all { it.ok }) 0 else 1)
}
