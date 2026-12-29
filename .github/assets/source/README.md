# Screenshots

`screenshot-light.png` and `screenshot-dark.png` show the app's **Connection** screen in each theme, and `monitor-light.png` and `monitor-dark.png` its **Monitor** screen. The project's `README.md` shows all four. `screenshot.mjs` takes them from the UI running against its in-memory stand-in for the engine, so no real network is shown. The numbers are samples from a fixed series, so both themes show the same moment. The window's texture is left out, which keeps the files small.

Take them again after changing the UI, with `npm run dev` running in `apps/desktop`:

```bash
node screenshot.mjs screenshot-light.png Connection yes light
node screenshot.mjs screenshot-dark.png Connection yes dark
node screenshot.mjs monitor-light.png Monitor yes light
node screenshot.mjs monitor-dark.png Monitor yes dark
```
