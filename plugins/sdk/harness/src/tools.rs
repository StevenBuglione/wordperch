use crate::Tools;

impl Tools {
    pub fn known(&self, shown: &str) -> Option<&str> {
        let bare = [
            format!("mcp__{}__", self.server),
            format!("mcp_{}_", self.server),
            format!("{}_", self.server),
            format!("{}.", self.server),
            format!("{}/", self.server),
        ];
        let shown = bare
            .iter()
            .find_map(|prefix| shown.strip_prefix(prefix.as_str()))
            .unwrap_or(shown);
        self.names.iter().map(String::as_str).find(|name| *name == shown)
    }
}
