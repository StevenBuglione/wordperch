@file:OptIn(ExperimentalModalities::class)

package wordperch.plugin.testing.provider

import wordperch.plugin.api.ExperimentalModalities

/** Each modality's stand-in passes its contract, so #104 and #72 start from a provider that already does. */
class StandInSpeechContractTest : SpeechContract() {
    override fun subject() = object : Subject {
        override val provider = StandInSpeech()
        override val text = "Mara left the old iron key with Jory beside the river."
        override val sent get() = provider.sent
        override fun stallNext() = provider.stallNext()
    }
}

class StandInTranscriptionContractTest : TranscriptionContract() {
    override fun subject() = object : Subject {
        override val provider = StandInTranscription()
        override val audio = "OggS-synthetic-recording".encodeToByteArray()
        override val mediaType = "audio/ogg"
        override val words = StandInTranscription.WORDS
        override val sent get() = provider.sent
        override fun stallNext() = provider.stallNext()
    }
}

class StandInImageDescriptionContractTest : ImageDescriptionContract() {
    override fun subject() = object : Subject {
        override val provider = StandInImageDescription()
        override val image = byteArrayOf(0x89.toByte(), 'P'.code.toByte(), 'N'.code.toByte(), 'G'.code.toByte()) + ByteArray(2000)
        override val mediaType = "image/png"
        override val context = listOf("An iron key on a riverbank.", "Figure 3: The key Mara left behind.")
        override val sent get() = provider.sent
        override fun stallNext() = provider.stallNext()
    }
}
