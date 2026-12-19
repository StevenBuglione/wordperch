use wordperch_plugin::{Contributions, Plugin};

#[derive(Default)]
struct Broken;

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
