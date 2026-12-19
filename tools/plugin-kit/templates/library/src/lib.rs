
use wordperch_plugin::{Contributions, Plugin, log};

const LABEL: &str = "__label__";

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
