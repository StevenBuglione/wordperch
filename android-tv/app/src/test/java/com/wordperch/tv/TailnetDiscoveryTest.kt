package com.wordperch.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TailnetDiscoveryTest {
    @Test
    fun filtersTailscaleCgnatPeersAndExcludesSelfAndMagicDns() {
        val local = setOf("100.119.98.30")
        assertTrue(isTailscalePeerIpv4("100.95.194.108", local))
        assertTrue(isTailscalePeerIpv4("100.64.0.1", local))
        assertTrue(isTailscalePeerIpv4("100.127.255.254", local))
        assertFalse(isTailscalePeerIpv4("100.119.98.30", local))
        assertFalse(isTailscalePeerIpv4(TAILSCALE_MAGIC_DNS_IPV4, local))
        assertFalse(isTailscalePeerIpv4("192.168.1.165", local))
        assertFalse(isTailscalePeerIpv4("100.63.255.255", local))
        assertFalse(isTailscalePeerIpv4("100.128.0.1", local))
    }

    @Test
    fun extractsTailnetSearchDomainAndNormalizesHosts() {
        val domain = extractTailnetDomain("tail80c491.ts.net mynetworksettings.com")
        assertEquals("tail80c491.ts.net", domain)
        assertNull(extractTailnetDomain("mynetworksettings.com lan"))

        assertEquals("venus.tail80c491.ts.net", normalizeTailnetHost("venus.tail80c491.ts.net.", domain))
        assertEquals("nixos.tail80c491.ts.net", normalizeTailnetHost("nixos", domain))
        assertNull(normalizeTailnetHost("100.95.194.108", domain))
        assertNull(normalizeTailnetHost("evil.example.com", domain))
    }

    @Test
    fun buildsOrderedHttpsCandidateBaseUrls() {
        val urls = candidateBaseUrls(listOf("venus.tail80c491.ts.net", "nixos.tail80c491.ts.net"), "tail80c491.ts.net")
        assertEquals(
            listOf(
                "https://wordperch.tail80c491.ts.net",
                "https://wordperch.tail80c491.ts.net:8443",
                "https://wordperch.tail80c491.ts.net/wordperch",
                "https://nixos.tail80c491.ts.net",
                "https://nixos.tail80c491.ts.net:8443",
                "https://nixos.tail80c491.ts.net/wordperch",
                "https://venus.tail80c491.ts.net",
                "https://venus.tail80c491.ts.net:8443",
                "https://venus.tail80c491.ts.net/wordperch",
            ),
            urls,
        )
    }
}
