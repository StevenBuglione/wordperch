package wordperch.connector

import java.nio.ByteBuffer
import java.util.concurrent.Flow
import kotlin.test.*
import wordperch.intelligence.*

class ProviderLabTest {
    private val binding = Binding("https://lab.invalid", "one", "reader", "lab", "test")

    @Test fun loginPromptsWaitForAnExplicitDecisionAndStopOnEndOfInput() {
        val attempts = ArrayDeque(listOf("", " ", "yes", "continue", " coNnecT ", "skip"))
        assertTrue(ProviderLab.confirmLogin { attempts.removeFirst() })
        assertEquals(listOf("skip"), attempts.toList())
        assertFalse(ProviderLab.confirmLogin { attempts.removeFirst() })
        assertFalse(ProviderLab.confirmLogin { null })
    }

    @Test fun chatGptUsesAPersistentUuidUrnIncludingForTheFirstDesktopProbe() {
        val vault = TestVault()
        val slot = digest("chatgpt-host-v1")
        val fresh = vault.hostId()
        assertTrue(fresh.startsWith("urn:uuid:"))
        assertEquals(4, java.util.UUID.fromString(fresh.removePrefix("urn:uuid:")).version())
        vault.replace(slot, fresh.removePrefix("urn:uuid:"))
        assertEquals(fresh, vault.hostId())
        assertEquals(fresh, vault.read(slot))
        assertEquals(fresh, vault.hostId())
    }

    @Test fun noProviderCanContactTheOtherAndNoInferenceIsPossible() {
        val allowed = Endpoint.entries.filter { LoginTransport.permits(Route.CHATGPT, it) }
        assertEquals(setOf(Endpoint.TOKEN, Endpoint.REVOKE, Endpoint.KEYS, Endpoint.MODELS), allowed.toSet())
        val router = Endpoint.entries.filter { LoginTransport.permits(Route.OPENROUTER, it) }
        assertEquals(setOf(Endpoint.ROUTER_KEY, Endpoint.ROUTER_EXCHANGE), router.toSet())
        assertTrue((allowed + router).all { it.url.startsWith("https://") })
        assertFails { Call(Endpoint.KEYS, bearer = "unexpected") }
        assertFails { Call(Endpoint.MODELS, body = "unexpected", bearer = "bearer") }
        assertFails { Call(Endpoint.TOKEN) }
    }

    @Test fun labPersistsOnlyAnOpaqueHostAndReturningRegistrationEvenWhenInterrupted() {
        val disk = TestVault()
        val chat = Account(binding, Route.CHATGPT)
        val router = Account(binding, Route.OPENROUTER)
        val first = LabVault(chat, disk)
        val id = first.hostId()
        val session = Session("fixture-secret", 9999, "fixture-secret-refresh")
        val registration = Registration("oaiapp_1", "synthetic")
        first.save(chat, Connection(registration, session))
        assertEquals(session, first.connection(chat)?.session)
        val next = LabVault(chat, disk)
        assertEquals(id, next.hostId())
        assertEquals(registration, next.connection(chat)?.registration)
        assertNull(next.connection(chat)?.session)
        LabVault(router, disk).save(router, Connection(session = session))
        assertNull(LabVault(router, disk).connection(router))
        assertTrue(disk.records.values.none { "fixture-secret" in it })
        assertEquals(2, disk.records.size)
    }

    @Test fun pairedReaderSharesOnlyTheRegistrationAndCannotReadOtherSlots() {
        val disk = TestVault()
        val registration = Account(binding, Route.CHATGPT)
        val link = binding.copy(origin = "http://127.0.0.1:8785")
        val reader = Account(link, Route.CHATGPT)
        val first = LabVault(reader, disk, registration)
        val session = Session("paired-secret", 9999, "paired-refresh")
        val identity = Registration("oaiapp_1", "synthetic")
        first.save(reader, Connection(identity, session))
        assertEquals(session, first.connection(reader)?.session)
        assertNull(disk.connection(reader))
        assertNull(disk.connection(registration)?.session)
        assertFails { first.connection(registration) }
        val another = Account(link.copy(reader = "second"), Route.CHATGPT)
        val next = LabVault(another, disk, registration)
        assertFails { next.connection(reader) }
        assertEquals(identity, next.connection(another)?.registration)
        assertNull(next.connection(another)?.session)
        assertTrue(disk.records.values.none { "paired-secret" in it || "paired-refresh" in it })
        disk.save(registration, Connection(identity, session))
        assertFails { next.connection(another) }
        assertFails { LabVault(reader, disk, Account(binding, Route.OPENROUTER)) }
    }

    @Test fun responseLimitAlsoAppliesAcrossChunks() {
        var cancelled = false
        val stream = LimitedResponse(5)
        stream.onSubscribe(object : Flow.Subscription {
            override fun cancel() { cancelled = true }
            override fun request(n: Long) = Unit
        })
        stream.onNext(listOf(ByteBuffer.allocate(2)))
        stream.onNext(listOf(ByteBuffer.allocate(3), ByteBuffer.allocate(1)))
        assertTrue(cancelled)
        assertTrue(stream.body.toCompletableFuture().isCompletedExceptionally)
    }
}
