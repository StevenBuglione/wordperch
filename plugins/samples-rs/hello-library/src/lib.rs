//! The Hello Library sample (#269), the plugin kit's library template rewritten on the `wordperch-plugin` SDK: the
//! plugin an owner installs. As the Kotlin sample's `HelloLibraryPlugin` does, it only says it is installed, since
//! setup connects a library only through a built-in kind (#209). Its library provider is the `hello-library-contract`
//! component beside it, which the library contract kit runs.

use wordperch_plugin::{Contributions, Plugin, log};

#[derive(Default)]
struct HelloLibrary;

impl Plugin for HelloLibrary {
    fn start(&self) -> Result<Contributions, String> {
        log::info("Hello Library is installed; libraries connect through setup once #90 lands.");
        Ok(Contributions::default())
    }
}

wordperch_plugin::export!(HelloLibrary);

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::{Logged, TestHost};
    use wordperch_plugin::{Contributions, manifest};

    use super::HelloLibrary;

    const MANIFEST: &str = include_str!("../plugin.json");

    #[test]
    fn it_starts_and_says_so() {
        let host = TestHost::<HelloLibrary>::new(MANIFEST);
        assert_eq!(host.start(), Ok(Contributions::default()));
        assert_eq!(
            host.logs(),
            [Logged::Info(
                "Hello Library is installed; libraries connect through setup once #90 lands.".into()
            )]
        );
        let (manifest, report) = manifest::check(MANIFEST);
        assert!(report.ok(), "{report:?}");
        assert_eq!(manifest.expect("a manifest").permissions, ["network:library.example"]);
    }
}
