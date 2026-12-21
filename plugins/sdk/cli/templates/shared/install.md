- **On your own server:** open WordPerch in a browser, turn on **Admin → Plugins → Developer plugins**, then install
  `__package__` there. That setting is off by default, only the owner can change it, and it allows plugins WordPerch
  hasn't reviewed. The owner sees the plugin's permissions and approves them, and only then does it start.
- **Through a registry**, the owner adds the address of a signed catalog and trusts its publisher's key. A plugin from a
  registry the owner added is still unreviewed, so it needs the same setting. Set `author` in plugin.json: owners see it as
  the publisher. [Publishing a plugin](https://github.com/StevenBuglione/wordperch/blob/main/docs/v2.0/platform/plugin-publishing.md) has the exact commands.
- **A plugin an agent builds is the owner's responsibility.** Say so in the description if you publish it.
