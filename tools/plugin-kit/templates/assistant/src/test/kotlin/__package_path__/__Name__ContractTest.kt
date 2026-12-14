package __package__

import wordperch.plugin.api.testing.ReadingAssistantContract

/** __label__ passes the reading assistant contract against the stand-in model. Every assistant runs this suite unchanged. */
class __Name__ContractTest : ReadingAssistantContract() {
    override fun subject() = object : Subject {
        val model = StandInModel()
        override val assistant = __Name__Assistant(model)
        override fun goOffline() { model.offline = true }
        override fun stallNextCall() = model.stallNext()
    }
}
