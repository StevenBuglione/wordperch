package wordperch.plugins.helloassistant

import wordperch.plugin.api.testing.ReadingAssistantContract

/** Hello Assistant passes the reading assistant contract against the stand-in model. Every assistant runs this suite unchanged. */
class HelloAssistantContractTest : ReadingAssistantContract() {
    override fun subject() = object : Subject {
        val model = StandInModel()
        override val assistant = HelloAssistantAssistant(model)
        override fun goOffline() { model.offline = true }
        override fun stallNextCall() = model.stallNext()
    }
}
