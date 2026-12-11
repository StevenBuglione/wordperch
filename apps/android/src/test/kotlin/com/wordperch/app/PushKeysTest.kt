package com.wordperch.app

import java.security.interfaces.ECPublicKey
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

/** The phone opens messages exactly as RFC 8291 Appendix A seals them, and nothing sealed for another device. */
class PushKeysTest {
    private fun b(t: String) = PushKeys.unb64(t)

    @Test
    fun theRfcExampleOpens() {
        val keys = PushKeys.keys(
            b("BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4"),
            b("q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94"),
        )
        val body = b("DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8") +
            b("8pfeW0KbunFT06SuDKoJH9Ql87S1QUrdirN6GcG7sFz1y1sqLgVi1VhjVkHsUoEsbI_0LpXMuGvnzQ")
        val auth = b("BTBZMqHH6r4Tts7J_aSIgg")
        assertEquals("When I grow up, I want to be a watermelon", PushKeys.decrypt(body, keys, auth).decodeToString())
        assertFailsWith<Exception> { PushKeys.decrypt(body, PushKeys.newKeys(), auth) }
        assertFailsWith<Exception> { PushKeys.decrypt(body, keys, ByteArray(16)) }
    }

    @Test
    fun keysSurviveBeingStored() {
        val made = PushKeys.newKeys()
        val back = PushKeys.keys(PushKeys.raw(made.public as ECPublicKey), PushKeys.raw(made.private as java.security.interfaces.ECPrivateKey))
        assertContentEquals((made.public as ECPublicKey).encoded, back.public.encoded)
        assertFailsWith<IllegalArgumentException> { PushKeys.publicKey(ByteArray(65).also { it[0] = 4 }) }
    }
}
