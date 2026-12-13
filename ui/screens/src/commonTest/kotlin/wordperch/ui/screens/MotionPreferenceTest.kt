package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import kotlin.test.*
import wordperch.client.KeyValueStore
import wordperch.ui.tokens.Device

class MotionPreferenceTest {
    private class Screen : Platform {
        override val device = Device.PHONE
        override val deviceName = "Fixture"
        override fun openUrl(url: String) = Unit
        override val store = object : KeyValueStore {
            private val data = mutableMapOf<String, String>()
            override fun get(key: String) = data[key]
            override fun put(key: String, value: String) { data[key] = value }
            override fun remove(key: String) { data.remove(key) }
        }
        override var systemReduceMotion = true
        var observer: (() -> Unit)? = null
        override fun watchMotion(changed: () -> Unit): () -> Unit {
            observer = changed
            return { observer = null }
        }
    }

    @Test fun systemChangesTakeEffectWithoutOverwritingTheReadersPreference() = runTest {
        val screen = Screen()
        val app = AppModel(screen, backgroundScope)
        assertTrue(app.reduceMotion)
        val stop = app.watchMotion()
        app.reduceMotion(false)
        assertTrue(app.reduceMotion)
        screen.systemReduceMotion = false
        screen.observer!!.invoke()
        assertFalse(app.reduceMotion)
        app.reduceMotion(true)
        for (system in listOf(true, false)) {
            screen.systemReduceMotion = system
            screen.observer!!.invoke()
            assertTrue(app.reduceMotion)
            assertEquals("on", screen.store.get("a11y.motion"))
        }
        stop()
        assertNull(screen.observer)
    }
}
