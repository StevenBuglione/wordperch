package wordperch.ui.catalog.preview

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.unit.Density
import org.jetbrains.skia.EncodedImageFormat
import wordperch.ui.kit.LocalTextOverflow
import java.io.File

/** Reuse the catalog's sharded runner. These scenes must never load a real library or session. */
@OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)
internal fun renderReview(folder: File) {
    folder.mkdirs()
    val (shard, count) = (System.getenv("WP_SHARD") ?: "0/1").split('/').map(String::toInt)
    val movie = System.getenv("WP_CHAT_PREVIEW") == "motion"
    var index = 0
    for (frame in Viewport.entries) {
        for (scene in Scene.entries) {
            if (index++ % count != shard) continue
            if (movie && (frame != Viewport.PHONE || scene != Scene.VOICE)) continue
            for (paper in listOf(false, true)) {
                if (paper && (scene == Scene.VOICE || scene == Scene.LISTEN)) continue
                val scale = if (frame.device == wordperch.ui.tokens.Device.PHONE) 2 else 1
                val tone = if (paper) "paper" else "dark"
                val tag = (frame.name + "-" + scene.name + "-" + tone).lowercase()
                val sample = Conversation(scene)
                val overflow = mutableSetOf<String>()
                val image = ImageComposeScene(frame.w * scale, frame.h * scale, Density(scale.toFloat())) {
                    CompositionLocalProvider(LocalTextOverflow provides { overflow.add(it) }) {
                        Review(sample, frame, paper, still = !movie)
                    }
                }
                try {
                    repeat(5) { image.render(it * 100_000_000L).close() }
                    val frames = if (movie) 240 else 1
                    repeat(frames) { i ->
                        val name = if (movie) "voice-" + i.toString().padStart(3, '0') else tag
                        image.render(500_000_000L + i * 1_000_000_000L / 30).use { pixels ->
                            pixels.encodeToData(EncodedImageFormat.PNG)!!.use { data ->
                                File(folder, "$name.png").writeBytes(data.bytes)
                            }
                        }
                    }
                    check(overflow.isEmpty()) { "Clipped type in $tag: $overflow" }
                    println("Rendered $tag")
                } finally {
                    image.close()
                }
            }
        }
    }
}
