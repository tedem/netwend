// Takes a screenshot of the desktop UI at 2x, in the given theme, against the in-memory stand-in for the engine.
// Needs `npm run dev` in `apps/desktop` (port 1420).
// Usage: node screenshot.mjs out.png [screen=Overview] [connect=yes] [theme=dark]
import { spawn } from "node:child_process";
import { writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const [, , out, screen = "Overview", connect = "yes", theme = "dark"] = process.argv;
const chrome = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const profile = mkdtempSync(join(tmpdir(), "netwend-shot-"));
const proc = spawn(chrome, ["--headless=new", "--remote-debugging-port=9333", `--user-data-dir=${profile}`, "--hide-scrollbars", "--window-size=960,640", "about:blank"], { stdio: "ignore" });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let target;
for (let i = 0; i < 50 && !target; i++) {
  await sleep(200);
  try {
    const list = await (await fetch("http://127.0.0.1:9333/json")).json();
    target = list.find((t) => t.type === "page");
  } catch {}
}
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener("open", r));
let id = 0;
const pending = new Map();
ws.addEventListener("message", (e) => {
  const m = JSON.parse(e.data);
  if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
});
const send = (method, params = {}) => new Promise((r) => { const n = ++id; pending.set(n, r); ws.send(JSON.stringify({ id: n, method, params })); });
const run = async (expr) => (await send("Runtime.evaluate", { expression: expr, awaitPromise: true, returnByValue: true })).result?.result?.value;

await send("Emulation.setDeviceMetricsOverride", { width: 960, height: 640, deviceScaleFactor: 2, mobile: false });
await send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value: theme }, { name: "prefers-reduced-motion", value: "no-preference" }] });
await send("Page.enable");
await send("Page.navigate", { url: "http://localhost:1420/" });
await sleep(2500);
await run(`localStorage.setItem('netwend-settings', JSON.stringify({language:'en',theme:'${theme}',grain:'window',grainStrength:50,onClose:'ask'})); location.reload(); true`);
await sleep(3000);
if (connect === "yes") {
  await run(`[...document.querySelectorAll('main button')].find(b => b.textContent.trim() === 'Connect')?.click(); true`);
  await sleep(1500);
  // Restart the mock's Discord, which starts open without the route, so its notice goes away.
  await run(`new Promise((done) => { let n = 0; const t = setInterval(() => { const b = [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Restart'); if (b || ++n > 40) { clearInterval(t); b?.click(); done(!!b); } }, 100); })`);
  await sleep(2000);
}
if (screen !== "Overview") {
  await run(`[...document.querySelectorAll('nav button')].find(b => b.textContent.trim().startsWith(${JSON.stringify(screen)}))?.click(); true`);
}
await sleep(9000);
const shot = await send("Page.captureScreenshot", { format: "png" });
writeFileSync(out, Buffer.from(shot.result.data, "base64"));
console.log("saved", out, await run(`document.querySelector('main h1, main h2')?.textContent`));
ws.close();
proc.kill();
