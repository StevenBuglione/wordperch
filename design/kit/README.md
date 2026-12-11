# WordPerch design kit

This is the design kit exported from Pencil. The plan is in [the design kit chapter](../../docs/v2.0/09-design-kit.md). Don't edit these files by hand. Change the Pencil file, then export again.

The source is the **WordPerch Kit** page of `docs/tv-redesign/pen/Wordperch-TV-v2.pen`.

## Files

| File | What it is | Made by |
|---|---|---|
| `pencil-variables.json` | The raw export of the kit's Pencil variables, with their values per theme. | [`export-tokens.js`](../pencil/scripts/export-tokens.js), run through Pencil's execute tool |
| `tokens.json` | The same tokens in W3C design-token format. Each themed value is under `$extensions["wordperch.themed"]`. The `$value` default is dark mode on TV. | [`tokens.py`](../pencil/scripts/tokens.py) |
| `components.json` | The component contract, with one entry per component. See below. | [`kit-lint.js`](../pencil/scripts/kit-lint.js), run through Pencil's execute tool |
| `goldens/components/<Compose name>/<axis=value-…>.png` | One golden image per variant at 1×, flattened onto the dark canvas `#0A0A0B`. The Compose golden tests compare against these. | Pencil PNG export, then [`goldens.py`](../pencil/scripts/goldens.py) |
| `manifest.json` | Kit version, source file, the scripts used, and a SHA-256 for every file and golden. | `goldens.py` |
| `specimens/` | Pictures of the Kit page's boards, for people to look at. Tests don't use them. | Pencil export |

Each entry in `components.json` holds:
- the Compose name,
- the variant axes,
- the metadata:
  - props, and the layer each prop drives,
  - accessibility role and label template,
  - focus rules,
  - right-to-left behavior,
  - slots,
- each variant's layer tree, with its token references.

## Updating

1. Change the variables or components in Pencil.
2. Run `export-tokens.js` and `kit-lint.js` through Pencil's execute tool. Lint must report 0 errors and 0 warnings.
3. Export each variant as a PNG at scale 1 into a scratch folder.
4. Move the `kit-export/*.json` files next to the `.pen` file into this folder.
5. Run the converters:

   ```bash
   python3 -I design/pencil/scripts/tokens.py
   ```

   ```bash
   python3 -I design/pencil/scripts/goldens.py <scratch folder>
   ```

To check without writing, which is how CI will run it:

```bash
python3 -I design/pencil/scripts/tokens.py --check
```

The check fails when:
- `tokens.json` is stale, or
- a text and background pair drops below its contrast floor in any mode.

## Axes

| Axis | Values | Default | Set by |
|---|---|---|---|
| `mode` | `dark`, `paper`, `contrast` | `dark` | The screen frame. Components never set it, so they follow the screen. |
| `device` | `tv`, `web`, `tablet`, `phone` | `tv` | Each component variant, through `theme: {device}`, so its type and radii resolve for that device. Pencil can't bind width and height to variables, so those come from the variant (see `kit-builder.js`). |

## Kit lint

The lint script runs over every `wp-component` on the Kit page.

**Errors:**
- a raw color fill or stroke,
- a raw font family,
- two layers with the same name inside one variant. Layer names become test tags.

**Warnings:**
- a raw font size.

Allowed exceptions, kept in the script because Pencil ignores metadata changes after a node is created:
- the Cover fixture title,
- the avatar initials.

Both scale with the size of their part.

## Status (December 9, 2026)

| Item | Count |
|---|---|
| Tokens | 59 (K1 plus `color.popover-edge`, `color.focus-ring`, `type.tab-label.size`, `type.back.size`) |
| Components | 19, with 106 variants (see the table in the design kit chapter) |
| Goldens | 106 |
| Lint | 0 errors, 0 warnings |
| Contrast pairs passing | 24 |

The Kotlin, Swift and CSS generators and the Compose components wait until development opens.
