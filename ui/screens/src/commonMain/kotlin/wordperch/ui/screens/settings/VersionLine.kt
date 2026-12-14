package wordperch.ui.screens.settings

import wordperch.client.ServerRelease
import wordperch.ui.tokens.Device

/** Settings → About's quiet version line (#45): its value, and a second line when there is something to say. */
internal data class VersionLine(val value: String, val detail: String? = null)

/**
 * Compares this app's [build] with the one its server runs. One household release builds the server, web reader and
 * apps together, so a higher server build means a newer app is waiting. Build 0 is a development build on either side,
 * and is never compared. [server] is null until the server answers, or when it can't.
 */
internal fun versionLine(build: Int, label: String, server: ServerRelease?, device: Device): VersionLine = when {
    build <= 0 -> VersionLine(label, "A development build")
    server == null || server.build <= 0 -> VersionLine("$build", label)
    server.build <= build -> VersionLine("$build · Up to date", label)
    else -> VersionLine("$build", "A newer version is on your server (build ${server.build}). " + howToUpdate(device))
}

/** How a reader gets the newer build on this kind of device, as the support record describes it. */
internal fun howToUpdate(device: Device): String = when (device) {
    Device.WEB -> "Reload this page to get it."
    Device.TV -> "Ask your server's admin to install it on this TV."
    Device.PHONE -> "Ask your server's admin to install it on this phone."
    Device.TABLET -> "Ask your server's admin to install it on this tablet."
}
