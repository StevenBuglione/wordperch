use wordperch_plugin::{Contributions, Plugin, log};

#[derive(Default)]
struct HelloProvider;

impl Plugin for HelloProvider {
    fn start(&self) -> Result<Contributions, String> {
        log::info("Hello Provider is installed; plugin AI providers register once #191 lands.");
        Ok(Contributions::default())
    }
}

wordperch_plugin::export!(HelloProvider);

#[cfg(test)]
mod tests {
    use wordperch_plugin::test_host::{Logged, TestHost};
    use wordperch_plugin::{Contributions, manifest};

    use super::HelloProvider;

    const MANIFEST: &str = include_str!("../plugin.json");

    #[test]
    fn it_starts_and_says_so() {
        let host = TestHost::<HelloProvider>::new(MANIFEST);
        assert_eq!(host.start(), Ok(Contributions::default()));
        assert_eq!(
            host.logs(),
            [Logged::Info(
                "Hello Provider is installed; plugin AI providers register once #191 lands.".into()
            )]
        );
        let (manifest, report) = manifest::check(MANIFEST);
        assert!(report.ok(), "{report:?}");
        assert_eq!(manifest.expect("a manifest").permissions, ["text:read"]);
    }
}
