use std::fmt::Debug;

pub(crate) trait Expected<T> {
    fn expected(self, what: &str) -> anyhow::Result<T>;
}

impl<T, E: Debug> Expected<T> for Result<T, E> {
    fn expected(self, what: &str) -> anyhow::Result<T> {
        self.map_err(|error| anyhow::anyhow!("{what}: {error:?}"))
    }
}

impl<T> Expected<T> for Option<T> {
    fn expected(self, what: &str) -> anyhow::Result<T> {
        self.ok_or_else(|| anyhow::anyhow!("{what}"))
    }
}
