use crate::voice::Sample;
use crate::voice::session::Talk;
use wordperch_harness_api::Failure;
use wordperch_intelligence_api::voice::session::{Trial, Unheard, Wire};
use wordperch_voice_api::VoiceAgent;

impl wordperch_intelligence_api::voice::session::SessionCalls<wordperch_store::Sqlite, crate::Intelligence>
    for crate::Intelligence
{
    #[inline]
    fn deny(socket: &impl Wire, code: &str, words: &str) -> impl Future<Output = ()> + Send {
        crate::voice::session::deny(socket, code, words)
    }
    #[inline]
    fn talk<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        talk: Talk,
        socket: &mut impl Wire,
    ) -> impl Future<Output = ()> + Send {
        crate::voice::session::talk::<C>(talk, socket)
    }
    #[inline]
    fn sample<C: wordperch_intelligence_api::config::Config<wordperch_store::Sqlite>>(
        sample: Sample,
        tell: impl FnOnce(Result<Vec<u8>, Unheard>) + Send,
    ) -> impl Future<Output = ()> + Send {
        crate::voice::sample::<C>(sample, tell)
    }
    #[inline]
    fn trial(agent: &dyn VoiceAgent, ask: bool) -> impl Future<Output = Result<Trial, Failure>> + Send {
        crate::voice::trial(agent, ask)
    }
}
