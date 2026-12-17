# Brand assets

- `../logo.svg`: the app icon, the same as `apps/desktop/src-tauri/icons/netwend.svg`.
- `banner.html`: the source of `../banner.jpg` (2560x1280, the README banner) and `../social-preview.jpg` (1280x640, GitHub → Settings → Social preview, which takes files under 1 MB).
- `screenshot-light.png` and `screenshot-dark.png`: the app's Overview in each theme, taken by `screenshot.mjs` from the UI running against its in-memory stand-in for the engine, so no real network is shown. The banner splits the window between them.
- `fonts/`: Instrument Sans and IBM Plex Mono, the app's own fonts (OFL-1.1, see `fonts/LICENSE.txt`).

Take the screenshots again after changing the UI, with `npm run dev` running in `apps/desktop`:

```bash
node screenshot.mjs screenshot-light.png Overview yes light
node screenshot.mjs screenshot-dark.png Overview yes dark
```

Render the images again after editing, from this folder:

```bash
CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
"$CHROME" --headless --hide-scrollbars --allow-file-access-from-files --window-size=1280,640 --force-device-scale-factor=1 --virtual-time-budget=3000 --screenshot=social-preview.png "file://$PWD/banner.html"
sips -s format jpeg -s formatOptions 90 social-preview.png --out ../social-preview.jpg && rm social-preview.png
"$CHROME" --headless --hide-scrollbars --allow-file-access-from-files --window-size=1280,640 --force-device-scale-factor=2 --virtual-time-budget=3000 --screenshot=banner.png "file://$PWD/banner.html"
sips -s format jpeg -s formatOptions 88 banner.png --out ../banner.jpg && rm banner.png
```
