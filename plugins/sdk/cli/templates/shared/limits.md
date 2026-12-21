The server holds every plugin to these. A plugin that breaks one fails that call, not the server:

- **Time**: an endpoint call 30 s, a view render 5 s, a metadata lookup 15 s, a hook delivery 30 s. A host call, such as
  an HTTP request, counts toward its deadline.
- **CPU**: 10^10 units of fuel per call, about half a second of tight work. Running out counts as a timeout.
- **Memory**: 16 MiB per instance (the owner may allow up to 256 MiB with `WORDPERCH_PLUGIN_MEMORY_MB`).
- **Instances**: one per caller (each reader, the owner, and the plugin itself for schedules and lookups), at most 32,
  stopped after 10 idle minutes. A call that traps or times out drops its instance; the next call starts a fresh one.
  Keep nothing you need in memory: keep it in storage.
- **HTTP**: 1 MiB sent, 4 MiB received, 10 s to connect, 30 s in all, `User-Agent: WordPerch-plugin/<id>`.
- **Storage**: keys of 1 to 200 characters, values up to a million.
- **Package**: 64 MiB; the manifest section 64 KiB.
