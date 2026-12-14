@file:OptIn(ExperimentalModalities::class)

package wordperch.plugin.testing.provider

import wordperch.plugin.api.ExperimentalModalities

/** Each modality's stand-in passes its contract, so #104, #72 and live voice start from a provider that already does. */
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

/** The live voice stand-in passes the voice contract (#202). */
class StandInRealtimeVoiceContractTest : RealtimeVoiceContract() {
    override fun subject() = object : Subject {
        override val provider = StandInRealtimeVoice()
        override val passage = "Mara left the old iron key with Jory beside the river. Then she walked home."
        override fun speech(words: String, finished: Boolean) = SyntheticSpeech.of(words, finished)
        override val live get() = provider.open
        override val sent get() = provider.sent
        override fun stallNext() = provider.stallNext()
    }
}

/** Declaring an action leaves the voice contract unchanged: with none offered, it proposes none (#202). */
class StandInVoiceActionsVoiceContractTest : RealtimeVoiceContract() {
    override fun subject() = object : Subject {
        override val provider = StandInVoiceActions()
        override val passage = "Mara left the old iron key with Jory beside the river. Then she walked home."
        override fun speech(words: String, finished: Boolean) = SyntheticSpeech.of(words, finished)
        override val live get() = provider.open
        override val sent get() = provider.sent
        override fun stallNext() = provider.stallNext()
    }
}

/** The action stand-in passes the action contract, on its own (#202). */
class StandInActionContractTest : ActionContract() {
    override fun subject() = object : Subject {
        private val provider = StandInVoiceActions()
        override val declaration = provider.declaration
        override val passage = "Mara left the old iron key with Jory beside the river. Then she walked home."
        override suspend fun turns(reader: String, offered: List<String>) =
            VoiceTurns.open(provider, reader, passage, offered) { words, finished -> SyntheticSpeech.of(words, finished) }
        override fun asking(action: String) = "Please $action this page."
        override fun declining(action: String) = "Don't $action this yet."
    }
}
