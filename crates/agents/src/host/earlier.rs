use super::AgentHost;

impl AgentHost {
    pub async fn clear_earlier(&self, readers: &[String]) {
        let Some(runtime) = &self.runtime else { return };
        match runtime.sweep_earlier(readers).await {
            Ok(earlier) => {
                if earlier.removed > 0 {
                    tracing::info!(
                        removed = earlier.removed,
                        "containers left by this server's earlier version were removed"
                    );
                }
                if !earlier.left.is_empty() {
                    tracing::warn!(
                        containers = earlier.left.join(" "),
                        "AI containers from an earlier WordPerch version were left alone, because this server can't tell \
                         whether they are its own or another WordPerch server's. If no other WordPerch server uses this \
                         Podman, remove each with: podman rm --force <container>"
                    );
                }
            }
            Err(error) => tracing::warn!(
                error = error.message(),
                "containers from an earlier version could not be checked"
            ),
        }
    }
}
