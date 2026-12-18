//! __label__, a WordPerch AI provider plugin, made by `tools/plugin-kit/new provider __name__`. Read `AGENTS.md`
//! beside this crate first.
//!
//! Plugin API 2 has no extension point for an AI provider yet: the server registers providers only from its own code
//! until it can register one from a plugin (#191). So the plugin owners install only starts and says so. The provider
//! itself is a component of the test-only `provider-plugin` world (`plugins/wit/provider.wit`);
//! `plugins/samples-rs/hello-provider-contract` is the one to copy, and the provider contract kit runs it.

use wordperch_plugin::{Contributions, Plugin, log};

/// The name owners see, as in plugin.json.
const LABEL: &str = "__label__";

/// The line the plugin logs when it starts.
fn installed() -> String {
    format!("{LABEL} is installed; plugin AI providers register once #191 lands.")
}

#[derive(Default)]
struct __Name__;

impl Plugin for __Name__ {
    fn start(&self) -> Result<Contributions, String> {
        log::info(&installed());
        Ok(Contributions::default())
    }
}

wordperch_plugin::export!(__Name__);

#[cfg(test)]
mod tests {
    use wordperch_plugin::manifest;
    use wordperch_plugin::test_host::{Logged, TestHost};

    use super::*;

    const MANIFEST: &str = include_str!("../plugin.json");

    #[test]
    fn it_starts_and_says_so() {
        let host = TestHost::<__Name__>::new(MANIFEST);
        assert_eq!(host.start(), Ok(Contributions::default()));
        assert_eq!(host.logs(), [Logged::Info(installed())]);
    }

    /// The manifest passes the server's rules and declares that passages are sent.
    #[test]
    fn the_manifest_passes_the_kits_check() {
        let (manifest, report) = manifest::check(MANIFEST);
        assert!(report.ok(), "{report:?}");
        let manifest = manifest.expect("a manifest");
        assert_eq!(manifest.id, "__name__");
        assert!(manifest.asks(manifest::TEXT_READ), "a provider reads passages");
    }
}
