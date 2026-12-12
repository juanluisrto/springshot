// End-to-end smoke test of the playground in headless Chromium.
//
//   node web/playground/test/smoke.mjs     (after tools/build-wasm.sh)
//
// Serves web/ (the whole site) with `python3 -m http.server`, drives the page
// at /playground/ with Playwright, as it is deployed under a sub-path, and
// writes screenshots to out/wasm/. Exits non-zero on the first failure.
// Needs the `playwright` package and its Chromium (not installed by this repo).

import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import { createServer } from "node:net";
import { mkdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const here = dirname(fileURLToPath(import.meta.url));
const webDir = resolve(here, "../..");
const outDir = resolve(here, "../../../out/wasm");
mkdirSync(outDir, { recursive: true });

let failures = 0;
function check(ok, what, detail = "") {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}${detail ? `  (${detail})` : ""}`);
  if (!ok) failures++;
}

function freePort() {
  return new Promise((done, fail) => {
    const s = createServer();
    s.on("error", fail);
    s.listen(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => done(port));
    });
  });
}

async function waitForServer(url) {
  for (let i = 0; i < 100; i++) {
    try {
      const r = await fetch(url);
      if (r.ok) return;
    } catch {
      // Not listening yet.
    }
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`server at ${url} did not start`);
}

function pngSize(buf) {
  const sig = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  if (!sig.every((b, i) => buf[i] === b)) return null;
  return { width: buf.readUInt32BE(16), height: buf.readUInt32BE(20) };
}

// Waits until the page has painted a render newer than `after`, with no error showing.
async function nextRender(page, after) {
  await page.waitForFunction(
    (n) => {
      const img = document.getElementById("shot");
      return window.__springshot.renders > n && img.complete && img.naturalWidth > 0 && img.src === window.__springshot.last.url;
    },
    after,
    { timeout: 60_000 },
  );
  return page.evaluate(() => {
    const img = document.getElementById("shot");
    const s = window.__springshot;
    return {
      renders: s.renders,
      naturalWidth: img.naturalWidth,
      naturalHeight: img.naturalHeight,
      pixelWidth: s.last.pixelWidth,
      pixelHeight: s.last.pixelHeight,
      ms: s.last.ms,
      warnings: s.last.warnings,
      size: s.last.blob.size,
      src: img.src,
    };
  });
}

const digest = (page) =>
  page.evaluate(async () => {
    const buf = await window.__springshot.last.blob.arrayBuffer();
    const hash = await crypto.subtle.digest("SHA-256", buf);
    return [...new Uint8Array(hash)].map((b) => b.toString(16).padStart(2, "0")).join("");
  });

const expectedSize = (page, id) =>
  page.evaluate((id) => {
    const d = window.__springshot.info.devices.find((d) => d.id === id);
    return d ? { width: Math.ceil(d.width * d.scale), height: Math.ceil(d.height * d.scale), name: d.name } : null;
  }, id);

function watch(page, errors, label) {
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(`[${label}] console: ${m.text()}`);
  });
  page.on("pageerror", (e) => errors.push(`[${label}] pageerror: ${e.message}`));
  page.on("requestfailed", (r) => errors.push(`[${label}] request failed: ${r.url()} ${r.failure()?.errorText || ""}`));
  page.on("response", (r) => {
    if (r.status() >= 400) errors.push(`[${label}] HTTP ${r.status()}: ${r.url()}`);
  });
}

const port = await freePort();
const server = spawn("python3", ["-m", "http.server", String(port), "--bind", "127.0.0.1", "--directory", webDir], {
  stdio: "ignore",
});
const base = `http://127.0.0.1:${port}/playground/`;
let browser;
const errors = [];

try {
  await waitForServer(base);
  browser = await chromium.launch();

  // ---------------------------------------------------------- desktop ----
  const desktop = await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
  const page = await desktop.newPage();
  watch(page, errors, "desktop");
  const t0 = Date.now();
  await page.goto(base);
  await page.waitForFunction(() => window.__springshot.previews > 0 && document.getElementById("shot").naturalWidth > 0, null, { timeout: 60_000 });
  const firstPaint = Date.now() - t0;
  const previewWidth = await page.evaluate(() => document.getElementById("shot").naturalWidth);
  let r = await nextRender(page, 0);
  check(previewWidth > 0, "a preview appears first", `${previewWidth} px wide, ${firstPaint} ms after navigation`);
  check(true, "the full-size render follows", `${Date.now() - t0} ms after navigation, render ${Math.round(r.ms)} ms`);
  check((await page.title()) === "springshot playground", "page title is springshot playground");
  check((await page.locator('.top a[href="../"]').count()) >= 1, "links back to the landing page");
  check((await page.locator('a[href="https://github.com/juanluisrto/springshot"]').count()) === 1, "links to the repository");

  const info = await page.evaluate(() => {
    const i = window.__springshot.info;
    return {
      version: i.version,
      devices: i.devices.length,
      wallpapers: i.wallpapers.length,
      apps: i.apps.length,
      widgetKinds: i.widgetKinds.length,
      examples: i.examples.length,
    };
  });
  check(
    info.devices > 0 && info.wallpapers > 0 && info.apps > 0 && info.widgetKinds > 3,
    "info() lists devices, wallpapers, apps, widget kinds",
    JSON.stringify(info),
  );
  const exampleCount = await page.locator("#example option").count();
  check(exampleCount >= 1, "example picker is populated", `${exampleCount} entries`);

  // Every example renders without an error.
  const names = await page.locator("#example option").evaluateAll((os) => os.map((o) => o.value));
  for (const name of names) {
    await page.selectOption("#example", name);
    try {
      r = await nextRender(page, r.renders);
      const problem = await page.evaluate(() => window.__springshot.problem);
      check(!problem, `example "${name}" renders`, problem ? problem.message : `${r.pixelWidth}x${r.pixelHeight}, ${Math.round(r.ms)} ms, ${r.warnings.length} warning(s)`);
      if (r.warnings.length) console.log(`     warnings: ${r.warnings.join(" | ")}`);
    } catch {
      const problem = await page.evaluate(() => window.__springshot.problem);
      check(false, `example "${name}" renders`, problem ? problem.message : "timed out");
    }
  }

  // Known scene, known size.
  await page.selectOption("#example", "starter");
  r = await nextRender(page, r.renders);
  let want = await expectedSize(page, "iphone-17-pro");
  check(
    want && r.naturalWidth === want.width && r.naturalHeight === want.height,
    "starter scene has the device's pixel size",
    `${r.naturalWidth}x${r.naturalHeight}, expected ${want?.width}x${want?.height}`,
  );
  check(r.warnings.length === 0, "starter scene renders without warnings", r.warnings.join(" | "));
  const lightHash = await digest(page);
  await page.screenshot({ path: join(outDir, "desktop.png") });
  const starterText = await page.inputValue("#scene");

  // A quick control edits the JSON and re-renders.
  await page.locator('input[name="appearance"][value="dark"]').check({ force: true });
  r = await nextRender(page, r.renders);
  const darkHash = await digest(page);
  const sceneText = await page.inputValue("#scene");
  check(/"appearance": "dark"/.test(sceneText), "appearance control writes the scene JSON");
  check(
    sceneText === starterText.replace('"appearance": "light"', '"appearance": "dark"'),
    "a quick control changes only its own member of the JSON text",
    `${starterText.split("\n").length} lines before, ${sceneText.split("\n").length} after`,
  );
  check(darkHash !== lightHash, "appearance control re-renders different pixels");

  // Another device changes the output size.
  const other = await page.evaluate(() => {
    const cur = window.__springshot.info.devices.find((d) => d.id === "iphone-17-pro");
    const o = window.__springshot.info.devices.find((d) => d.width !== cur.width);
    return o ? o.id : null;
  });
  if (other) {
    await page.selectOption("#device", other);
    r = await nextRender(page, r.renders);
    want = await expectedSize(page, other);
    check(
      r.naturalWidth === want.width && r.naturalHeight === want.height,
      `device control re-renders at the new size (${other})`,
      `${r.naturalWidth}x${r.naturalHeight}, expected ${want.width}x${want.height}`,
    );
    await page.selectOption("#device", "iphone-17-pro");
    r = await nextRender(page, r.renders);
  } else {
    check(true, "device control (skipped: only one device size)");
  }

  // Wallpaper, style, time, frame and dock controls all reach the scene.
  const preset = await page.evaluate(() => window.__springshot.info.wallpapers.find((w) => w !== "aurora"));
  await page.selectOption("#wallpaper", `preset:${preset}`);
  r = await nextRender(page, r.renders);
  check((await page.inputValue("#scene")).includes(`"preset": "${preset}"`), "wallpaper control writes the scene JSON");

  await page.locator('input[name="style"][value="ios18"]').check({ force: true });
  r = await nextRender(page, r.renders);
  check(/"style": "ios18"/.test(await page.inputValue("#scene")), "style control writes the scene JSON");

  await page.fill("#now", "2026-12-24T18:30");
  r = await nextRender(page, r.renders);
  check(/"now": "2026-12-24T18:30:00"/.test(await page.inputValue("#scene")), "time control writes the scene JSON");

  const unframed = { w: r.naturalWidth, h: r.naturalHeight };
  await page.locator("#frame").check({ force: true });
  r = await nextRender(page, r.renders);
  check(/"frame": true/.test(await page.inputValue("#scene")), "frame toggle writes the scene JSON");
  check(r.naturalWidth > unframed.w && r.naturalHeight > unframed.h, "frame toggle enlarges the image", `${r.naturalWidth}x${r.naturalHeight}`);
  await page.screenshot({ path: join(outDir, "desktop-frame-dark-scene.png") });
  await page.locator("#frame").uncheck({ force: true });
  r = await nextRender(page, r.renders);

  // A frame colour survives switching the frame off and on.
  if (names.includes("home-promax-framed")) {
    await page.selectOption("#example", "home-promax-framed");
    r = await nextRender(page, r.renders);
    const colour = (/"frame": ("[^"]+")/.exec(await page.inputValue("#scene")) || [])[1];
    await page.locator("#frame").uncheck({ force: true });
    r = await nextRender(page, r.renders);
    const off = /"frame": false/.test(await page.inputValue("#scene"));
    await page.locator("#frame").check({ force: true });
    r = await nextRender(page, r.renders);
    const back = (/"frame": ("[^"]+"|true|false)/.exec(await page.inputValue("#scene")) || [])[1];
    check(!!colour && off && back === colour, "frame toggle keeps the frame colour", `${colour} -> false -> ${back}`);
    await page.selectOption("#example", "starter");
    r = await nextRender(page, r.renders);
  }

  // Hand formatting survives a control, and the control's edit can be undone in the editor.
  if (names.includes("home-classic")) {
    await page.selectOption("#example", "home-classic");
    r = await nextRender(page, r.renders);
    const classic = await page.inputValue("#scene");
    await page.locator("#scene").click();
    await page.keyboard.press("Control+End");
    await page.keyboard.type(" ");
    const typed = await page.inputValue("#scene");
    await page.locator("#frame").check({ force: true });
    r = await nextRender(page, r.renders);
    const framed = await page.inputValue("#scene");
    check(
      framed.split("\n").length === classic.split("\n").length + 1 && framed.includes('"facetime", "calendar", "photos", "camera",\n'),
      "a control keeps the hand formatting of the rest of the scene",
      `${classic.split("\n").length} lines -> ${framed.split("\n").length}`,
    );
    check((await page.evaluate(() => document.activeElement.id)) === "frame", "focus returns to the control");
    await page.locator("#scene").focus();
    await page.keyboard.press("Control+z");
    check((await page.inputValue("#scene")) === typed, "Ctrl+Z in the editor undoes the control's edit");
    await page.keyboard.press("Control+z");
    check((await page.inputValue("#scene")) === classic, "and then the typing before it");
    await page.selectOption("#example", "starter");
    r = await nextRender(page, r.renders);
  }

  // Icons, labels, wallpaper blur/dim and status bar controls: each rewrites
  // only its own top-level member and the pixels change.
  await page.selectOption("#example", "starter");
  r = await nextRender(page, r.renders);
  const sceneNow = async () => JSON.parse(await page.inputValue("#scene"));
  const radio = (name, value) => page.locator(`input[name="${name}"][value="${value}"]`);
  let lastHash = await digest(page);
  async function edit(what, key, act, expect, { repaint = true } = {}) {
    const before = await sceneNow();
    await act();
    r = await nextRender(page, r.renders);
    const after = await sceneNow();
    const others = [...new Set([...Object.keys(before), ...Object.keys(after)])].filter(
      (k) => k !== key && JSON.stringify(before[k]) !== JSON.stringify(after[k]),
    );
    const problem = await page.evaluate(() => window.__springshot.problem);
    check(!problem && expect(after[key], after) && others.length === 0, `${what} writes "${key}" only`, `${key}: ${JSON.stringify(after[key])}${others.length ? `, also changed ${others}` : ""}${problem ? `, ${problem.message}` : ""}`);
    const hash = await digest(page);
    if (repaint) check(hash !== lastHash, `${what} changes the render`);
    lastHash = hash;
  }

  await edit("icon size Large", "icons", () => radio("icon-size", "large").check({ force: true }), (v) => v?.size === "large");
  check(await page.locator("#labels").isDisabled(), "the Labels switch is disabled with Large icons", await page.locator("#labels-text").textContent());
  await page.screenshot({ path: join(outDir, "desktop-large-icons.png") });
  await edit("icon size Regular", "icons", () => radio("icon-size", "regular").check({ force: true }), (v) => v?.size === "regular");
  check(await page.locator("#labels").isEnabled() && (await page.locator("#labels").isChecked()), "the Labels switch is back with Regular icons");
  await edit("Labels off", "labels", () => page.locator("#labels").uncheck({ force: true }), (v) => v === false);
  await edit("Labels on", "labels", () => page.locator("#labels").check({ force: true }), (v) => v === true);

  check(await page.locator("#icon-tint").isHidden(), "the tint colour is hidden for Light icons");
  await edit("icon theme Dark", "icons", () => radio("icon-theme", "dark").check({ force: true }), (v) => v?.appearance === "dark" && v.size === "regular");
  await edit("icon theme Tinted", "icons", () => radio("icon-theme", "tinted").check({ force: true }), (v) => v?.appearance === "tinted" && /^#[0-9a-f]{6}$/.test(v.tint));
  check(await page.locator("#icon-tint").isVisible(), "the tint colour shows for Tinted icons");
  await edit("tint colour", "icons", () => page.fill("#icon-tint", "#ff9f0a"), (v) => v?.tint === "#ff9f0a" && v.appearance === "tinted");
  await page.screenshot({ path: join(outDir, "desktop-tinted.png") });
  await edit("icon theme Light", "icons", () => radio("icon-theme", "light").check({ force: true }), (v) => v?.appearance === "light");

  await edit("wallpaper blur", "wallpaper", () => page.fill("#wall-blur", "12"), (v) => v?.blur === 12 && v.preset === "aurora");
  check((await page.locator("#wall-blur-val").textContent()) === "12 pt", "the blur readout follows the slider");
  await edit("wallpaper dim", "wallpaper", () => page.fill("#wall-dim", "0.4"), (v) => v?.dim === 0.4 && v.blur === 12 && v.preset === "aurora");
  const otherPreset = await page.evaluate(() => window.__springshot.info.wallpapers.find((w) => w !== "aurora"));
  await edit("the wallpaper preset (keeping blur and dim)", "wallpaper", () => page.selectOption("#wallpaper", `preset:${otherPreset}`), (v) => v?.preset === otherPreset && v.blur === 12 && v.dim === 0.4);
  // A bare-string wallpaper becomes an object first.
  await page.fill("#scene", (await page.inputValue("#scene")).replace(/"wallpaper": \{[^}]*\}/, '"wallpaper": "aurora"'));
  r = await nextRender(page, r.renders);
  lastHash = await digest(page);
  check((await page.inputValue("#wall-blur")) === "0" && (await page.inputValue("#wallpaper")) === "preset:aurora", "a bare-string wallpaper is reflected by the controls");
  await edit("blur on a bare-string wallpaper", "wallpaper", () => page.fill("#wall-blur", "20"), (v) => v?.preset === "aurora" && v.blur === 20);
  await edit("blur back to 0", "wallpaper", () => page.fill("#wall-blur", "0"), (v) => v?.preset === "aurora" && !("blur" in v));

  await edit("battery level", "statusBar", () => page.fill("#battery", "15"), (v) => v?.battery === 0.15);
  await edit("Charging", "statusBar", () => page.locator("#charging").check(), (v) => v?.charging === true && v.battery === 0.15);
  await edit("Show percentage", "statusBar", () => page.locator("#show-percentage").check(), (v) => v?.showPercentage === true);
  await edit("signal bars", "statusBar", () => radio("signal", "2").check({ force: true }), (v) => v?.signal === 2);
  await edit("Wi-Fi arcs", "statusBar", () => radio("wifi", "1").check({ force: true }), (v) => v?.wifi === 1);
  await edit("Network text", "statusBar", async () => {
    await page.fill("#network", "5G");
    await page.press("#network", "Enter");
  }, (v) => v?.network === "5G" && v.wifi === 0);
  check(await radio("wifi", "0").isChecked(), "Network text switches the Wi-Fi control to Off");
  await edit("24-hour clock", "statusBar", () => page.locator("#hour24").check({ force: true }), (v) => v?.hour24 === true);
  await page.screenshot({ path: join(outDir, "desktop-statusbar.png") });
  await edit("clearing the Network text", "statusBar", async () => {
    await page.fill("#network", "");
    await page.press("#network", "Enter");
  }, (v) => !("network" in v) && v.wifi === 1);

  // Editing the JSON by hand moves the controls.
  const hand = await sceneNow();
  hand.icons = "large";
  hand.statusBar = { battery: 0.5, wifi: 2, signal: 1, network: "LTE", hour24: false, charging: false };
  hand.wallpaper = { preset: "aurora", blur: 7, dim: 0.2 };
  await page.fill("#scene", JSON.stringify(hand, null, 2));
  r = await nextRender(page, r.renders);
  const reflected = await page.evaluate(() => {
    const on = (name) => document.querySelector(`input[name="${name}"]:checked`)?.value;
    const v = (id) => document.getElementById(id);
    return {
      size: on("icon-size"), theme: on("icon-theme"), labelsDisabled: v("labels").disabled, battery: v("battery").value,
      wifi: on("wifi"), signal: on("signal"), network: v("network").value, hour24: v("hour24").checked,
      charging: v("charging").checked, blur: v("wall-blur").value, dim: v("wall-dim").value,
    };
  });
  check(
    JSON.stringify(reflected) === JSON.stringify({ size: "large", theme: "light", labelsDisabled: true, battery: "50", wifi: "2", signal: "1", network: "LTE", hour24: false, charging: false, blur: "7", dim: "0.2" }),
    "hand-edited icons, statusBar and wallpaper are reflected by the controls",
    JSON.stringify(reflected),
  );
  await page.selectOption("#example", "starter");
  r = await nextRender(page, r.renders);

  await page.locator("#dock-chips li button").first().click();
  r = await nextRender(page, r.renders);
  check((await page.locator("#dock-chips li").count()) === 3, "dock chip removes an app");
  await page.fill("#dock-add", "notes");
  await page.press("#dock-add", "Enter");
  r = await nextRender(page, r.renders);
  check(/"dock": \[.*"notes"\]/.test(await page.inputValue("#scene")), "dock input adds an app");

  // Live validation: broken JSON is reported with a position and nothing is rendered.
  const good = await page.inputValue("#scene");
  await page.fill("#scene", good.replace('"device":', '"device" '));
  await page.waitForSelector("#problem:not([hidden])");
  let problem = await page.evaluate(() => window.__springshot.problem);
  check(problem.source === "JSON" && problem.line === 2, "broken JSON is reported with its line", `${problem.message} @ ${problem.line}:${problem.col}`);
  check(await page.locator("#device").isDisabled(), "quick controls are disabled while the JSON is broken");

  // An error from the engine is shown too.
  await page.fill("#scene", good.replace('"iphone-17-pro"', '"iphone-0"'));
  await page.waitForFunction(() => window.__springshot.problem && window.__springshot.problem.source === "Scene");
  problem = await page.evaluate(() => window.__springshot.problem);
  check(/unknown device/i.test(problem.message), "engine errors are readable", problem.message.slice(0, 80));
  await page.screenshot({ path: join(outDir, "desktop-error.png") });

  await page.fill("#scene", good);
  r = await nextRender(page, r.renders);
  check(await page.locator("#problem").isHidden(), "the error clears when the scene is valid again");

  // A value of the wrong shape is explained, not reported as serde's "untagged enum".
  const fresh = () => page.waitForFunction(() => !window.__springshot.problem && document.getElementById("status").textContent === "Valid");
  for (const [what, text, expect] of [
    ["a bad widget size", good.replace('{ "app": "photos" }', '{ "widget": { "kind": "weather" }, "size": "huge" }'), /^items\[\d+\]: "size" is "huge"/],
    ["a bad wallpaper", good.replace(/"wallpaper": \{[^}]*\}/, '"wallpaper": { "gradient": ["#f00", "#00f"] }'), /^wallpaper must be/],
  ]) {
    await page.fill("#scene", text);
    await page.waitForFunction(() => window.__springshot.problem && window.__springshot.problem.source === "Scene");
    problem = await page.evaluate(() => window.__springshot.problem);
    check(text !== good && expect.test(problem.message) && !/untagged/.test(problem.message), `${what} is explained`, problem.message.split("\n")[0]);
    await page.fill("#scene", good);
    await fresh();
  }

  // A misspelt top-level key is pointed out.
  await page.fill("#scene", good.replace('"device":', '"devcie":'));
  await page.waitForFunction(() => document.querySelectorAll("#warnings li").length > 0);
  const hint = await page.locator("#warnings li").first().textContent();
  check(/"devcie".*"device"/.test(hint), "a misspelt scene key gets a warning", hint);
  await page.fill("#scene", good);
  await page.waitForFunction(() => document.querySelectorAll("#warnings li").length === 0);
  r = await nextRender(page, r.renders);

  // Typing while the slow full-size render runs cancels it: the next preview is not stuck behind it.
  const previewsBefore = await page.evaluate(() => window.__springshot.previews);
  await page.fill("#scene", good.replace('"badge": 3', '"badge": 4'));
  await page.waitForFunction((n) => window.__springshot.previews > n, previewsBefore);
  await page.waitForTimeout(450); // the full-size render has started by now
  const tEdit = Date.now();
  await page.fill("#scene", good.replace('"badge": 3', '"badge": 5'));
  await page.waitForFunction((n) => window.__springshot.previews > n, previewsBefore + 1);
  const previewLatency = Date.now() - tEdit;
  check(previewLatency < 1500, "an edit during a full-size render previews promptly", `${previewLatency} ms`);
  await page.fill("#scene", good);
  r = await nextRender(page, r.renders);

  // Exports.
  const [pngDownload] = await Promise.all([page.waitForEvent("download"), page.click("#download-png")]);
  const pngPath = join(outDir, "download.png");
  await pngDownload.saveAs(pngPath);
  const png = readFileSync(pngPath);
  const size = pngSize(png);
  check(size && size.width === r.naturalWidth && size.height === r.naturalHeight, "Download PNG saves the rendered image", `${pngDownload.suggestedFilename()}, ${size?.width}x${size?.height}, ${png.length} bytes`);

  const [svgDownload] = await Promise.all([page.waitForEvent("download"), page.click("#download-svg")]);
  const svgPath = join(outDir, "download-flat.svg");
  await svgDownload.saveAs(svgPath);
  const flat = readFileSync(svgPath, "utf8");
  check(flat.trimStart().startsWith("<svg") && !/<text[\s>]/.test(flat), "Download SVG (text as paths) has no <text>", `${flat.length} chars`);

  await page.locator("#flatten").uncheck();
  const [svgDownload2] = await Promise.all([page.waitForEvent("download"), page.click("#download-svg")]);
  const svgPath2 = join(outDir, "download.svg");
  await svgDownload2.saveAs(svgPath2);
  const live = readFileSync(svgPath2, "utf8");
  check(live.includes("<svg") && /<text[\s>]/.test(live), "Download SVG (live text) keeps <text>", `${live.length} chars`);

  await desktop.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.click("#copy-svg");
  await page.waitForFunction(() => document.getElementById("copy-svg").textContent !== "Copy SVG", null, { timeout: 30_000 });
  const copied = await page.evaluate(() => navigator.clipboard.readText());
  check(copied.includes("<svg"), "Copy SVG puts the SVG on the clipboard", `${copied.length} chars`);

  // Assets: add the downloaded PNG, use it as the wallpaper.
  await page.setInputFiles("#file", pngPath);
  await page.waitForSelector("#asset-list li");
  check((await page.locator("#asset-list .asset-name").first().textContent()) === "download.png", "picked files are listed as assets");
  r = await nextRender(page, r.renders);
  const before = await digest(page);
  await page.selectOption("#wallpaper", "image:download.png");
  r = await nextRender(page, r.renders);
  check(/"image": "download.png"/.test(await page.inputValue("#scene")), "an asset can be picked as the wallpaper");
  check((await digest(page)) !== before && r.warnings.length === 0, "the asset is used by the render", r.warnings.join(" | "));

  await page.selectOption("#wallpaper", "");
  r = await nextRender(page, r.renders);
  await page.locator('#asset-list .asset-use[data-asset="download.png"]').click();
  r = await nextRender(page, r.renders);
  check(
    /"image": "download.png"/.test(await page.inputValue("#scene")) && (await page.locator('#asset-list .asset-use[data-asset="download.png"]').getAttribute("aria-pressed")) === "true",
    'the "Wallpaper" button of an asset sets it as the wallpaper',
  );

  // Drag and drop goes through the same path.
  const dt = await page.evaluateHandle(() => {
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024"><rect width="1024" height="1024" fill="#111"/><circle cx="512" cy="512" r="300" fill="#fff"/></svg>';
    const d = new DataTransfer();
    d.items.add(new File([svg], "icon.svg", { type: "image/svg+xml" }));
    return d;
  });
  await page.dispatchEvent("body", "drop", { dataTransfer: dt });
  await page.waitForFunction(() => document.querySelectorAll("#asset-list li").length === 2);
  r = await nextRender(page, r.renders);
  const withIcon = (await page.inputValue("#scene")).replace('{ "app": "photos" }', '{ "app": "custom", "label": "Mine", "icon": "icon.svg" }');
  await page.fill("#scene", withIcon);
  r = await nextRender(page, r.renders);
  check(withIcon.includes("icon.svg") && r.warnings.length === 0, "a dropped file works as a custom app icon", r.warnings.join(" | "));
  await page.screenshot({ path: join(outDir, "desktop-assets.png") });
  await desktop.close();

  // ------------------------------------------------------------ deep link ----
  // The landing page's gallery links to playground/?example=<name>.
  {
    const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
    const linked = await ctx.newPage();
    watch(linked, errors, "deep link");
    await linked.goto(`${base}?example=home-tracker`);
    await nextRender(linked, 0);
    const got = await linked.evaluate(() => ({
      example: document.getElementById("example").value,
      scene: document.getElementById("scene").value,
      search: location.search,
    }));
    check(got.example === "home-tracker" && got.scene.includes('"stat"'), "?example=<name> opens that example", got.example);
    check(got.search === "", "the query is removed once the example is loaded", got.search || "no query");
    await linked.goto(`${base}?example=no-such-scene`);
    await nextRender(linked, 0);
    check((await linked.evaluate(() => document.getElementById("scene").value.length)) > 2, "an unknown ?example falls back to a scene");
    await ctx.close();
  }

  // -------------------------------------------------- dark colour scheme ----
  const dark = await browser.newContext({ viewport: { width: 1440, height: 900 }, colorScheme: "dark" });
  const darkPage = await dark.newPage();
  watch(darkPage, errors, "dark");
  await darkPage.goto(base);
  await nextRender(darkPage, 0);
  const bg = await darkPage.evaluate(() => getComputedStyle(document.body).backgroundColor);
  check(bg === "rgb(10, 10, 10)", "dark colour scheme is applied", bg);
  await darkPage.screenshot({ path: join(outDir, "desktop-dark.png") });
  await dark.close();

  // ------------------------------------------------------ phone width ----
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true });
  const mobile = await phone.newPage();
  watch(mobile, errors, "mobile");
  await mobile.goto(base);
  r = await nextRender(mobile, 0);
  const overflow = await mobile.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  check(overflow <= 0, "no horizontal scrolling at 390 px", `overflow ${overflow}px`);
  const box = await mobile.locator("#shot").boundingBox();
  check(box && box.width > 150 && box.x >= 0 && box.x + box.width <= 390, "the phone fits a 390 px viewport", `${Math.round(box.width)}x${Math.round(box.height)} css px`);
  const touch = await mobile.evaluate(() => {
    const h = (sel) => Math.round(document.querySelector(sel).getBoundingClientRect().height);
    return { editorFont: parseFloat(getComputedStyle(document.getElementById("scene")).fontSize), chip: h("#dock-chips li button"), format: h("#format"), link: h(".top nav a") };
  });
  check(touch.editorFont >= 16, "the editor text is 16 px at phone width (no iOS focus zoom)", `${touch.editorFont}px`);
  check(touch.chip >= 32 && touch.format >= 32 && touch.link >= 32, "touch targets are at least 32 px high", JSON.stringify(touch));
  const spill = await mobile.evaluate(() =>
    [...document.querySelectorAll("#controls input, #controls select, #controls .seg, #controls .switch, #controls .label")]
      .filter((n) => n.offsetParent && (n.getBoundingClientRect().right > 390.5 || n.getBoundingClientRect().left < -0.5))
      .map((n) => n.id || n.name || n.className),
  );
  check(spill.length === 0, "every quick control fits a 390 px viewport", spill.join(", "));
  const clipped = await mobile.evaluate(() =>
    [...document.querySelectorAll("#controls .seg span, #controls .switch-text, #controls .check span")]
      .filter((n) => n.scrollWidth > n.clientWidth + 1 && n.clientWidth > 0)
      .map((n) => n.textContent),
  );
  check(clipped.length === 0, "no control text is clipped at 390 px", clipped.join(", "));
  await mobile.screenshot({ path: join(outDir, "mobile.png") });
  await mobile.screenshot({ path: join(outDir, "mobile-full.png"), fullPage: true });
  await mobile.locator('input[name="appearance"][value="dark"]').check({ force: true });
  r = await nextRender(mobile, r.renders);
  check(true, "controls re-render at phone width", `${Math.round(r.ms)} ms`);
  await mobile.locator('input[name="icon-size"][value="large"]').check({ force: true });
  r = await nextRender(mobile, r.renders);
  await mobile.locator('input[name="icon-theme"][value="tinted"]').check({ force: true });
  r = await nextRender(mobile, r.renders);
  await mobile.fill("#battery", "35");
  r = await nextRender(mobile, r.renders);
  const mobileScene = JSON.parse(await mobile.inputValue("#scene"));
  check(
    mobileScene.icons?.size === "large" && mobileScene.icons.appearance === "tinted" && mobileScene.statusBar?.battery === 0.35,
    "icon and status bar controls work at phone width",
    JSON.stringify({ icons: mobileScene.icons, statusBar: mobileScene.statusBar }),
  );
  await mobile.locator("#controls").scrollIntoViewIfNeeded();
  await mobile.evaluate(() => window.scrollTo(0, document.getElementById("controls").getBoundingClientRect().top + window.scrollY - 8));
  await mobile.screenshot({ path: join(outDir, "mobile-controls.png") });
  await mobile.screenshot({ path: join(outDir, "mobile-full-controls.png"), fullPage: true });
  await phone.close();

  check(errors.length === 0, "no console errors, page errors or failed requests", errors.join("\n     "));
} catch (e) {
  failures++;
  console.log(`FAIL ${e.stack || e}`);
  if (errors.length) console.log(`     browser errors:\n     ${errors.join("\n     ")}`);
} finally {
  if (browser) await browser.close();
  server.kill();
}

console.log(failures ? `\n${failures} check(s) failed` : `\nall checks passed, screenshots in ${outDir}`);
process.exit(failures ? 1 : 0);
