# WordPerch app icon

![WordPerch on black at launcher and browser icon sizes](proof.png)

The white bird perches on the fold between two gold pages. The open wing and eye show the solid black field underneath. The silhouette follows the reference supplied for WordPerch. Preserve its proportions and use pure black (`#000000`) all the way to the square edges. Platforms apply their own corner masks and may recolor themed icons.

Use this artwork only for launcher tiles, app shortcuts, the browser tab and installation icons. Keep the reader, sign-in, TV pairing, loading screens and notifications free of this artwork. The TV banner is the wide launcher tile.

## Artwork

| File | Purpose |
| --- | --- |
| [icon.svg](icon.svg) | Editable 1024-unit master. The bird and book meet at the central fold. |
| [small.svg](small.svg) | Optical variant with a larger eye, wider wing opening and stronger page edges for 16–32 px. |
| [foreground.svg](foreground.svg) | Transparent full-color layer for adaptive icons. |
| [background.svg](background.svg) | Opaque black field. |
| [monochrome.svg](monochrome.svg) | Single-color alpha mask for Android themed icons. |
| [icon-1024.png](icon-1024.png) | Square RGB export for iPhone and iPad. |
| [proof.png](proof.png) | Mask simulations and actual-size samples. View at 100% for the pixel samples. |

## Export and verify

Run from the repository root with Node.js and ImageMagick 7 using librsvg. Edit only the two SVG masters. The review sheet and Android TV banner use fonts bundled with the app.

```sh
node design/brand/export.mjs
node tools/design/export-app-icons.mjs
node design/brand/export.mjs --check
node tools/design/export-app-icons.mjs --check
node --test tests/integration/app_assets.test.mjs
```

The first export produces the layers, monochrome mask, 1024 px PNG and proof. The second writes [Apple catalog assets](../../apps/flutter/ios/Runner/Assets.xcassets/AppIcon.appiconset), [Android resources](../../apps/flutter/android/app/src/main/res) and [web icons](web/brand). The [install manifest](web/manifest.webmanifest) and icons are shared by both reader builds. The exporter keeps the native rollback hosts in sync while present.

The foreground fits within 421 units of the center. The [Android adaptive icon](https://developer.android.com/develop/ui/compose/system/icon_design_adaptive) scales it to 72% for a radius under 32 dp. The [maskable web icon](https://web.dev/articles/maskable-icon) scales it to 94% for a radius under 39% of the canvas. [Android TV](https://developer.android.com/design/ui/tv/guides/system/tv-app-icon-guidelines) has five banner densities. Both full-color [Apple appearances](https://developer.apple.com/documentation/Xcode/configuring-your-app-icon) deliberately use the same opaque black artwork. The tint source is grayscale. Both `--check` commands leave files untouched. Use the same renderer for byte comparisons. Check the operating system masks and themed variants on real devices before release.
