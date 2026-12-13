package wordperch.intelligence

/** Conservative English check shared by the preview and study renderer.
 * Leaving an object with somebody does not establish a gift, sale or ownership.
 * This catches changes in the claim. It cannot prove a paraphrase is accurate. */
object CustodyEvidence {
    private val custody = Regex("""(?i)\b(?:left|leav(?:e|es|ing))\b[^.?!\n]{1,160}\b(?:with|in .{1,64} care)\b""")
    private val transfer = Regex("""(?i)\b(?:gave|giv(?:e|es|ing|en)|gift(?:s|ed|ing)?|donat(?:e|ed|ion)|sold|sell(?:s|ing)?|purchas(?:e|ed)|bought|ownership|owns?|owned|owner|permanently|forever|bequeath(?:ed)?)\b""")

    fun preserved(source: String, answer: String): Boolean =
        !custody.containsMatchIn(source) || transfer.findAll(answer).all { claim ->
            transfer.findAll(source).any { it.value.equals(claim.value, ignoreCase = true) }
        }
}
