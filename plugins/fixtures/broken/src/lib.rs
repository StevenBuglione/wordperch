//! The WebAssembly twin of `plugins/testing/broken` (#269): a plugin that fails while starting, so the server lists
//! it as failed and keeps running everything else.
//!
//! Kotlin's twin looks up the server's own class `wordperch.plugin.host.PluginHost`, which its class loader hides, and
//! its host lists "Could not start: ClassNotFoundException: wordperch.plugin.host.PluginHost". A component has nothing
//! of the server to look up, so this one fails with the same words: both servers then list the same problem, and the
//! conformance comparison needs no mask for it.

use wordperch_plugin::{Contributions, Plugin};

#[derive(Default)]
struct Broken;

/// What the server shows after "Could not start: ", as Kotlin's host words the JAR's failure.
const FAILURE: &str = "ClassNotFoundException: wordperch.plugin.host.PluginHost";

impl Plugin for Broken {
    fn start(&self) -> Result<Contributions, String> {
        Err(FAILURE.into())
    }
}

wordperch_plugin::export!(Broken);

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::TestHost;

    use super::{Broken, FAILURE};

    #[test]
    fn it_fails_to_start_with_the_jars_words() {
        let host = TestHost::<Broken>::new(include_str!("../plugin.json"));
        assert_eq!(host.start(), Err(FAILURE.to_owned()));
    }
}
