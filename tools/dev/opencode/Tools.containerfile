# Stub of WordPerch's own MCP server for the OpenCode allowlist trial (#157): one static binary,
# no shell, no base image. It runs on the trial's tools network, which only the harness joins.
FROM scratch
COPY wordperch-mcp /wordperch-mcp
USER 65534:65534
ENTRYPOINT ["/wordperch-mcp"]
