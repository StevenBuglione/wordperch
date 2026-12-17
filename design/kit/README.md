# WordPerch design tokens

Use the Flutter [shared kit](../../apps/flutter/lib/kit.dart), [tones](../../apps/flutter/lib/ui/tones.dart), [cover lighting](../../apps/flutter/lib/ui/cover_light.dart) and [reader controls](../../apps/flutter/lib/ui/controls.dart) for UI changes. Keep the measurements for phone, tablet, TV and web together. Verify changes with `tools/dev/flutter-review check` and compare against the frozen [Playground](../../apps/flutter/README.md).

[tokens.json](tokens.json) and [components.json](components.json) record the reference measurements. The [original Kotlin generator](https://github.com/StevenBuglione/wordperch/blob/db864662113a2885e69f3836181da25b6b8e7a00/tools/design/generate-tokens.py) lives in Git history. Flutter does not read its output.

Launcher artwork has separate [export instructions](../brand).
