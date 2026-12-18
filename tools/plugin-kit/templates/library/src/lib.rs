//! __label__, a WordPerch library plugin, made by `tools/plugin-kit/new library __name__`. Read `AGENTS.md` beside
//! this crate first.
//!
//! Plugin API 2 has no extension point for a library yet: the server connects libraries only through its built-in
//! kinds until setup can open one from a plugin (#209). So the plugin owners install only starts and says so. The
//! library provider itself is a component of the test-only `library-plugin` world (`plugins/wit/library-provider.wit`);
//! `plugins/samples-rs/hello-library-contract` is the one to copy, and the library contract kit runs it.

use wordperch_plugin::{Contributions, Plugin, log};

/// The name owners see, as in plugin.json.
const LABEL: &str = "__label__";

/// The line the plugin logs when it starts.
fn installed() -> String {
    format!("{LABEL} is installed; libraries connect through setup once #209 lands.")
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

    /// The manifest passes the server's rules and asks only for the library service's hosts.
    #[test]
    fn the_manifest_passes_the_kits_check() {
        let (manifest, report) = manifest::check(MANIFEST);
        assert!(report.ok(), "{report:?}");
        let manifest = manifest.expect("a manifest");
        assert_eq!(manifest.id, "__name__");
        let network = |permission: &String| permission.starts_with(manifest::NETWORK_PREFIX);
        assert!(
            manifest.permissions.iter().all(network),
            "a library plugin needs only its service's hosts"
        );
    }
}
