package com.wordperch.app

import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals
import wordperch.ui.tokens.Device

class ReaderLayoutTest {
    @Test fun unfoldingAndResizingLeaveShortPhoneAndRemoteLayoutsIntact() {
        val tablet = readerLayout(Device.PHONE, DpSize(600.dp, 980.dp))
        assertEquals(Device.TABLET, tablet)
        assertEquals(Device.TABLET, readerLayout(tablet, DpSize(980.dp, 600.dp)))
        assertEquals(Device.TABLET, readerLayout(tablet, DpSize.Unspecified))
        assertEquals(Device.TABLET, readerLayout(tablet, DpSize(0.dp, 100.dp)))
        assertEquals(Device.PHONE, readerLayout(tablet, DpSize(599.dp, 980.dp)))
        assertEquals(Device.PHONE, readerLayout(tablet, DpSize(874.dp, 402.dp)))
        assertEquals(Device.TV, readerLayout(Device.TV, DpSize(1920.dp, 1080.dp)))
    }
}
