package com.wordperch.app

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodChannel

class ReachBridge(private val activity: Activity, messenger: BinaryMessenger) {
    private val channel = MethodChannel(messenger, "wordperch/reach")
    private val connections = activity.getSystemService(ConnectivityManager::class.java)
    private val watcher = object : ConnectivityManager.NetworkCallback() {
        override fun onCapabilitiesChanged(network: Network, now: NetworkCapabilities) = tell()

        override fun onLinkPropertiesChanged(network: Network, link: LinkProperties) = tell()

        override fun onBlockedStatusChanged(network: Network, blocked: Boolean) = tell()

        override fun onLost(network: Network) = tell()
    }
    private var told: Pair<Network?, Boolean?>? = null

    init {
        channel.setMethodCallHandler { call, reply ->
            when (call.method) {
                "state" -> reply.success(state())
                "tailscale" -> reply.success(open(tailscale()))
                "store" -> reply.success(open(store()))
                "network" -> reply.success(
                    open(Intent(Settings.ACTION_WIFI_SETTINGS)) || open(Intent(Settings.ACTION_SETTINGS)),
                )
                else -> reply.notImplemented()
            }
        }
        connections.registerDefaultNetworkCallback(watcher, Handler(Looper.getMainLooper()))
    }

    fun dispose() {
        channel.setMethodCallHandler(null)
        connections.unregisterNetworkCallback(watcher)
    }

    private fun state(): Map<String, Any> {
        val network = connections.activeNetwork
        val now = connections.getNetworkCapabilities(network)
        val addresses = when (now?.hasTransport(NetworkCapabilities.TRANSPORT_VPN)) {
            true -> connections.getLinkProperties(network)?.linkAddresses.orEmpty()
            else -> emptyList()
        }
        return mapOf(
            "connected" to (now != null),
            "online" to (now?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) == true),
            "tunnels" to addresses.map { it.address.address },
            "tailscale" to (tailscale() != null),
            "store" to (store().resolveActivity(activity.packageManager) != null),
        )
    }

    private fun tailscale(): Intent? = with(activity.packageManager) {
        getLeanbackLaunchIntentForPackage(TAILSCALE) ?: getLaunchIntentForPackage(TAILSCALE)
    }

    private fun store() = Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=$TAILSCALE"))

    private fun open(place: Intent?): Boolean = try {
        if (place != null) activity.startActivity(place)
        place != null
    } catch (_: ActivityNotFoundException) {
        false
    }

    private fun tell() {
        val now = connections.activeNetwork to connections.getNetworkCapabilities(connections.activeNetwork)
            ?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
        if (now == told) return
        told = now
        channel.invokeMethod("changed", null)
    }

    private companion object {
        const val TAILSCALE = "com.tailscale.ipn"
    }
}
