# SFXCraft icon

The SFXCraft mark is an **impact wave**: a flat line (silence), a sharp hit, then a ring-out that decays over three peaks. It is drawn as one continuous stroke with no corners.

`web/favicon.svg` is the source of truth. Every other icon file is rendered from it.

## Geometry

Units are the 32 × 32 viewBox.

| Property | Value |
| --- | --- |
| Tile | `rect` 32 × 32, corner radius 8 |
| Baseline | y = 16, running edge to edge (x 0 to 32) |
| Peak spacing `W` | 3.4 between neighbouring extremes |
| Wave start `X0` | 16 − 3W = 5.8, so the middle peak sits on x = 16 |
| Extremes (height above baseline) | 9, −7.5, 6, −4.5, 3.5, then back to 0 |
| Curve | One cubic Bézier per segment. Every extreme and both baseline joins have a horizontal tangent, so the line has no kinks. Handle length is 0.55 × W (1.87). |
| Stroke | 1.9, round caps and joins |

All segments share the same width, so every peak has the same shape and only the height decays.

```
M0 16H5.8C7.67 16 7.33 7 9.2 7S10.73 23.5 12.6 23.5 14.13 10 16 10 17.53 20.5 19.4 20.5 20.93 12.5 22.8 12.5 24.33 16 26.2 16H32
```

## Colours

| Variant | Tile | Wave | Use |
| --- | --- | --- | --- |
| Orange (default) | `#ff7849` | `#101113` | App icon, favicons, README, website |
| Dark | `#101113` | `#ff7849` | Same path with the colours swapped, for places that need a dark tile |

## Regenerating the icon files

Requires [resvg](https://github.com/linebender/resvg) (`scoop install resvg`) and Python with Pillow.

```sh
resvg -w 256 -h 256 web/favicon.svg assets/icon.png
resvg -w 32 -h 32 web/favicon.svg web/favicon.png
python -c "from PIL import Image; Image.open('assets/icon.png').save('assets/icon.ico', sizes=[(s, s) for s in (16, 32, 48, 64, 128, 256)])"
```

`build.rs` embeds `assets/icon.ico` in the Windows executable, and `src/main.rs` uses `assets/icon.png` as the window icon. Touch `build.rs` before building so the new icon is picked up.

The website ([WA.SFXCraftWebsite](https://github.com/Juris-S/WA.SFXCraftWebsite)) uses the same path, scaled to its 24 × 24 icon grid, for the `wave` icon in `src/components/Icon.astro`.
