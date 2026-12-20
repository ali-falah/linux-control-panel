# App icon

The Control Ring penguin is the current Linux application mark.

- `app-icon.svg` — editable vector source (rounded tile)
- `app-icon.png` — 1024 px master raster
- `app-mark.svg` — sidebar control-ring mark (rounded tile included)

## Regenerate

```bash
# Master raster from vector source
magick -background none design/app-icon.svg -resize 1024x1024 -depth 8 -strip design/app-icon.png

# Linux bundle icons (src-tauri/icons)
magick design/app-icon.png -resize 32x32 -depth 8 -strip src-tauri/icons/32x32.png
magick design/app-icon.png -resize 128x128 -depth 8 -strip src-tauri/icons/128x128.png
magick design/app-icon.png -resize 256x256 -depth 8 -strip src-tauri/icons/128x128@2x.png

# Browser favicon (public/index.html)
magick design/app-icon.png -resize 64x64 -depth 8 -strip public/favicon.png

# Sidebar mark
magick -background none design/app-mark.svg -resize 512x512 -depth 8 -strip src/assets/app-icon-mark.png
```
