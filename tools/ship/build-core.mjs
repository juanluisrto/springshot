#!/usr/bin/env node
// Builds the npm package "springshot-core" (the engine as WebAssembly, for
// Node and browsers) into out/npm/springshot-core/.
//
//   tools/ship/build-core.mjs [--version X.Y.Z] [--out out/npm] [--wasm <file>] [--no-opt] [--allow-local-paths]
//
//   --version X.Y.Z   default: the workspace version in Cargo.toml
//   --out <dir>       default: out/npm
//   --wasm <file>     use this cargo-built springshot_wasm.wasm instead of building
//   --no-opt          do not run wasm-opt (without the flag, a missing wasm-opt is an error)
//   --allow-local-paths   do not fail when the .wasm contains a path of this
//                     machine (for a build that will not be published)
//
// Steps: cargo rustc -p springshot-wasm --lib --crate-type cdylib (wasm32-unknown-unknown, release, with
// WebAssembly SIMD unless SPRINGSHOT_WASM_SIMD=0, as tools/build-wasm.sh does,
// and with the cargo home and the repository path remapped so that no local
// path ends up in the file), wasm-bindgen --target web, wasm-opt -O3
// (binaryen), then the hand-written files of npm/springshot-core
// (the typed wrapper, the entry points, the README) with the version stamped.
// Derived files: index.d.cts from index.d.ts, and the CommonJS twins api.cjs
// and springshot_core.cjs from api.js and springshot_core.js. The result is
// loaded once in Node, through import and through require, as a check.
//
// CARGO_TARGET_DIR is honoured. SITE_URL (no trailing slash; the variable
// tools/build-site-data.sh uses) moves the site links in the package from
// https://www.juanluis.me/springshot to another host. Needs
// wasm-bindgen-cli at exactly the version of the crate's wasm-bindgen
// dependency. Nothing is published. See docs/NPM.md.

import { execFileSync, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import zlib from 'node:zlib';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const src = path.join(root, 'npm', 'springshot-core');

function die(message) {
  console.error(`build-core: ${message}`);
  process.exit(1);
}

function parseArgs(argv) {
  const args = { opt: true };
  const value = (i, flag) => {
    if (i + 1 >= argv.length) die(`${flag} needs a value`);
    return argv[i + 1];
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    switch (a) {
      case '--version': args.version = value(i++, a); break;
      case '--out': args.out = value(i++, a); break;
      case '--wasm': args.wasm = value(i++, a); break;
      case '--no-opt': args.opt = false; break;
      case '--allow-local-paths': args.allowLocalPaths = true; break;
      case '-h':
      case '--help':
        console.log(fs.readFileSync(fileURLToPath(import.meta.url), 'utf8').split('\n').slice(1, 28).map((l) => l.replace(/^\/\/ ?/, '')).join('\n'));
        process.exit(0);
        break;
      default: die(`unknown argument "${a}" (see --help)`);
    }
  }
  return args;
}

function workspace() {
  const text = fs.readFileSync(path.join(root, 'Cargo.toml'), 'utf8');
  const out = {};
  let inside = false;
  for (const line of text.split('\n')) {
    if (/^\s*\[/.test(line)) inside = /^\s*\[workspace\.package\]\s*$/.test(line);
    else if (inside) {
      const m = /^\s*([A-Za-z_-]+)\s*=\s*"([^"]*)"/.exec(line);
      if (m) out[m[1]] = m[2];
    }
  }
  return out;
}

function onPath(command) {
  const r = spawnSync(command, ['--version'], { encoding: 'utf8' });
  return r.status === 0 ? r.stdout.trim() : null;
}

function run(command, argv, options = {}) {
  const r = spawnSync(command, argv, { stdio: 'inherit', cwd: root, ...options });
  if (r.error) die(`${command}: ${r.error.message}`);
  if (r.status !== 0) die(`${command} ${argv[0] ?? ''} failed with exit code ${r.status}`);
}

/**
 * index.d.cts from index.d.ts: the declarations above "// @entry" go into a
 * namespace merged with the function, which is what `export =` needs for
 * `const springshot = require("springshot-core")`.
 */
function commonJsTypes(esm) {
  const marker = '\n// @entry\n';
  const at = esm.indexOf(marker);
  if (at < 0) die('npm/springshot-core/index.d.ts has no "// @entry" line');
  const head = esm.slice(0, at);
  const tail = esm.slice(at + marker.length);
  const firstExport = head.search(/^(\/\*\*|export )/m);
  const declarations = head.slice(firstExport).trimEnd();
  const stray = declarations.split('\n').filter((l) => /^\S/.test(l) && !/^(export (interface|type) |\/\*\*| \*|}|\/\/)/.test(l));
  if (stray.length) die(`index.d.ts: only "export interface" and "export type" may come before "// @entry"; found: ${stray[0]}`);
  const doc = /\/\*\*[\s\S]*?\*\/\n(?=export function springshot\()/.exec(tail);
  const signature = /^export function springshot\((.*)\): Promise<Springshot>;$/m.exec(tail);
  if (!signature || signature[1] !== 'options?: InitOptions') die('index.d.ts: unexpected signature of springshot()');
  const indented = declarations.split('\n').map((l) => (l ? `  ${l}` : l)).join('\n');
  return [
    '// Generated from index.d.ts by tools/ship/build-core.mjs. Do not edit.',
    '// The types of require("springshot-core").',
    '',
    `${doc ? doc[0] : ''}declare function springshot(options?: springshot.InitOptions): Promise<springshot.Springshot>;`,
    '',
    'declare namespace springshot {',
    indented,
    '',
    '  /** The same function, for `const { springshot } = require("springshot-core")`. */',
    '  export const springshot: (options?: InitOptions) => Promise<Springshot>;',
    '}',
    '',
    'export = springshot;',
    '',
  ].join('\n');
}

/**
 * An ES module as CommonJS, for the two files Node loads: api.js (ours) and
 * springshot_core.js (wasm-bindgen's). It knows only the statements those
 * two use and stops the build at anything else, so a new wasm-bindgen that
 * writes its module differently cannot slip through.
 */
function commonJs(source, name) {
  const exported = []; // [exported name, local name]
  const lines = source.split('\n').map((line) => {
    let m;
    if ((m = /^import (\w+), \* as (\w+) from '\.\/([\w.-]+)\.js';$/.exec(line))) {
      return `const ${m[2]} = require('./${m[3]}.cjs'); const ${m[1]} = ${m[2]}.default;`;
    }
    if ((m = /^export ((?:async )?function )(\w+)\(/.exec(line))) {
      exported.push([m[2], m[2]]);
      return line.slice('export '.length);
    }
    if ((m = /^export \{([^}]*)\};$/.exec(line))) {
      for (const part of m[1].split(',')) {
        const names = /^\s*(\w+)(?:\s+as\s+(\w+))?\s*$/.exec(part);
        if (!names) die(`${name}: cannot convert "${line}" to CommonJS`);
        exported.push([names[2] || names[1], names[1]]);
      }
      return '';
    }
    return line;
  });
  const body = lines.join('\n').replaceAll('import.meta.url', "require('node:url').pathToFileURL(__filename).href");
  const left = /^\s*(?:import|export)\b.*$|^.*\bimport\s*[.(].*$/m.exec(body);
  if (left) die(`${name}: cannot convert this line to CommonJS (see commonJs() in tools/ship/build-core.mjs): ${left[0].trim()}`);
  if (!exported.length) die(`${name}: no export found`);
  return [
    "'use strict';",
    `// Generated from ${name} by tools/ship/build-core.mjs: the same code as CommonJS. Do not edit.`,
    '',
    body.trimEnd(),
    '',
    ...exported.map(([as, local]) => `exports.${as} = ${local};`),
    '',
  ].join('\n');
}

/** The cargo home: where the sources of the dependencies are, and so the path rustc bakes into panic messages. */
function cargoHome() {
  return path.resolve(process.env.CARGO_HOME || path.join(os.homedir(), '.cargo'));
}

/**
 * The environment for cargo: SIMD, and no path of this machine in the
 * output. rustc writes the source path of every dependency into the panic
 * messages; unmapped, the published file would carry the home directory
 * (and so the account name) of whoever built it.
 */
function cargoEnv(simd) {
  const flags = [];
  if (simd) flags.push('-C', 'target-feature=+simd128');
  flags.push(`--remap-path-prefix=${root}=.`, `--remap-path-prefix=${cargoHome()}=/cargo`);
  const env = { ...process.env };
  // The profile's strip = true would also drop the target_features section,
  // which wasm-bindgen reads (and warns about when it is missing); it removes
  // the name section itself. tools/build-wasm.sh sets the same.
  if (env.CARGO_PROFILE_RELEASE_STRIP === undefined) env.CARGO_PROFILE_RELEASE_STRIP = 'debuginfo';
  const key = 'CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS';
  const words = (text) => (text || '').split(/\s+/).filter(Boolean);
  if (env.CARGO_ENCODED_RUSTFLAGS !== undefined) {
    env.CARGO_ENCODED_RUSTFLAGS = [...env.CARGO_ENCODED_RUSTFLAGS.split('\x1f').filter(Boolean), ...flags].join('\x1f');
  } else if (env.RUSTFLAGS !== undefined || flags.some((f) => /\s/.test(f))) {
    // With RUSTFLAGS set, cargo ignores the target's own flags; and a path
    // with a space in it can only be passed in the encoded form.
    env.CARGO_ENCODED_RUSTFLAGS = [...words(env.RUSTFLAGS !== undefined ? env.RUSTFLAGS : env[key]), ...flags].join('\x1f');
  } else {
    env[key] = [...words(env[key]), ...flags].join(' ');
  }
  return env;
}

/** Paths of this machine found in the file, each with the text around it. */
function localPaths(file) {
  const data = fs.readFileSync(file);
  let account = null;
  try {
    account = os.userInfo().homedir; // the real one, whatever HOME says
  } catch { /* no such entry */ }
  const candidates = [os.homedir(), account, cargoHome(), root, process.env.RUSTUP_HOME, process.env.CARGO_TARGET_DIR]
    .filter(Boolean).map((p) => path.resolve(p)).filter((p) => p.length > 3);
  const found = [];
  for (const prefix of new Set(candidates)) {
    const needle = Buffer.from(prefix + path.sep);
    const at = data.indexOf(needle);
    if (at < 0) continue;
    let end = at;
    while (end < data.length && end - at < 120 && data[end] >= 0x20 && data[end] < 0x7f) end++;
    let count = 0;
    for (let i = at; i >= 0; i = data.indexOf(needle, i + 1)) count++;
    found.push(`${count} x ${prefix}${path.sep}  (first: ${data.toString('latin1', at, end)})`);
  }
  return found;
}

// ------------------------------------------------------------------- main

const args = parseArgs(process.argv.slice(2));
const ws = workspace();
const version = args.version || ws.version;
if (!version) die('no --version and no version under [workspace.package] in Cargo.toml');
if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) die(`"${version}" is not a version like 1.2.3 or 1.2.3-rc.1`);

const crateManifest = fs.readFileSync(path.join(root, 'crates', 'springshot-wasm', 'Cargo.toml'), 'utf8');
const pinned = /^wasm-bindgen\s*=\s*"=([^"]+)"/m.exec(crateManifest);
if (!pinned) die('crates/springshot-wasm/Cargo.toml does not pin wasm-bindgen with "=x.y.z"');
const have = onPath('wasm-bindgen');
if (!have) die(`wasm-bindgen not found. Install it with:\n  cargo install wasm-bindgen-cli --version ${pinned[1]} --locked`);
if (have.split(/\s+/)[1] !== pinned[1]) die(`wasm-bindgen ${have.split(/\s+/)[1]} found, ${pinned[1]} needed (it must match the crate).`);

let wasm = args.wasm ? path.resolve(args.wasm) : null;
if (!wasm) {
  const simd = process.env.SPRINGSHOT_WASM_SIMD !== '0';
  console.log(`==> cargo rustc --crate-type cdylib (wasm32-unknown-unknown, release, ${simd ? 'simd128' : 'no SIMD'}, local paths remapped)`);
  // `cargo rustc --crate-type cdylib`, as tools/build-wasm.sh does and for the
  // same reason: with the crate's rlib built too, cargo skips link-time optimisation.
  run('cargo', ['rustc', '-p', 'springshot-wasm', '--lib', '--crate-type', 'cdylib', '--target', 'wasm32-unknown-unknown', '--release'], { env: cargoEnv(simd) });
  const targetDir = path.resolve(root, process.env.CARGO_TARGET_DIR || 'target');
  wasm = path.join(targetDir, 'wasm32-unknown-unknown', 'release', 'springshot_wasm.wasm');
}
if (!fs.existsSync(wasm)) die(`${wasm}: no such file`);

const out = path.resolve(args.out || path.join(root, 'out', 'npm'));
const dir = path.join(out, 'springshot-core');
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(dir, { recursive: true });

console.log('==> wasm-bindgen --target web');
run('wasm-bindgen', ['--target', 'web', '--out-name', 'springshot_core', '--remove-name-section', '--remove-producers-section', '--out-dir', dir, wasm]);
fs.rmSync(path.join(dir, 'springshot_core_bg.wasm.d.ts'), { force: true });
const module = path.join(dir, 'springshot_core_bg.wasm');

if (args.opt && onPath('wasm-opt')) {
  console.log('==> wasm-opt -O3');
  run('wasm-opt', ['-O3', '--enable-simd', '--enable-bulk-memory', '--enable-nontrapping-float-to-int', '--enable-sign-ext',
    '--enable-mutable-globals', '-o', `${module}.opt`, module]);
  fs.renameSync(`${module}.opt`, module);
} else if (args.opt) {
  // What is published is what was tested: a module that skipped wasm-opt is
  // larger and is not the one the playground and the tests ran.
  die('wasm-opt (binaryen) is not on PATH. A package for publishing needs it; pass --no-opt to build without it.');
} else {
  console.log('==> wasm-opt skipped (--no-opt)');
}

// What is published cannot be taken back: no path of this machine may be in it.
const leaked = localPaths(module);
if (leaked.length) {
  const text = `the .wasm contains paths of this machine:\n  ${leaked.join('\n  ')}\n` +
    'They would be published with it. Build without --wasm (the build remaps them), and without a RUSTFLAGS\n' +
    'configuration that drops --remap-path-prefix.';
  if (!args.allowLocalPaths) die(`${text}\n--allow-local-paths builds the package anyway: do not publish that one.`);
  console.warn(`build-core: warning: ${text}`);
}

console.log('==> package files');
// The site links are written for DEFAULT_SITE in the sources; SITE_URL moves them.
const DEFAULT_SITE = 'https://www.juanluis.me/springshot';
const site = (process.env.SITE_URL || DEFAULT_SITE).replace(/\/+$/, '');
if (!/^https:\/\/[^\s"'<>()]+$/.test(site)) die(`SITE_URL="${site}" is not an https URL`);
const source = (name) => fs.readFileSync(path.join(src, name), 'utf8').replaceAll(DEFAULT_SITE, site);

const manifest = JSON.parse(source('package.json'));
manifest.version = version;
if (ws.license) manifest.license = ws.license;
fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify(manifest, null, 2) + '\n');
for (const name of ['api.js', 'browser.js', 'node.js', 'node.cjs', 'index.d.ts']) {
  fs.writeFileSync(path.join(dir, name), source(name));
}
// The README names the version (in its CDN URL) and the size of the .wasm:
// always those of what is being built.
const bytes = fs.statSync(module).size;
const gzip = zlib.gzipSync(fs.readFileSync(module), { level: 9 }).length;
const megabytes = (n) => (n / 1e6).toFixed(1);
const sizes = /about [\d.]+ MB, [\d.]+ MB gzipped/;
let readme = source('README.md');
if (!sizes.test(readme) || !/\bspringshot-core@\d/.test(readme)) {
  die('npm/springshot-core/README.md: expected "about N MB, N MB gzipped" and a "springshot-core@x.y.z" URL to stamp');
}
readme = readme.replace(sizes, `about ${megabytes(bytes)} MB, ${megabytes(gzip)} MB gzipped`)
  .replace(/\bspringshot-core@\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?/g, `springshot-core@${version}`);
fs.writeFileSync(path.join(dir, 'README.md'), readme);
fs.writeFileSync(path.join(dir, 'index.d.cts'), commonJsTypes(source('index.d.ts')));
fs.writeFileSync(path.join(dir, 'api.cjs'), commonJs(source('api.js'), 'api.js'));
fs.writeFileSync(path.join(dir, 'springshot_core.cjs'), commonJs(fs.readFileSync(path.join(dir, 'springshot_core.js'), 'utf8'), 'springshot_core.js'));
for (const name of ['LICENSE', 'NOTICE', 'THIRD-PARTY-LICENSES.txt']) fs.copyFileSync(path.join(root, name), path.join(dir, name));

const missing = manifest.files.filter((f) => !fs.existsSync(path.join(dir, f)));
if (missing.length) die(`listed in "files" but not built: ${missing.join(', ')}`);

// Load what was built, the way a user's `import` and `require` do, and render once.
console.log('==> check: load the package in Node (import and require)');
const check = `
  import { createRequire } from 'node:module';
  const { springshot } = await import(${JSON.stringify(pathToFileURL(path.join(dir, 'node.js')).href)});
  const required = createRequire(import.meta.url)(${JSON.stringify(path.join(dir, 'node.cjs'))});
  const s = await springshot();
  if (await required() !== s) throw new Error('import and require give two instances');
  const r = s.render({}, { scale: 1 });
  if (r.png[0] !== 0x89 || r.png[1] !== 0x50) throw new Error('render did not return a PNG');
  console.log(JSON.stringify({ version: s.version, width: r.pixelWidth, height: r.pixelHeight }));
`;
let checked;
try {
  checked = JSON.parse(execFileSync(process.execPath, ['--input-type=module', '-e', check], { encoding: 'utf8', cwd: dir }));
} catch (e) {
  die(`the built package does not load: ${e.message}`);
}
if (checked.version !== version) {
  die(`the module reports version ${checked.version}, the package is ${version}. Build from the matching source, or pass --version.`);
}

console.log(`==> ${path.relative(process.cwd(), dir)}: springshot-core@${version}, engine ${checked.version},` +
  ` wasm ${bytes} bytes (${(bytes / 1048576).toFixed(2)} MiB), gzip ${gzip} bytes (${(gzip / 1048576).toFixed(2)} MiB)`);
console.log('Next: tools/ship/pack-npm.sh, then tools/ship/publish-npm.sh (a dry run unless --yes). See docs/NPM.md.');
