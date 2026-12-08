package com.wordperch.tv

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.NetworkCapabilities
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.Inet4Address
import java.net.InetAddress
import java.net.URL
import javax.net.ssl.HttpsURLConnection

internal data class DiscoveredServer(
    val baseUrl: String,
    val host: String,
    val libraryConfigured: Boolean,
    val incompatible: Boolean = false,
)

internal data class TailnetScanResult(
    val tailnetDomain: String?,
    val peersScanned: Int,
    val servers: List<DiscoveredServer>,
)

internal const val TAILSCALE_MAGIC_DNS_IPV4 = "100.100.100.100"
private const val MAX_TAILNET_PEERS = 64

internal fun isTailscalePeerIpv4(ip: String, localIps: Set<String>): Boolean {
    if (ip == TAILSCALE_MAGIC_DNS_IPV4 || ip in localIps) return false
    val parts = ip.split('.')
    if (parts.size != 4) return false
    val b0 = parts[0].toIntOrNull() ?: return false
    val b1 = parts[1].toIntOrNull() ?: return false
    val b2 = parts[2].toIntOrNull() ?: return false
    val b3 = parts[3].toIntOrNull() ?: return false
    if (b2 !in 0..255 || b3 !in 0..255) return false
    // RFC 6598 CGNAT range used by Tailscale: 100.64.0.0/10
    return b0 == 100 && b1 in 64..127
}

internal fun extractTailnetDomain(domains: String?): String? {
    if (domains.isNullOrBlank()) return null
    return domains.split(Regex("[\\s,]+"))
        .map { it.trim().trim('.').lowercase() }
        .firstOrNull { it.endsWith(".ts.net") && it.length > ".ts.net".length }
}

internal fun normalizeTailnetHost(rawHost: String?, tailnetDomain: String?): String? {
    val cleaned = rawHost?.trim()?.trimEnd('.')?.lowercase() ?: return null
    if (cleaned.isEmpty() || !Regex("^[a-z0-9.-]+$").matches(cleaned)) return null
    // Ignore unresolved IPv4 literals returned by canonicalHostName
    if (Regex("^[0-9.]+$").matches(cleaned)) return null
    val fqdn = if ('.' in cleaned) cleaned else tailnetDomain?.let { "$cleaned.$it" } ?: return null
    val allowedSuffix = tailnetDomain?.let { ".$it" } ?: ".ts.net"
    return fqdn.takeIf { it.endsWith(allowedSuffix) || it.endsWith(".ts.net") }
}

internal fun candidateBaseUrls(hosts: List<String>, tailnetDomain: String?): List<String> {
    val orderedHosts = LinkedHashSet<String>()
    if (!tailnetDomain.isNullOrBlank()) {
        orderedHosts.add("wordperch.$tailnetDomain")
    }
    hosts.sorted().forEach { orderedHosts.add(it) }
    val urls = LinkedHashSet<String>()
    for (host in orderedHosts) {
        urls.add("https://$host")
        urls.add("https://$host:8443")
        urls.add("https://$host/wordperch")
    }
    return urls.filter { displayUrl(it) != null }
}

internal fun parseCapabilityProbe(baseUrl: String, statusCode: Int, body: String): DiscoveredServer? {
    val host = runCatching { java.net.URI(baseUrl).host }.getOrNull() ?: return null
    val json = runCatching { JSONObject(body) }.getOrNull() ?: return null
    if (statusCode == 426 && json.optString("code") == "display_client_incompatible") {
        return DiscoveredServer(baseUrl = baseUrl, host = host, libraryConfigured = false, incompatible = true)
    }
    if (statusCode != 200) return null
    if (json.optInt("apiMajor", -1) != 2 || !json.has("libraryConfigured")) return null
    val displayMajor = if (json.has("displayMajor")) json.optInt("displayMajor", 2) else 2
    val incompatible = displayMajor != 2
    return DiscoveredServer(
        baseUrl = baseUrl,
        host = host,
        libraryConfigured = !incompatible && json.optBoolean("libraryConfigured", false),
        incompatible = incompatible,
    )
}

private fun findTailnetLinkProperties(context: Context): LinkProperties? {
    val cm = context.getSystemService(ConnectivityManager::class.java) ?: return null
    @Suppress("DEPRECATION")
    val networks = buildList {
        cm.activeNetwork?.let(::add)
        cm.allNetworks.forEach { if (it !in this) add(it) }
    }
    return networks.firstNotNullOfOrNull { network ->
        val caps = cm.getNetworkCapabilities(network) ?: return@firstNotNullOfOrNull null
        val lp = cm.getLinkProperties(network) ?: return@firstNotNullOfOrNull null
        if (!caps.hasTransport(NetworkCapabilities.TRANSPORT_VPN)) return@firstNotNullOfOrNull null
        val hasTsDomain = extractTailnetDomain(lp.domains) != null
        val hasMagicDns = lp.dnsServers.any { it.hostAddress == TAILSCALE_MAGIC_DNS_IPV4 }
        if (hasTsDomain || hasMagicDns) lp else null
    }
}

private fun probeWordPerchServer(baseUrl: String): DiscoveredServer? {
    val endpoint = "${baseUrl.trimEnd('/')}/api/v2/capabilities?displayMajor=2"
    val connection = (runCatching { URL(endpoint).openConnection() }.getOrNull() as? HttpsURLConnection)
        ?: return null
    return try {
        connection.requestMethod = "GET"
        connection.instanceFollowRedirects = false
        connection.connectTimeout = 2000
        connection.readTimeout = 2500
        connection.setRequestProperty("Accept", "application/json")
        val code = connection.responseCode
        val stream = if (code in 200..299) connection.inputStream else connection.errorStream
        val body = stream?.bufferedReader()?.use { it.readText().take(8192) }.orEmpty()
        parseCapabilityProbe(baseUrl, code, body)
    } catch (_: Exception) {
        null
    } finally {
        connection.disconnect()
    }
}

internal suspend fun discoverTailnetWordPerchServers(context: Context): TailnetScanResult = withContext(Dispatchers.IO) {
    val lp = findTailnetLinkProperties(context)
        ?: return@withContext TailnetScanResult(tailnetDomain = null, peersScanned = 0, servers = emptyList())
    val tailnetDomain = extractTailnetDomain(lp.domains)
    val localIps = lp.linkAddresses
        .mapNotNull { (it.address as? Inet4Address)?.hostAddress }
        .toSet()
    val peerIps = lp.routes
        .asSequence()
        .filter { it.destination.prefixLength == 32 }
        .mapNotNull { (it.destination.address as? Inet4Address)?.hostAddress }
        .filter { isTailscalePeerIpv4(it, localIps) }
        .distinct()
        .take(MAX_TAILNET_PEERS)
        .toList()

    val limiter = Semaphore(12)
    val resolvedHosts = coroutineScope {
        peerIps.map { ip ->
            async {
                limiter.withPermit {
                    runCatching { InetAddress.getByName(ip).canonicalHostName }.getOrNull()
                        ?.let { normalizeTailnetHost(it, tailnetDomain) }
                }
            }
        }.awaitAll().filterNotNull().distinct()
    }

    val candidates = candidateBaseUrls(resolvedHosts, tailnetDomain)
    val found = coroutineScope {
        candidates.map { baseUrl ->
            async {
                limiter.withPermit { probeWordPerchServer(baseUrl) }
            }
        }.awaitAll().filterNotNull()
    }

    val sorted = found.sortedWith(
        compareByDescending<DiscoveredServer> { it.libraryConfigured && !it.incompatible }
            .thenBy { it.incompatible }
            .thenBy { it.baseUrl }
    )
    TailnetScanResult(
        tailnetDomain = tailnetDomain,
        peersScanned = peerIps.size,
        servers = sorted,
    )
}
