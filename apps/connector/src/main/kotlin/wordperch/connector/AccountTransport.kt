package wordperch.connector

import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.nio.ByteBuffer
import java.time.Duration
import java.util.concurrent.Flow
import java.util.concurrent.TimeUnit

/** Only fixed OAuth, verification and revocation endpoints are allowed. */
internal class AccountTransport(private val route: Route) : Transport {
    private val client = HttpClient.newBuilder().proxy(HttpClient.Builder.NO_PROXY)
        .followRedirects(HttpClient.Redirect.NEVER).connectTimeout(Duration.ofSeconds(6)).build()

    override fun send(call: Call): String = checked(Problem.NETWORK) {
        val endpoint = call.endpoint
        require(permits(route, endpoint))
        val builder = HttpRequest.newBuilder(URI(endpoint.url))
            .timeout(Duration.ofSeconds(15)).header("Accept", "application/json")
            .header("Cache-Control", "no-store")
        if (call.body != null) {
            builder.header("Content-Type", endpoint.contentType!!)
            builder.POST(HttpRequest.BodyPublishers.ofString(call.body))
        }
        call.bearer?.let { builder.header("Authorization", "Bearer $it") }
        val pending = client.sendAsync(builder.build()) { LimitedResponse(1024 * 1024) }
        val reply = try { pending.get(18, TimeUnit.SECONDS) } finally { pending.cancel(true) }
        when (reply.statusCode()) {
            200 -> Unit
            400, 401 -> throw ProviderFailure(Problem.SIGN_IN)
            403 -> throw ProviderFailure(Problem.PLAN)
            402, 429 -> throw ProviderFailure(Problem.LIMIT)
            else -> throw ProviderFailure(Problem.NETWORK)
        }
        val bytes = reply.body()
        try { bytes.decodeToString(throwOnInvalidSequence = true) } finally { bytes.fill(0) }
    }

    companion object {
        fun permits(route: Route, endpoint: Endpoint): Boolean = route.permits(endpoint)
    }
}

internal class LimitedResponse(
    private val max: Long,
    private val delegate: HttpResponse.BodySubscriber<ByteArray> = HttpResponse.BodySubscribers.ofByteArray(),
) : HttpResponse.BodySubscriber<ByteArray> by delegate {
    private lateinit var subscription: Flow.Subscription
    private var total = 0L
    override fun onSubscribe(subscription: Flow.Subscription) {
        this.subscription = subscription
        delegate.onSubscribe(subscription)
    }
    override fun onNext(item: List<ByteBuffer>) {
        total += item.sumOf { it.remaining().toLong() }
        if (total > max) {
            subscription.cancel()
            delegate.onError(ProviderFailure(Problem.INCOMPATIBLE))
        } else delegate.onNext(item)
    }
}
