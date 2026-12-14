package wordperch.ui.screens.settings

import wordperch.client.ServerRelease
import wordperch.ui.tokens.Device
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.options_update_phone
import wordperch.ui.screens.resources.options_update_tablet
import wordperch.ui.screens.resources.options_update_tv
import wordperch.ui.screens.resources.options_update_web
import wordperch.ui.screens.resources.options_version_development
import wordperch.ui.screens.resources.options_version_newer
import wordperch.ui.screens.resources.options_version_up_to_date

/** Settings → About's quiet version line (#45): its value, and a second line when there is something to say. */
internal data class VersionLine(val value: String, val detail: String? = null)

/**
 * Compares this app's [build] with the one its server runs. One household release builds the server, web reader and
 * apps together, so a higher server build means a newer app is waiting. Build 0 is a development build on either side,
 * and is never compared. [server] is null until the server answers, or when it can't.
 */
internal fun versionLine(build: Int, label: String, server: ServerRelease?, device: Device): VersionLine = when {
    build <= 0 -> VersionLine(label, tr(Res.string.options_version_development))
    server == null || server.build <= 0 -> VersionLine("$build", label)
    server.build <= build -> VersionLine(tr(Res.string.options_version_up_to_date, build), label)
    else -> VersionLine("$build", tr(Res.string.options_version_newer, server.build, howToUpdate(device)))
}

/** How a reader gets the newer build on this kind of device, as the support record describes it. */
internal fun howToUpdate(device: Device): String = tr(when (device) {
    Device.WEB -> Res.string.options_update_web
    Device.TV -> Res.string.options_update_tv
    Device.PHONE -> Res.string.options_update_phone
    Device.TABLET -> Res.string.options_update_tablet
})
