package wordperch.plugin.api

/**
 * An action a provider proposes for the reader's finished [turn] (#202), such as saving a bookmark where they are. It
 * names no place, book or text: core takes the place from the session it opened, so a proposal can't point elsewhere.
 */
class ProposedAction(val action: String, val turn: String) {
    override fun toString() = "ProposedAction($action)"
}

/**
 * The check core applies to every proposed action in one session, and the action contract applies to every provider
 * (#202): one rule set, as [Grounding] is for drafts. Core takes an action only when it is one the provider declares
 * and core offered in this session, for a turn the reader finished, and only once for that turn. A piece of a turn, a
 * turn not yet heard, an action not offered and a second proposal for the same turn are all refused.
 */
class ActionGate(declaration: ProviderDeclaration, offered: List<String>) {
    private val allowed = declaration.actions.filter { it.action in offered && declaration.problems().isEmpty() }
        .map { it.action }.toSet()
    private val finished = mutableSetOf<String>()
    private val taken = mutableSetOf<String>()

    /** Records a turn of the reader's that the provider reported. Only a final one can carry an action. */
    @Synchronized fun heard(turn: String, final: Boolean) {
        if (final) finished += turn
    }

    /** Whether core may take [proposed] now. Admitting it uses up its turn. */
    @Synchronized fun admit(proposed: ProposedAction): Boolean =
        proposed.action in allowed && proposed.turn in finished && taken.add(proposed.turn)
}
