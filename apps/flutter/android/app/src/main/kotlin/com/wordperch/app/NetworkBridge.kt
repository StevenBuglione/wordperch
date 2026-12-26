package com.wordperch.app

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Handler
import android.os.Looper
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodChannel

class NetworkBridge(context: Context, messenger: BinaryMessenger) {
    private val channel = MethodChannel(messenger, "wordperch/network")
    private val connections = context.getSystemService(ConnectivityManager::class.java)
    private val free = mutableSetOf<Network>()
    private val watcher = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            if (free.add(network) && free.size == 1) channel.invokeMethod("changed", null)
        }

        override fun onLost(network: Network) {
            free.remove(network)
        }
    }

    init {
        channel.setMethodCallHandler { call, reply ->
            if (call.method == "unmetered") reply.success(free.isNotEmpty()) else reply.notImplemented()
        }
        val wanted = NetworkRequest.Builder()
            .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
            .addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
            .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
            .addTransportType(NetworkCapabilities.TRANSPORT_ETHERNET)
            .build()
        connections.registerNetworkCallback(wanted, watcher, Handler(Looper.getMainLooper()))
    }

    fun dispose() {
        channel.setMethodCallHandler(null)
        connections.unregisterNetworkCallback(watcher)
    }
}
