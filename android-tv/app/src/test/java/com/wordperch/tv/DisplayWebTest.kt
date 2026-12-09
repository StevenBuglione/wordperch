package com.wordperch.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class DisplayWebTest {
    @Test
    fun acceptsStrictHttpsOriginsAndRejectsCredentialsOrQueries() {
        assertEquals(
            "https://venus.tail80c491.ts.net:8443/reader/?display=1",
            displayUrl("https://venus.tail80c491.ts.net:8443/"),
        )
        assertEquals(
            "https://wordperch.tail80c491.ts.net/prefix/reader/?display=1",
            displayUrl("https://wordperch.tail80c491.ts.net/prefix"),
        )
        assertNull(displayUrl("https://user:pass@venus.tail80c491.ts.net:8443"))
        assertNull(displayUrl("https://venus.tail80c491.ts.net:8443/?foo=bar"))
        assertNull(displayUrl("http://192.168.1.50:8785"))
        assertNull(displayUrl("http://venus.tail80c491.ts.net:8785"))
    }

    @Test
    fun enforcesStrictHttpsForLoopbackInReleaseBuilds() {
        val local = displayUrl("http://127.0.0.1:8785")
        val emulator = displayUrl("http://10.0.2.2:8785")
        if (BuildConfig.DEBUG) {
            assertEquals("http://127.0.0.1:8785/reader/?display=1", local)
            assertEquals("http://10.0.2.2:8785/reader/?display=1", emulator)
        } else {
            assertNull("Release builds must reject plain HTTP loopback", local)
            assertNull("Release builds must reject plain HTTP emulator loopback", emulator)
            assertEquals("", BuildConfig.PILOT_GATEWAY)
            assertEquals("", BuildConfig.PILOT_CA)
        }
    }
}
