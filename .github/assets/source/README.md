# Screenshots

`screenshot-light.png` and `screenshot-dark.png` show the app's **Overview** in each theme. `screenshot.mjs` takes them from the UI running against its in-memory stand-in for the engine, so no real network is shown.

Take them again after changing the UI, with `npm run dev` running in `apps/desktop`:

```bash
node screenshot.mjs screenshot-light.png Overview yes light
node screenshot.mjs screenshot-dark.png Overview yes dark
```
