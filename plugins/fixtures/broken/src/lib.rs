//! A test plugin (#269) that fails while starting, so the server lists
//! it as failed and keeps running everything else.
//!
//! It fails with fixed words, "ClassNotFoundException: wordperch.plugin.host.PluginHost", so the host lists
//! "Could not start: ClassNotFoundException: wordperch.plugin.host.PluginHost". A component has nothing
//! of the server to look up; the fixed words keep the listed problem the same on every run, and the
//! conformance suite needs no mask for it.

use wordperch_plugin::{Contributions, Plugin};

#[derive(Default)]
struct Broken;

/// What the server shows after "Could not start: ".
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
