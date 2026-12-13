# WordPerch design tokens

Edit [tokens.json](tokens.json) for colors, typography and spacing, and [components.json](components.json) for the measurements consumed by [the generator](../../tools/design/generate-tokens.py). Keep values for phone, tablet, TV and web together. Themes are dark, paper and contrast.

```sh
python3 -I tools/design/generate-tokens.py
python3 -I tools/design/generate-tokens.py --check
./gradlew :ui:kit:desktopTest :ui:screens:desktopTest
```

Review the generated [Kotlin tokens](../../ui/tokens/src/commonMain/kotlin/wordperch/ui/tokens) alongside the JSON changes. Check the result in the [Playground](../../docs/tv-redesign/ux-lockdown-handoff.md). Reusable controls and their icon paths live in [ui/kit](../../ui/kit). Launcher artwork has its own [export instructions](../brand).
