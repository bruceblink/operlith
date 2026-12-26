# Operlith Facet brand assets

Owner-approved 2026-12-26. `operlith.svg` is the new original app icon source; `operlith.ico` contains 16, 24, 32, 48, 64, 128 and 256 px RGBA images; project mark SVGs provide light/dark variants. The filename deliberately remains stable: existing Linux packaging, Windows resource embedding, macOS SVG-to-ICNS packaging and the in-app asset source use this path. Historical Release files and internal package/application/data IDs do not change.

Run `python3 scripts/icons/check-icons.py` for deterministic source checks. The CI source gate validates vector dimensions, lack of external resources and ICO directory/PNG structure; actual target-platform installation and native UI remain separately verified. The macOS conversion uses the existing packaging script with `sips` and `iconutil`.
