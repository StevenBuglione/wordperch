package wordperch.library

import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.JsonDecoder
import kotlinx.serialization.json.JsonEncoder
import kotlinx.serialization.json.JsonPrimitive

/**
 * A library's own ID for a series, book, writer, list or section, as text (#90). Kavita's are numbers and a folder
 * library's are names, so WordPerch never does arithmetic on one.
 */
typealias ProviderId = @Serializable(with = ProviderIdSerializer::class) String

/**
 * Writes an ID that is a plain number as a JSON number and any other ID as a string, and reads either.
 *
 * Apps installed before #90 read these IDs as integers. Writing numbers as numbers keeps them working with Kavita until
 * they update; only a library whose IDs aren't numbers needs the updated apps. Once every supported app reads strings,
 * this can write strings only.
 */
object ProviderIdSerializer : KSerializer<String> {
    override val descriptor = PrimitiveSerialDescriptor("wordperch.library.ProviderId", PrimitiveKind.STRING)

    private val number = Regex("0|[1-9][0-9]{0,8}")

    override fun serialize(encoder: Encoder, value: String) {
        if (encoder is JsonEncoder && number.matches(value)) encoder.encodeJsonElement(JsonPrimitive(value.toInt()))
        else encoder.encodeString(value)
    }

    override fun deserialize(decoder: Decoder): String =
        if (decoder is JsonDecoder) (decoder.decodeJsonElement() as? JsonPrimitive)?.content ?: throw kotlinx.serialization.SerializationException("ID expected")
        else decoder.decodeString()
}
