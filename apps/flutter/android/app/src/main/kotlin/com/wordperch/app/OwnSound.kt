package com.wordperch.app

import android.media.AudioFormat
import android.media.AudioTrack

class OwnSound {
    private var silence: AudioTrack? = null

    fun claimButtons() {
        close()
        val still = ByteArray(RATE)
        try {
            silence = AudioTrack.Builder()
                .setAudioAttributes(MusicBridge.MUSIC)
                .setAudioFormat(
                    AudioFormat.Builder()
                        .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                        .setSampleRate(RATE)
                        .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                        .build(),
                )
                .setTransferMode(AudioTrack.MODE_STATIC)
                .setBufferSizeInBytes(still.size)
                .build()
                .apply {
                    write(still, 0, still.size)
                    play()
                }
        } catch (refused: RuntimeException) {
            close()
        }
    }

    fun close() {
        silence?.release()
        silence = null
    }

    private companion object {
        const val RATE = 16_000
    }
}
