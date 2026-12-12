#!/usr/bin/env node
// Tests the npm tarballs in out/npm/tarballs/ the way a user meets them:
// installed from the tarball into a clean directory, then run.
//
//   tools/ship/test-npm.mjs [--only cli|core] [--no-browser] [--types] [--bundler] [--jest] [--keep] [--dir out/npm]
//
//   cli    springshot + the platform package of this machine: install (also
//          with --ignore-scripts and as a global install), --version, a render
//          of examples/home-classic.json (1206 x 2622), stdin/stdout, exit
//          codes, signals, SPRINGSHOT_BINARY, the missing-package and the
//          unsupported-platform messages.
//   core   springshot-core: import and require in Node, every method, and
//          the page + a module worker in headless Chromium through Playwright
//          (skipped with a note when Playwright is not installed; --no-browser
//          skips it outright).
//   --types     also type-check a TypeScript import and require (installs
//               typescript from the registry: needs the network)
//   --bundler   also bundle a page with Vite, no configuration, and load the
//               result in Chromium; and bundle a require() with esbuild, where
//               the .wasm has to be passed as { wasm } (installs vite: needs
//               the network)
//   --jest      also run the README's CommonJS example as a Jest test, with
//               Jest's default configuration (installs jest: needs the network)
//   --keep      keep the temporary directories
//
// Installs run with --offline and an empty npm user configuration: no
// registry, no credentials. Renders are written to out/npm/test/.
// Everything runs on the node that runs this script and is first on PATH:
// to test another version, put it first on PATH and run this with it.
// Exit code 0 when every test passes. See docs/NPM.md.

import { execFileSync, spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const args = process.argv.slice(2);
const flag = (name) => args.includes(name);
const option = (name, fallback) => (args.includes(name) ? args[args.indexOf(name) + 1] : fallback);
if (flag('-h') || flag('--help')) {
  console.log(fs.readFileSync(fileURLToPath(import.meta.url), 'utf8').split('\n').slice(1, 30).map((l) => l.replace(/^\/\/ ?/, '')).join('\n'));
  process.exit(0);
}
const only = option('--only', 'all');
const dir = path.resolve(option('--dir', path.join(root, 'out', 'npm')));
const tarballs = path.join(dir, 'tarballs');
const results = path.join(dir, 'test');
fs.mkdirSync(results, { recursive: true });

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'springshot-npm-test-'));
const emptyConfig = path.join(tmp, 'empty.npmrc');
fs.writeFileSync(emptyConfig, '');
// npm without the user's configuration: nothing here needs a credential.
const npmEnv = { ...process.env, NPM_CONFIG_USERCONFIG: emptyConfig, npm_config_userconfig: emptyConfig, NO_UPDATE_NOTIFIER: '1' };
delete npmEnv.NODE_AUTH_TOKEN;
delete npmEnv.NPM_TOKEN;

let passed = 0;
const failures = [];
function ok(name, detail = '') {
  passed++;
  console.log(`  ok    ${name}${detail ? `  (${detail})` : ''}`);
}
function fail(name, detail) {
  failures.push(name);
  console.log(`  FAIL  ${name}\n        ${String(detail).split('\n').join('\n        ')}`);
}
function expect(name, condition, detail = '', failDetail = '') {
  if (condition) ok(name, detail);
  else fail(name, failDetail || detail || 'condition is false');
}
function note(text) {
  console.log(`  note  ${text}`);
}

function npm(argv, options = {}) {
  const r = spawnSync('npm', argv, { encoding: 'utf8', env: npmEnv, ...options });
  if (r.status !== 0) throw new Error(`npm ${argv.join(' ')}\n${r.stdout}\n${r.stderr}`);
  return r.stdout;
}
const offline = ['--offline', '--no-audit', '--no-fund', '--loglevel=error'];
// The launcher and npm start whatever "node" is first on PATH: say when that is not this one.
{
  const onPath = spawnSync('node', ['--version'], { encoding: 'utf8' }).stdout?.trim();
  console.log(`node ${process.version}${onPath && onPath !== process.version ? ` (but "node" on PATH is ${onPath}: the CLI tests run on that one)` : ''}, ${process.platform} ${process.arch}`);
}

function pngSize(data) {
  const signature = [137, 80, 78, 71, 13, 10, 26, 10];
  if (data.length < 24 || signature.some((b, i) => data[i] !== b)) return 'not a PNG';
  return `${data.readUInt32BE(16)}x${data.readUInt32BE(20)}`;
}

function manifestOf(name) {
  const file = path.join(dir, name, 'package.json');
  return fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : null;
}
function tarball(name) {
  const m = manifestOf(name);
  if (!m) return null;
  const file = path.join(tarballs, `${name}-${m.version}.tgz`);
  return fs.existsSync(file) ? file : null;
}

// --------------------------------------------------------------------- cli

async function testCli() {
  console.log('springshot (CLI)');
  const platformName = `springshot-${process.platform}-${process.arch}`;
  const main = tarball('springshot');
  const platform = tarball(platformName);
  if (!main || !platform) {
    fail('tarballs', `need springshot and ${platformName} in ${tarballs}: run package-npm.mjs for this machine, then pack-npm.sh`);
    return;
  }
  const version = manifestOf('springshot').version;
  const exe = process.platform === 'win32' ? 'springshot.cmd' : 'springshot';
  const scene = path.join(root, 'examples', 'home-classic.json');

  // 1. local install, with and without install scripts
  for (const [label, extra] of [['install', []], ['install --ignore-scripts', ['--ignore-scripts']]]) {
    const prefix = path.join(tmp, label.replace(/\W+/g, '-'));
    fs.mkdirSync(prefix);
    try {
      npm(['install', '--prefix', prefix, ...offline, ...extra, main, platform]);
      const bin = path.join(prefix, 'node_modules', '.bin', exe);
      const got = execFileSync(bin, ['--version'], { encoding: 'utf8' }).trim();
      expect(`${label}: --version`, got === `springshot ${version}`, got, `printed "${got}", expected "springshot ${version}"`);
      const out = path.join(results, `cli-${label.replace(/\W+/g, '-')}.png`);
      fs.rmSync(out, { force: true });
      execFileSync(bin, ['render', scene, '-o', out], { stdio: ['ignore', 'pipe', 'pipe'] });
      const size = pngSize(fs.readFileSync(out));
      expect(`${label}: render examples/home-classic.json`, size === '1206x2622', size, `the PNG is ${size}, expected 1206x2622`);
    } catch (e) {
      fail(label, e.message);
    }
  }
  const prefix = path.join(tmp, 'install');
  const bin = path.join(prefix, 'node_modules', '.bin', exe);
  const launcher = path.join(prefix, 'node_modules', 'springshot', 'bin', 'springshot.js');
  const scripts = ['springshot', platformName].flatMap((n) =>
    Object.keys(JSON.parse(fs.readFileSync(path.join(prefix, 'node_modules', n, 'package.json'), 'utf8')).scripts || {}));
  expect('no install scripts in either package', scripts.length === 0, '', `scripts: ${scripts.join(', ')}`);

  // 2. global install
  try {
    const globalPrefix = path.join(tmp, 'global');
    npm(['install', '-g', '--prefix', globalPrefix, ...offline, main, platform]);
    const globalBin = process.platform === 'win32' ? path.join(globalPrefix, exe) : path.join(globalPrefix, 'bin', exe);
    const got = execFileSync(globalBin, ['--version'], { encoding: 'utf8' }).trim();
    expect('install -g: --version', got === `springshot ${version}`, got);
  } catch (e) {
    fail('install -g', e.message);
  }

  // 3. streams and exit codes go through
  {
    const r = spawnSync(bin, ['render', '-', '-o', '-'], { input: fs.readFileSync(scene) });
    const size = pngSize(r.stdout);
    expect('stdin to stdout: render - -o -', r.status === 0 && size === '1206x2622', size, `exit ${r.status}, ${size}, ${r.stderr}`);
  }
  {
    const r = spawnSync(bin, ['render', path.join(tmp, 'missing.json'), '-o', path.join(tmp, 'x.png')], { encoding: 'utf8' });
    expect('exit code 5 (scene not readable) is forwarded', r.status === 5 && /error:/.test(r.stderr), `exit ${r.status}`, `exit ${r.status}: ${r.stderr}`);
  }
  {
    const r = spawnSync(bin, ['render', '--no-such-flag'], { encoding: 'utf8' });
    expect('exit code 2 (usage error) is forwarded', r.status === 2, `exit ${r.status}`, `exit ${r.status}: ${r.stderr}`);
  }
  {
    const bad = path.join(tmp, 'bad.json');
    fs.writeFileSync(bad, '{ "device": ');
    const r = spawnSync(bin, ['render', bad, '-o', path.join(tmp, 'x.png')], { encoding: 'utf8' });
    expect('exit code 3 (invalid scene) is forwarded', r.status === 3, `exit ${r.status}`, `exit ${r.status}: ${r.stderr}`);
  }

  // 4. SPRINGSHOT_BINARY
  if (process.platform !== 'win32') {
    const fake = path.join(tmp, 'fake-springshot');
    fs.writeFileSync(fake, '#!/bin/sh\necho "fake $*"\nexit 7\n', { mode: 0o755 });
    const r = spawnSync(bin, ['a', 'b c'], { encoding: 'utf8', env: { ...process.env, SPRINGSHOT_BINARY: fake } });
    expect('SPRINGSHOT_BINARY runs that binary, arguments and exit code intact', r.status === 7 && r.stdout.trim() === 'fake a b c',
      `"${r.stdout.trim()}", exit ${r.status}`, `exit ${r.status}, stdout "${r.stdout}", stderr "${r.stderr}"`);
  }
  {
    const r = spawnSync(process.execPath, [launcher, '--version'], { encoding: 'utf8', env: { ...process.env, SPRINGSHOT_BINARY: path.join(tmp, 'nowhere') } });
    expect('SPRINGSHOT_BINARY that is not a file: exit 127 and a message', r.status === 127 && /SPRINGSHOT_BINARY/.test(r.stderr), '', `exit ${r.status}: ${r.stderr}`);
  }

  if (process.platform !== 'win32') {
    const plain = path.join(tmp, 'not-executable');
    fs.writeFileSync(plain, '#!/bin/sh\necho hello\n', { mode: 0o644 });
    const r = spawnSync(bin, [], { encoding: 'utf8', env: { ...process.env, SPRINGSHOT_BINARY: plain } });
    expect('SPRINGSHOT_BINARY that is not executable: exit 126, the file is left alone', r.status === 126 && /not executable/.test(r.stderr) && !(fs.statSync(plain).mode & 0o111), '', `exit ${r.status}: ${r.stderr}`);

    // The packaged binary without its executable bit: the launcher restores it.
    const packaged = path.join(prefix, 'node_modules', platformName, 'bin', 'springshot');
    fs.chmodSync(packaged, 0o644);
    const again = spawnSync(bin, ['--version'], { encoding: 'utf8' });
    expect('packaged binary that lost its executable bit: repaired and run', again.status === 0 && again.stdout.trim() === `springshot ${version}`, '', `exit ${again.status}: ${again.stderr}`);
    fs.chmodSync(packaged, 0o755);
  }

  // 5. signals: the launcher passes SIGTERM on and ends by the same signal
  if (process.platform !== 'win32') {
    const sleeper = path.join(tmp, 'sleeper');
    const pidFile = path.join(tmp, 'sleeper.pid');
    fs.writeFileSync(sleeper, `#!/bin/sh\necho $$ > "${pidFile}"\nexec sleep 30\n`, { mode: 0o755 });
    const child = spawn(process.execPath, [launcher], { env: { ...process.env, SPRINGSHOT_BINARY: sleeper }, stdio: 'ignore' });
    const ended = new Promise((resolve) => child.on('exit', (code, signal) => resolve({ code, signal })));
    for (let i = 0; i < 100 && !fs.existsSync(pidFile); i++) await new Promise((r) => setTimeout(r, 50));
    await new Promise((r) => setTimeout(r, 100));
    const pid = Number(fs.readFileSync(pidFile, 'utf8'));
    child.kill('SIGTERM');
    const end = await Promise.race([ended, new Promise((r) => setTimeout(() => r({ timeout: true }), 5000))]);
    let alive = true;
    for (let i = 0; i < 20 && alive; i++) {
      try { process.kill(pid, 0); await new Promise((r) => setTimeout(r, 50)); } catch { alive = false; }
    }
    if (alive) { try { process.kill(pid, 'SIGKILL'); } catch { /* gone */ } }
    if (end.timeout) child.kill('SIGKILL');
    expect('SIGTERM is passed to the binary and the launcher ends with SIGTERM', end.signal === 'SIGTERM' && !alive,
      `launcher: ${end.signal}, binary gone`, `launcher ended with ${JSON.stringify(end)}, binary still running: ${alive}`);
  }

  // 6. the platform package is missing (installed with --omit=optional)
  try {
    const bare = path.join(tmp, 'omit-optional');
    fs.mkdirSync(bare);
    npm(['install', '--prefix', bare, ...offline, '--omit=optional', main]);
    const r = spawnSync(path.join(bare, 'node_modules', '.bin', exe), ['--version'], { encoding: 'utf8' });
    const good = r.status === 127 && r.stderr.includes(platformName) && r.stderr.includes('docs/INSTALL.md') && r.stderr.includes(`${process.platform} ${process.arch}`);
    expect('platform package missing: exit 127, names the package, the platform and docs/INSTALL.md', good, '', `exit ${r.status}: ${r.stderr}`);
    fs.writeFileSync(path.join(results, 'cli-missing-package.txt'), r.stderr);
  } catch (e) {
    fail('platform package missing', e.message);
  }

  // 7. a platform without a binary: process.platform and process.arch faked
  for (const [platformValue, archValue] of [['freebsd', 'x64'], ['linux', 'riscv64'], ['win32', 'arm64']]) {
    const wrapper = path.join(tmp, `fake-${platformValue}-${archValue}.cjs`);
    fs.writeFileSync(wrapper, [
      `Object.defineProperty(process, 'platform', { value: ${JSON.stringify(platformValue)} });`,
      `Object.defineProperty(process, 'arch', { value: ${JSON.stringify(archValue)} });`,
      `process.argv.splice(1, 1, ${JSON.stringify(launcher)});`,
      `require(${JSON.stringify(launcher)});`,
    ].join('\n'));
    const env = { ...process.env };
    delete env.SPRINGSHOT_BINARY;
    const r = spawnSync(process.execPath, [wrapper, '--version'], { encoding: 'utf8', env });
    const good = r.status === 127 && r.stderr.includes(`${platformValue} ${archValue}`) && r.stderr.includes('docs/INSTALL.md') && r.stdout === '';
    expect(`unsupported platform ${platformValue} ${archValue}: exit 127, names it and docs/INSTALL.md`, good, '', `exit ${r.status}: ${r.stderr}`);
    if (platformValue === 'freebsd') fs.writeFileSync(path.join(results, 'cli-unsupported-platform.txt'), r.stderr);
  }

  // 8. every supported platform maps to its package (checked through the "missing" message)
  for (const key of ['darwin arm64', 'darwin x64', 'linux arm64', 'linux x64', 'win32 x64']) {
    const [platformValue, archValue] = key.split(' ');
    if (platformValue === process.platform && archValue === process.arch) continue;
    const wrapper = path.join(tmp, `map-${platformValue}-${archValue}.cjs`);
    fs.writeFileSync(wrapper, [
      `Object.defineProperty(process, 'platform', { value: ${JSON.stringify(platformValue)} });`,
      `Object.defineProperty(process, 'arch', { value: ${JSON.stringify(archValue)} });`,
      `require(${JSON.stringify(launcher)});`,
    ].join('\n'));
    const r = spawnSync(process.execPath, [wrapper, '--version'], { encoding: 'utf8' });
    const want = platformValue === 'win32' ? `springshot-windows-${archValue}` : `springshot-${platformValue}-${archValue}`;
    expect(`${key} looks for ${want}`, r.status === 127 && r.stderr.includes(`"${want}"`) && r.stderr.includes(`npm install ${want}@${version}`), '', `exit ${r.status}: ${r.stderr}`);
  }
}

// -------------------------------------------------------------------- core

const nodeChecks = (load) => `
  const fs = require('node:fs');
  const path = require('node:path');
  const assert = require('node:assert/strict');
  (async () => {
    const springshot = await (${load});
    const s = await springshot();
    const examples = ${JSON.stringify(path.join(root, 'examples'))};
    const out = {};
    const size = (png) => { const b = Buffer.from(png.buffer, png.byteOffset, png.byteLength); return b.readUInt32BE(16) + 'x' + b.readUInt32BE(20); };

    // a scene object
    const scene = JSON.parse(fs.readFileSync(path.join(examples, 'home-classic.json'), 'utf8'));
    const png = s.renderPng(scene);
    assert.ok(png instanceof Uint8Array);
    assert.deepEqual([...png.subarray(0, 8)], [137, 80, 78, 71, 13, 10, 26, 10]);
    fs.writeFileSync(process.argv[2], png);
    out.png = size(png);
    out.bytes = png.length;

    // JSON text and the bytes of the file give the same picture
    const text = fs.readFileSync(path.join(examples, 'home-classic.json'), 'utf8');
    assert.ok(Buffer.from(s.renderPng(text)).equals(Buffer.from(png)), 'JSON string');
    assert.ok(Buffer.from(s.renderPng(fs.readFileSync(path.join(examples, 'home-classic.json')))).equals(Buffer.from(png)), 'JSON bytes');

    // scale, sizes, warnings
    const small = s.render(scene, { scale: 1 });
    out.scale1 = small.pixelWidth + 'x' + small.pixelHeight;
    assert.equal(size(s.renderPng(scene, { scale: 1 })), out.scale1);
    assert.ok(Array.isArray(small.warnings));
    const checked = s.check({ items: ['no-such-app-anywhere'] });
    out.warnings = checked.warnings.length;
    assert.ok(checked.warnings.length >= 1, 'an unknown app is a warning');
    assert.equal(checked.width, small.width);

    // assets: an example that uses files, as an object and as a Map
    const custom = fs.readFileSync(path.join(examples, 'home-custom.json'), 'utf8');
    const names = [];
    JSON.stringify(JSON.parse(custom), (k, v) => { if (typeof v === 'string' && fs.existsSync(path.join(examples, v)) && fs.statSync(path.join(examples, v)).isFile()) names.push(v); return v; });
    assert.ok(names.length >= 1, 'home-custom.json refers to files');
    const assets = Object.fromEntries(names.map((n) => [n, fs.readFileSync(path.join(examples, n))]));
    const without = s.check(custom).warnings.length;
    const withAssets = s.check(custom, { assets }).warnings.length;
    out.assets = names.length + ' file(s), warnings ' + without + ' -> ' + withAssets;
    assert.ok(without > withAssets, 'passing the assets removes the missing-file warnings');
    assert.equal(withAssets, 0);
    assert.equal(s.check(custom, { assets: new Map(Object.entries(assets)) }).warnings.length, 0);
    const a = s.renderPng(custom, { assets, scale: 1 });
    assert.ok(!Buffer.from(a).equals(Buffer.from(s.renderPng(custom, { scale: 1 }))), 'the assets change the picture');
    // parked assets
    for (const n of names) s.setAsset(n, assets[n]);
    assert.ok(Buffer.from(s.renderPng(custom, { scale: 1 })).equals(Buffer.from(a)), 'parked assets are used');
    assert.equal(s.removeAsset(names[0]), true);
    assert.equal(s.removeAsset(names[0]), false);
    s.clearAssets();
    assert.equal(s.check(custom).warnings.length, without);

    // svg
    const svg = s.renderSvg(scene);
    assert.ok(svg.startsWith('<svg') || svg.startsWith('<?xml'));
    assert.ok(svg.includes('<text'));
    assert.ok(!s.renderSvg(scene, { flattenText: true }).includes('<text'), 'flattenText removes <text>');
    out.svg = svg.length;

    // info, version, fonts
    const info = s.info();
    assert.equal(info.version, s.version);
    assert.equal(s.version, ${JSON.stringify(manifestOf('springshot-core')?.version ?? '')});
    assert.ok(info.devices.length > 0 && info.apps.length > 0 && info.wallpapers.length > 0 && info.widgetKinds.length > 0 && info.examples.length > 0);
    out.info = info.devices.length + ' devices, ' + info.apps.length + ' apps';
    s.clearFonts();

    // errors
    assert.throws(() => s.renderPng('{ "device": '), (e) => e instanceof Error && /line 1/.test(e.message));
    assert.throws(() => s.renderPng({ device: 'no-such-device' }), (e) => e instanceof Error && /no-such-device/.test(e.message));
    assert.throws(() => s.renderPng(42), TypeError);
    assert.throws(() => s.renderPng({}, { assets: { 'a.png': 1 } }), TypeError);
    assert.throws(() => s.renderPng({}, { scale: 99 }), /scale/);

    // one instance; methods can be destructured
    assert.equal(await springshot(), s);
    const { renderPng } = s;
    assert.equal(size(renderPng({}, { scale: 1 })), out.scale1);
    console.log(JSON.stringify(out));
  })().catch((e) => { console.error(e); process.exit(1); });
`;

function serve(directory) {
  const types = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json', '.css': 'text/css' };
  const requests = [];
  const server = http.createServer((req, res) => {
    const name = decodeURIComponent(new URL(req.url, 'http://x').pathname);
    const file = path.join(directory, name.endsWith('/') ? `${name}index.html` : name);
    requests.push(name);
    if (!file.startsWith(directory) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
      res.writeHead(404).end('not found');
      return;
    }
    res.writeHead(200, { 'content-type': types[path.extname(file)] || 'application/octet-stream' });
    fs.createReadStream(file).pipe(res);
  });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve({ server, requests, url: `http://127.0.0.1:${server.address().port}` })));
}

function findPlaywright() {
  const places = [path.join(root, 'x.js'), path.join(process.cwd(), 'x.js')];
  try {
    places.push(path.join(execFileSync('npm', ['root', '-g'], { encoding: 'utf8', env: npmEnv }).trim(), 'x.js'));
  } catch { /* no global root */ }
  for (const place of places) {
    try {
      return createRequire(place)('playwright');
    } catch { /* next */ }
  }
  try {
    return createRequire(import.meta.url)('playwright');
  } catch {
    return null;
  }
}

async function testCore() {
  console.log('springshot-core');
  const core = tarball('springshot-core');
  if (!core) {
    fail('tarball', `need springshot-core in ${tarballs}: run build-core.mjs, then pack-npm.sh`);
    return;
  }
  const project = path.join(tmp, 'core-project');
  fs.mkdirSync(project);
  fs.writeFileSync(path.join(project, 'package.json'), JSON.stringify({ name: 'core-project', private: true }));
  try {
    npm(['install', ...offline, '--ignore-scripts', core], { cwd: project });
    ok('install into a clean project');
  } catch (e) {
    fail('install into a clean project', e.message);
    return;
  }
  const installed = path.join(project, 'node_modules', 'springshot-core');
  const listed = fs.readdirSync(installed).sort();
  expect('the .wasm is a separate file, not inlined', listed.includes('springshot_core_bg.wasm') &&
    !/base64|data:application\/wasm/.test(fs.readFileSync(path.join(installed, 'springshot_core.js'), 'utf8')), listed.join(' '));

  // Node: import and require, run from the project so resolution is the user's
  const runs = [
    ['import("springshot-core") from CommonJS', 'test-import.cjs', `import('springshot-core').then((m) => { if (m.default !== m.springshot) throw new Error('default and named export differ'); return m.default; })`],
    ['require("springshot-core")', 'test-require.cjs', `Promise.resolve(require('springshot-core')).then((f) => { if (f.springshot !== f || f.default !== f) throw new Error('require() shape'); return f; })`],
  ];
  for (const [label, file, load] of runs) {
    const script = path.join(project, file);
    fs.writeFileSync(script, nodeChecks(load));
    const png = path.join(results, `core-${file.replace(/\.cjs$/, '')}.png`);
    fs.rmSync(png, { force: true });
    const r = spawnSync(process.execPath, [script, png], { cwd: project, encoding: 'utf8' });
    if (r.status !== 0) {
      fail(`Node: ${label}`, `${r.stdout}\n${r.stderr}`);
      continue;
    }
    const out = JSON.parse(r.stdout.trim().split('\n').pop());
    const size = pngSize(fs.readFileSync(png));
    expect(`Node: ${label}: PNG written, all methods`, size === '1206x2622' && out.png === '1206x2622',
      `${size}, ${out.bytes} bytes; scale 1: ${out.scale1}; ${out.info}; assets: ${out.assets}`, `PNG is ${size}`);
  }
  // A real ES module file with a static import, as in the README.
  {
    const script = path.join(project, 'readme.mjs');
    const png = path.join(results, 'core-esm-static-import.png');
    fs.writeFileSync(script, [
      'import { writeFileSync } from "node:fs";',
      'import springshot, { springshot as named } from "springshot-core";',
      'import * as raw from "springshot-core/raw";',
      'import { createRequire } from "node:module";',
      'const s = await springshot();',
      'if (named !== springshot) throw new Error("named export");',
      'if (typeof raw.render_png !== "function" || typeof raw.default !== "function") throw new Error("raw export");',
      'const viaRequire = await createRequire(import.meta.url)("springshot-core")();',
      'if (viaRequire !== s) throw new Error("import and require give two instances");',
      'createRequire(import.meta.url).resolve("springshot-core/springshot_core_bg.wasm");',
      'createRequire(import.meta.url)("springshot-core/package.json");',
      'writeFileSync(process.argv[2], s.renderPng({ wallpaper: "aurora", dock: ["phone", "safari", "mail", "music"] }));',
    ].join('\n'));
    const r = spawnSync(process.execPath, [script, png], { cwd: project, encoding: 'utf8' });
    const size = r.status === 0 ? pngSize(fs.readFileSync(png)) : '';
    expect('Node: static import in an .mjs file; import and require share one instance; subpath exports', r.status === 0 && size === '1206x2622', size, `${r.stdout}\n${r.stderr}`);
  }
  // The wasm option: bytes, a path, a file: URL, a compiled module.
  {
    const wasm = path.join(installed, 'springshot_core_bg.wasm');
    const sources = {
      bytes: `fs.readFileSync(${JSON.stringify(wasm)})`,
      path: JSON.stringify(wasm),
      'file: URL': `require('node:url').pathToFileURL(${JSON.stringify(wasm)})`,
      'WebAssembly.Module': `new WebAssembly.Module(fs.readFileSync(${JSON.stringify(wasm)}))`,
      promise: `fs.promises.readFile(${JSON.stringify(wasm)})`,
    };
    const bad = [];
    for (const [label, expression] of Object.entries(sources)) {
      const r = spawnSync(process.execPath, ['-e', `const fs = require('node:fs'); require('springshot-core')({ wasm: ${expression} }).then((s) => { if (s.renderPng({}, { scale: 1 })[0] !== 137) process.exit(1); })`], { cwd: project, encoding: 'utf8' });
      if (r.status !== 0) bad.push(`${label}: ${r.stderr}`);
    }
    const r = spawnSync(process.execPath, ['-e', `const f = require('springshot-core'); f({ wasm: '/nonexistent.wasm' }).then(() => process.exit(1), () => f()).then((s) => { if (s.renderPng({}, { scale: 1 })[0] !== 137) process.exit(1); })`], { cwd: project, encoding: 'utf8' });
    if (r.status !== 0) bad.push(`retry after a failed load: ${r.stderr}`);
    expect('Node: { wasm } as bytes, path, file: URL, WebAssembly.Module, promise; a failed load can be retried', bad.length === 0, '', bad.join('\n'));
  }
  // The package without its .wasm (what a bundler leaves): the error must say what to do.
  {
    const moved = path.join(tmp, 'moved', 'springshot-core');
    fs.mkdirSync(moved, { recursive: true });
    for (const name of listed) if (!name.endsWith('.wasm')) fs.copyFileSync(path.join(installed, name), path.join(moved, name));
    const wasm = path.join(installed, 'springshot_core_bg.wasm');
    const r = spawnSync(process.execPath, ['-e', `
      const f = require(${JSON.stringify(path.join(moved, 'node.cjs'))});
      f().then(() => process.exit(1), (e) => {
        if (!(e instanceof Error) || !e.message.includes('springshot_core_bg.wasm') || !e.message.includes('springshot({ wasm })') || !e.cause) { console.error(e); process.exit(2); }
        console.log(e.message.slice(0, 60));
        return f({ wasm: ${JSON.stringify(wasm)} });
      }).then((s) => { if (s.renderPng({}, { scale: 1 })[0] !== 137) process.exit(3); });`], { encoding: 'utf8' });
    expect('Node: without the .wasm next to it, the error names the file and { wasm }; { wasm } then works', r.status === 0, r.stdout.trim().slice(0, 60) + '...', `${r.stdout}\n${r.stderr}`);
  }

  if (flag('--types')) await testTypes(project);
  if (flag('--jest')) testJest(core);
  if (flag('--bundler')) testNodeBundle(core);
  if (!flag('--no-browser')) await testBrowser(project);
}

// require("springshot-core") inside Jest: Jest runs modules in a vm context,
// where import() does not work without a Node flag, so this only passes
// while the require entry is real CommonJS.
function testJest(core) {
  const app = path.join(tmp, 'jest-app');
  fs.mkdirSync(app);
  fs.writeFileSync(path.join(app, 'package.json'), JSON.stringify({ name: 'jest-app', private: true }));
  fs.writeFileSync(path.join(app, 'readme.test.js'), `
    const fs = require("node:fs");
    const { pathToFileURL } = require("node:url");
    const springshot = require("springshot-core");

    test("the README's CommonJS example", async () => {
      const s = await springshot();
      const png = s.renderPng({ dock: ["phone", "safari"] });
      expect([...png.subarray(0, 4)]).toEqual([137, 80, 78, 71]);
      expect(png).toBeInstanceOf(Uint8Array);
      expect(await springshot()).toBe(s);
    });

    test("scene and assets as Buffers, errors", async () => {
      const s = await springshot({ wasm: pathToFileURL(require.resolve("springshot-core/springshot_core_bg.wasm")) });
      const icon = Buffer.from('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="red"/></svg>');
      const scene = Buffer.from(JSON.stringify({ items: [{ app: "mine", label: "Mine", icon: "icon.svg" }] }));
      expect(s.check(scene).warnings.length).toBe(1);
      expect(s.check(scene, { assets: { "icon.svg": icon } }).warnings).toEqual([]);
      expect(s.check(scene, { assets: new Map([["icon.svg", icon]]) }).warnings).toEqual([]);
      expect(s.render(scene, { assets: { "icon.svg": icon }, scale: 1 }).pixelWidth).toBe(402);
      expect(() => s.renderPng({ device: "no-such-device" })).toThrow(/no-such-device/);
      expect(s.renderSvg({}).startsWith("<")).toBe(true);
    });
  `);
  try {
    npm(['install', '--no-audit', '--no-fund', '--loglevel=error', '--ignore-scripts', core, 'jest@29'], { cwd: app });
  } catch (e) {
    note(`Jest not tested: jest could not be installed (${e.message.split('\n').find((l) => /ERR|error/i.test(l)) || 'no network'})`);
    return;
  }
  const env = { ...process.env, CI: '1' };
  delete env.NODE_OPTIONS; // the point is that no --experimental-vm-modules is needed
  const r = spawnSync(process.execPath, [path.join(app, 'node_modules', 'jest', 'bin', 'jest.js')], { cwd: app, encoding: 'utf8', env });
  expect('Jest (default configuration): require("springshot-core") loads and renders', r.status === 0,
    (r.stderr.match(/Tests:.*/) || [''])[0].replace(/\s+/g, ' '), `${r.stdout}\n${r.stderr}`);
}

// A bundler that does not carry the .wasm along (esbuild; Rollup is the
// same): the bundle must fail with the message that names { wasm }, and work
// once the file is passed.
function testNodeBundle(core) {
  const app = path.join(tmp, 'esbuild-app');
  fs.mkdirSync(app);
  fs.writeFileSync(path.join(app, 'package.json'), JSON.stringify({ name: 'esbuild-app', private: true }));
  fs.writeFileSync(path.join(app, 'main.cjs'), `
    const springshot = require("springshot-core");
    const wasm = process.argv[2];
    springshot(wasm ? { wasm } : undefined).then(
      (s) => console.log("rendered " + s.renderPng({}, { scale: 1 }).length),
      (e) => { console.log(e.message); process.exit(7); });
  `);
  fs.writeFileSync(path.join(app, 'main.mjs'), `
    import springshot from "springshot-core";
    const wasm = process.argv[2];
    springshot(wasm ? { wasm } : undefined).then(
      (s) => console.log("rendered " + s.renderPng({}, { scale: 1 }).length),
      (e) => { console.log(e.message); process.exit(7); });
  `);
  try {
    npm(['install', '--no-audit', '--no-fund', '--loglevel=error', '--ignore-scripts', core, 'esbuild@0.25'], { cwd: app });
  } catch (e) {
    note(`esbuild not tested: it could not be installed (${e.message.split('\n').find((l) => /ERR|error/i.test(l)) || 'no network'})`);
    return;
  }
  const wasm = path.join(app, 'node_modules', 'springshot-core', 'springshot_core_bg.wasm');
  for (const [input, format, output] of [['main.cjs', 'cjs', 'out.cjs'], ['main.mjs', 'esm', 'out.mjs']]) {
    const out = path.join(app, 'dist', output);
    const build = spawnSync(path.join(app, 'node_modules', '.bin', 'esbuild'), [input, '--bundle', '--platform=node', `--format=${format}`, `--outfile=${out}`, '--log-level=error'], { cwd: app, encoding: 'utf8' });
    if (build.status !== 0) {
      fail(`esbuild --format=${format}: bundle`, `${build.stdout}\n${build.stderr}`);
      continue;
    }
    const bare = spawnSync(process.execPath, [out], { encoding: 'utf8' });
    const given = spawnSync(process.execPath, [out, wasm], { encoding: 'utf8' });
    expect(`esbuild --platform=node --format=${format}: alone, the error names { wasm }; with { wasm } it renders`,
      bare.status === 7 && /springshot\(\{ wasm \}\)/.test(bare.stdout) && given.status === 0 && /^rendered \d+/.test(given.stdout),
      bare.stdout.split('\n')[0].slice(0, 70) + '...', `alone (exit ${bare.status}): ${bare.stdout}${bare.stderr}\nwith { wasm } (exit ${given.status}): ${given.stdout}${given.stderr}`);
  }
}

async function testTypes(project) {
  try {
    npm(['install', '--no-audit', '--no-fund', '--loglevel=error', '--ignore-scripts', 'typescript@5', '@types/node@22'], { cwd: project });
  } catch (e) {
    note(`types not checked: typescript could not be installed (${e.message.split('\n').find((l) => /ERR|error/i.test(l)) || 'no network'})`);
    return;
  }
  const usage = (load) => `${load}
async function main(): Promise<number> {
  const s: Springshot = await springshot();
  const png: Uint8Array = s.renderPng({ dock: ["phone"] }, { assets: { "a.png": new Uint8Array(1) }, scale: 1 });
  const r = s.render('{}', { assets: new Map([["a.svg", "<svg/>"]]) });
  // The README's browser example: the PNG goes into a Blob as it is.
  const blobs: Blob[] = [new Blob([s.renderPng({})], { type: "image/png" }), new Blob([r.png]), new Blob([png as PngBytes])];
  const copy: PngBytes = new Uint8Array(png); void copy;
  const n: number = r.pixelWidth + r.warnings.length + s.check({}).width;
  const svg: string = s.renderSvg({}, { flattenText: true });
  const version: string = s.info().devices[0].id + s.version;
  s.registerFont(new ArrayBuffer(4)); s.setAsset("a", png); const b: boolean = s.removeAsset("a");
  // @ts-expect-error the scene is not a number
  s.renderPng(42);
  // @ts-expect-error unknown option
  s.renderSvg({}, { flatten: true });
  return n + svg.length + version.length + (b ? 1 : 0) + blobs.length;
}
main();
`;
  fs.writeFileSync(path.join(project, 'esm.mts'), usage('import springshot, { springshot as named, type Springshot, type InitOptions, type PngBytes } from "springshot-core";\nconst o: InitOptions = { wasm: new URL("file:///x.wasm") }; void o; void named;'));
  fs.writeFileSync(path.join(project, 'cjs.cts'), usage('import springshot = require("springshot-core");\ntype Springshot = springshot.Springshot;\ntype PngBytes = springshot.PngBytes;\nconst { springshot: named } = springshot; void named;'));
  fs.writeFileSync(path.join(project, 'raw.mts'), 'import init, { render_png } from "springshot-core/raw";\nexport const f: (s: string, a: any) => Uint8Array = render_png; void init;\n');
  const tsc = path.join(project, 'node_modules', '.bin', 'tsc');
  for (const [label, extra, files] of [
    ['node16 resolution (import and require)', ['--module', 'node16', '--moduleResolution', 'node16'], ['esm.mts', 'cjs.cts', 'raw.mts']],
    ['bundler resolution', ['--module', 'esnext', '--moduleResolution', 'bundler'], ['esm.mts', 'raw.mts']],
  ]) {
    const r = spawnSync(tsc, ['--noEmit', '--strict', '--target', 'es2022', '--lib', 'es2022,dom', '--types', 'node', ...extra, ...files], { cwd: project, encoding: 'utf8' });
    expect(`TypeScript: ${label}`, r.status === 0, '', `${r.stdout}\n${r.stderr}`);
  }
}

const pageScript = (specifier) => `
  import springshot from ${JSON.stringify(specifier)};
  // No top-level await: bundlers' default targets do not all allow it.
  async function main() {
    const t0 = performance.now();
    const s = await springshot();
    const loaded = performance.now() - t0;
    const t1 = performance.now();
    const png = s.renderPng({ wallpaper: "aurora", items: ["photos", "camera"], dock: ["phone", "safari", "mail", "music"] });
    const view = new DataView(png.buffer, png.byteOffset, png.byteLength);
    const result = { width: view.getUint32(16), height: view.getUint32(20), signature: [...png.subarray(0, 4)], bytes: png.length,
      version: s.version, loadMs: Math.round(loaded), renderMs: Math.round(performance.now() - t1), svg: s.renderSvg({}).length };
    if (typeof document !== "undefined") {
      const img = document.querySelector("img");
      img.src = URL.createObjectURL(new Blob([png], { type: "image/png" }));
      await img.decode();
      result.natural = img.naturalWidth + "x" + img.naturalHeight;
    }
    return result;
  }
  main().then(
    (result) => (typeof document !== "undefined" ? (window.result = result) : postMessage(result)),
    (error) => (typeof document !== "undefined" ? (window.failure = String(error)) : postMessage({ failure: String(error) })),
  );
`;

async function inChromium(playwright, url, label, shot) {
  const browser = await playwright.chromium.launch();
  try {
    const page = await browser.newPage();
    const errors = [];
    page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
    page.on('pageerror', (e) => errors.push(String(e)));
    await page.goto(url);
    await page.waitForFunction(() => window.result || window.failure, null, { timeout: 120000 });
    const result = await page.evaluate(() => window.result || { failure: window.failure });
    if (shot) await page.screenshot({ path: shot });
    const good = !result.failure && result.width === 1206 && result.height === 2622 && result.signature.join() === '137,80,78,71' && errors.length === 0;
    expect(label, good, `${result.width}x${result.height}, ${result.bytes} bytes, load ${result.loadMs} ms, render ${result.renderMs} ms${result.natural ? `, <img> ${result.natural}` : ''}`,
      `${JSON.stringify(result)} ${errors.join(' | ')}`);
    return result;
  } catch (e) {
    fail(label, e.message);
    return null;
  } finally {
    await browser.close();
  }
}

async function testBrowser(project) {
  const playwright = findPlaywright();
  if (!playwright) {
    note('browser not tested: the "playwright" package is not installed');
    return;
  }
  // The installed package, served as static files: no bundler.
  fs.writeFileSync(path.join(project, 'index.html'),
    `<!doctype html><meta charset="utf-8"><title>springshot-core</title><img width="201" alt="">\n<script type="module">${pageScript('./node_modules/springshot-core/browser.js')}</script>\n` +
    '<script>addEventListener("error", (e) => (window.failure = String(e.message))); addEventListener("unhandledrejection", (e) => (window.failure = String(e.reason)));</script>');
  fs.writeFileSync(path.join(project, 'worker.js'), pageScript('./node_modules/springshot-core/browser.js'));
  fs.writeFileSync(path.join(project, 'worker.html'),
    '<!doctype html><meta charset="utf-8"><script type="module">const w = new Worker("./worker.js", { type: "module" }); w.onmessage = (e) => (e.data.failure ? (window.failure = e.data.failure) : (window.result = e.data)); w.onerror = (e) => (window.failure = String(e.message));</script>');
  const { server, requests, url } = await serve(project);
  try {
    await inChromium(playwright, `${url}/index.html`, 'Chromium: page imports browser.js from a static server and renders', path.join(results, 'core-browser.png'));
    const wasmRequests = requests.filter((r) => r.endsWith('.wasm'));
    expect('Chromium: the .wasm is fetched as its own file', wasmRequests.length === 1 && wasmRequests[0] === '/node_modules/springshot-core/springshot_core_bg.wasm', wasmRequests.join(' '));
    await inChromium(playwright, `${url}/worker.html`, 'Chromium: module worker imports browser.js and renders');
  } finally {
    server.close();
  }

  if (flag('--bundler')) {
    const app = path.join(tmp, 'vite-app');
    fs.mkdirSync(path.join(app, 'src'), { recursive: true });
    fs.writeFileSync(path.join(app, 'package.json'), JSON.stringify({ name: 'vite-app', private: true, type: 'module' }));
    fs.writeFileSync(path.join(app, 'index.html'), '<!doctype html><meta charset="utf-8"><img width="201" alt=""><script type="module" src="/src/main.js"></script>' +
      '<script>addEventListener("error", (e) => (window.failure = String(e.message))); addEventListener("unhandledrejection", (e) => (window.failure = String(e.reason)));</script>');
    fs.writeFileSync(path.join(app, 'src', 'main.js'), pageScript('springshot-core'));
    try {
      npm(['install', '--no-audit', '--no-fund', '--loglevel=error', '--ignore-scripts', tarball('springshot-core'), 'vite@6'], { cwd: app });
    } catch (e) {
      note(`bundler not tested: vite could not be installed (${e.message.split('\n').find((l) => /ERR|error/i.test(l)) || 'no network'})`);
      return;
    }
    const build = spawnSync(path.join(app, 'node_modules', '.bin', 'vite'), ['build', '--base', './'], { cwd: app, encoding: 'utf8' });
    if (build.status !== 0) {
      fail('Vite: build with no configuration', `${build.stdout}\n${build.stderr}`);
      return;
    }
    const assets = fs.readdirSync(path.join(app, 'dist', 'assets'));
    expect('Vite: build with no configuration emits the .wasm as an asset', assets.some((f) => /^springshot_core_bg-.*\.wasm$/.test(f)), assets.join(' '));
    const dist = await serve(path.join(app, 'dist'));
    try {
      await inChromium(playwright, `${dist.url}/index.html`, 'Vite: the built page renders in Chromium');
    } finally {
      dist.server.close();
    }
  }
}

// -------------------------------------------------------------------- main

try {
  if (only === 'all' || only === 'cli') await testCli();
  if (only === 'all' || only === 'core') await testCore();
} finally {
  if (flag('--keep')) console.log(`temporary files kept in ${tmp}`);
  else fs.rmSync(tmp, { recursive: true, force: true });
}
console.log(`\n${passed} passed, ${failures.length} failed${failures.length ? `:\n  ${failures.join('\n  ')}` : ''}`);
process.exit(failures.length ? 1 : 0);
