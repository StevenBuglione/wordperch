package wordperch.ui.catalog.preview

import wordperch.ui.catalog.preview.Place.*

/** Content fixtures stand in for a validated OpenUI answer. Evidence is always local. */
internal data class EvidenceLine(val label: String, val passage: String)
internal val sources = moments.map { EvidenceLine(BOOK+"  ·  Ch. "+it.chapter,it.passage) } + listOf(
    EvidenceLine("A World of Tides  ·  Ch. 1",excerpts[3]),
    EvidenceLine("The Reader’s Club  ·  Ch. 4","A full room on opening night tells you little. Count the people who return every month."),
    EvidenceLine("Harbour Almanac  ·  Fictional web result","The time on a tide table belongs to a place and a date. Never read it as a rule for every harbour.")
)

internal fun referenceFor(f: IdeaFrame) = when(f.page) {
    KINSHIP -> if (f.family) 0 else 1
    THREADLINE, FORK -> 1
    CONTRAST, RESEARCH -> 3
    FINDINGS -> 5
    SIMULATE, CRITIQUE, MANUSCRIPT, SLIDES, LESSON -> 4
    PROOF -> f.proof
    ANCHOR_IDEA -> 6
    else -> 2
}

internal fun ideaTitle(f: IdeaFrame) = when (f.page) {
    IDEAS, HANDSET, LIVEVOICE -> "Who does Mara trust?"
    KINSHIP -> if (f.family) "Her mother’s lesson" else "Why Jory?"
    THREADLINE -> "A promise kept"
    FORK -> "What if Jory left?"
    CONTRAST -> "Two ways to tell time"
    RESEARCH -> "Look beyond the book?"
    FINDINGS -> "The harbour has its own clock"
    SIMULATE -> "Who stays?"
    CRITIQUE -> "What are we missing?"
    MANUSCRIPT -> "Working draft"
    SLIDES -> "Present the idea"
    LESSON -> "Teach it back"
    DISCOVERIES -> "Discoveries"
    NUDGE -> "When to suggest ideas"
    PROOF -> "Read the source"
    UNAVAILABLE -> "The lesson in the map"
    ANCHOR_IDEA -> "Start with this moment"
    else -> error("Unexpected exploration")
}

internal fun Brainstorm.response(f: IdeaFrame): String = when (f.page) {
    IDEAS, HANDSET, LIVEVOICE -> "Mara trusts Elin’s reading of the river. She trusts Jory for a different reason. He kept watch long after he could have gone home."
    KINSHIP -> if (f.family) "Her mother, Elin. A kitchen-table lesson in Chapter 2 becomes a way to get Jory through the gate in Chapter 7."
        else "Jory’s watch was over. He could have left, but he chose to wait. Mara may be responding to that small act when she gives him the key."
    THREADLINE -> "The map tells Mara how much time she has. Jory’s decision to stay tells her who to trust with the key."
    FORK -> "If Jory had gone home after his watch, Mara might have kept the key and missed the crossing. That possibility changes how we read his decision."
    CONTRAST -> "Elin teaches Mara to count the lines. Cal West explains why the water rises. Together, the two passages connect a family memory to a physical rhythm."
    RESEARCH -> "Preview one outside search for “how local tide tables work”. Only the query would leave the app. No book, notes or transcript. This demo uses a fictional result and costs nothing."
    FINDINGS -> "The imagined almanac adds a useful limit. Elin’s rule works for the harbour in the story. It’s no substitute for a local tide table."
    SIMULATE -> "Start with 100 subscribers and no new signups. Losing "+f.loss+"% each month leaves about "+f.subscribers(6)+" after six months. Change the assumptions to see the effect."
    CRITIQUE -> "The model treats every member alike. It ignores new readers, seasonal changes and the cost of keeping people. Test a lower loss rate before planning growth."
    MANUSCRIPT -> "Edit the idea in your own words. Review a suggested change before applying it."
    SLIDES -> "A three-part presentation built from the current discussion. Step through it or return to the editable draft."
    LESSON -> if (modelContext) "A club starts with 100 members. Ten percent leave every month. How many remain after two months?" else "What did Elin teach Mara to count?"
    DISCOVERIES -> "Reopen a saved idea with its sources, branches and edits. These samples last until you restart the example."
    NUDGE -> "Choose how often connections appear. Suggestions never interrupt reading or playback. Background research stays off."
    PROOF -> "Return to the same question when you’re done. Your reading position stays put."
    UNAVAILABLE -> "The visual is unavailable. Elin taught Mara to read the map like a clock. Each line represents one hour."
    ANCHOR_IDEA -> if (atMap) "Mara reads the map like a clock. She counts the tide lines to see how long Jory has before the gate closes."
        else "Which detail stands out to you? Keep the passage here while you compare it with another book."
    else -> ""
}

internal data class NextIdea(val label: String, val page: Place, val question: String)
internal fun Brainstorm.nextSteps(f: IdeaFrame): List<NextIdea> {
    val diagram = NextIdea("Story map",IDEAS,"Show me how they’re connected.")
    val timeline = NextIdea("Timeline",THREADLINE,"Show me how this unfolded.")
    val challenge = NextIdea("Challenge it",CRITIQUE,"What are we overlooking?")
    val branch = NextIdea("What if?",FORK,"What if Jory had left?")
    val explain = NextIdea("His choice",KINSHIP,"Why did she trust Jory?")
    val compare = NextIdea("Compare books",CONTRAST,"Have I read about tides elsewhere?")
    val write = NextIdea("Make a draft",MANUSCRIPT,"Turn this into a draft.")
    val slides = NextIdea("Present",SLIDES,"Make three slides.")
    val learn = NextIdea("Quiz me",LESSON,"Let me try explaining this.")
    val model = NextIdea("Try a model",SIMULATE,"How would subscriptions work in a reading club?")
    return when(f.page) {
        IDEAS, HANDSET, LIVEVOICE -> listOf(NextIdea("Her mother",KINSHIP,"Who is her mother?"),timeline)
        KINSHIP -> listOf(timeline,if (f.family) explain else branch)
        THREADLINE -> listOf(branch,compare)
        FORK -> listOf(compare,write)
        CONTRAST -> listOf(NextIdea("Look it up",RESEARCH,"Could we check outside the book?"),learn)
        FINDINGS -> listOf(write,diagram)
        SIMULATE -> listOf(challenge,write)
        CRITIQUE -> listOf(write,model)
        MANUSCRIPT -> listOf(slides,learn)
        SLIDES -> listOf(learn,write)
        LESSON -> if (modelContext) listOf(model,write) else listOf(diagram,write)
        UNAVAILABLE -> listOf(diagram,timeline)
        ANCHOR_IDEA -> if (atMap) listOf(NextIdea("Who taught her?", KINSHIP, "Who taught Mara to read the map?"), timeline)
            else listOf(compare,model)
        else -> emptyList()
    }
}
