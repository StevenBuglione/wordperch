package wordperch.study

import kotlinx.serialization.Serializable

/** The opaque proof ties the offer to the reader, device, evidence and granted model. */
@Serializable data class XrayOffer(val model: String, val proof: String)
@Serializable data class XrayDescription(val name: String, val offer: XrayOffer, val operationId: String)
