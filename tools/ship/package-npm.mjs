#!/usr/bin/env node
// Writes the npm packages of the springshot CLI into out/npm/.
//
//   tools/ship/package-npm.mjs --archives <dir> [--version X.Y.Z] [--out out/npm] [--allow-missing]
//   tools/ship/package-npm.mjs --binary <path> --target <rust-target> [--version X.Y.Z] [--out out/npm]
//
//   --archives <dir>   the release archives made by .github/workflows/release.yml:
//                      springshot-<version>-<rust-target>.tar.gz (.zip on Windows),
//                      with the binary at the top level or one folder down. A
//                      <archive>.sha256 or a SHA256SUMS file next to them is checked.
//   --binary <path>    one local binary, with --target <rust-target>
//   --version X.Y.Z    default: the workspace version in Cargo.toml
//   --out <dir>        default: out/npm
//   --allow-missing    with --archives: do not fail when a platform has no archive
//
// Output, one directory per package:
//   out/npm/springshot-<platform>-<arch>/   package.json (os, cpu, libc), bin/springshot[.exe],
//                                           README.md, LICENSE, NOTICE, THIRD-PARTY-LICENSES.txt
//   out/npm/springshot/                     a copy of npm/springshot with the version and
//                                           the optionalDependencies stamped
//
// SITE_URL (no trailing slash; the variable tools/build-site-data.sh uses)
// moves the site links in the packages from
// https://www.juanluis.me/springshot to another host.
//
// Nothing is published and nothing is fetched. No dependencies: the tar and
// zip readers below are enough for the release archives. Run it on Linux or
// macOS: the executable bit of the binary must survive into the tarball.
// See docs/NPM.md.

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import { homedir, userInfo } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import zlib from 'node:zlib';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

// rust target -> npm platform. Both Linux C libraries map to one package:
// whether it carries a "libc" field is read from the binary itself.
const TARGETS = {
  'aarch64-apple-darwin': { os: 'darwin', cpu: 'arm64', label: 'macOS on Apple Silicon' },
  'x86_64-apple-darwin': { os: 'darwin', cpu: 'x64', label: 'macOS on Intel' },
  'x86_64-unknown-linux-musl': { os: 'linux', cpu: 'x64', label: 'Linux x64' },
  'x86_64-unknown-linux-gnu': { os: 'linux', cpu: 'x64', label: 'Linux x64' },
  'aarch64-unknown-linux-musl': { os: 'linux', cpu: 'arm64', label: 'Linux arm64' },
  'aarch64-unknown-linux-gnu': { os: 'linux', cpu: 'arm64', label: 'Linux arm64' },
  // The registry refuses the name "springshot-win32-x64" (its spam filter), so
  // the Windows package is named "windows"; its "os" field is still win32.
  'x86_64-pc-windows-msvc': { os: 'win32', cpu: 'x64', label: 'Windows x64', name: 'springshot-windows-x64' },
};
const PACKAGES = [
  'springshot-darwin-arm64',
  'springshot-darwin-x64',
  'springshot-linux-arm64',
  'springshot-linux-x64',
  'springshot-windows-x64',
];

const DEFAULT_SITE = 'https://www.juanluis.me/springshot';

const packageName = (target) => TARGETS[target].name || `springshot-${TARGETS[target].os}-${TARGETS[target].cpu}`;
const exeName = (target) => (TARGETS[target].os === 'win32' ? 'springshot.exe' : 'springshot');

function die(message) {
  console.error(`package-npm: ${message}`);
  process.exit(1);
}

function parseArgs(argv) {
  const args = { allowMissing: false };
  const value = (i, flag) => {
    if (i + 1 >= argv.length) die(`${flag} needs a value`);
    return argv[i + 1];
  };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    switch (a) {
      case '--version': args.version = value(i++, a); break;
      case '--archives': args.archives = value(i++, a); break;
      case '--binary': args.binary = value(i++, a); break;
      case '--target': args.target = value(i++, a); break;
      case '--out': args.out = value(i++, a); break;
      case '--allow-missing': args.allowMissing = true; break;
      case '-h':
      case '--help':
        console.log(fs.readFileSync(fileURLToPath(import.meta.url), 'utf8').split('\n').slice(1, 29).map((l) => l.replace(/^\/\/ ?/, '')).join('\n'));
        process.exit(0);
        break;
      default: die(`unknown argument "${a}" (see --help)`);
    }
  }
  if (!!args.archives === !!args.binary) die('give either --archives <dir> or --binary <path> --target <rust-target>');
  if (args.binary && !args.target) die('--binary needs --target <rust-target>');
  if (args.target && !args.binary) die('--target goes with --binary');
  if (args.target && !TARGETS[args.target]) die(`unknown target "${args.target}". Known: ${Object.keys(TARGETS).join(', ')}`);
  return args;
}

/** version, license and repository from [workspace.package] in Cargo.toml. */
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

// ---------------------------------------------------------------- archives

/** The files of a .tar.gz as [{ name, data }] (regular files only). */
function readTarGz(buffer) {
  const tar = zlib.gunzipSync(buffer);
  const text = (from, to) => {
    let end = from;
    while (end < to && tar[end] !== 0) end++;
    return tar.toString('utf8', from, end);
  };
  const files = [];
  let longName = null;
  for (let at = 0; at + 512 <= tar.length;) {
    if (tar[at] === 0) break; // the end-of-archive blocks
    const size = parseInt(text(at + 124, at + 136).trim() || '0', 8);
    const type = String.fromCharCode(tar[at + 156] || 48);
    const prefix = text(at + 345, at + 500);
    let name = text(at, at + 100);
    if (prefix) name = `${prefix}/${name}`;
    const data = tar.subarray(at + 512, at + 512 + size);
    at += 512 + Math.ceil(size / 512) * 512;
    if (type === 'L') { // GNU long name: applies to the next entry
      longName = data.toString('utf8').replace(/\0+$/, '');
      continue;
    }
    if (type === 'x') { // pax header: "<len> path=<name>\n" applies to the next entry
      const m = /(?:^|\n)\d+ path=([^\n]*)\n/.exec(data.toString('utf8'));
      if (m) longName = m[1];
      continue;
    }
    if (type === 'g') continue; // pax global header
    if (longName) name = longName;
    longName = null;
    if (type === '0') files.push({ name, data });
  }
  return files;
}

/** The files of a .zip as [{ name, data }] (stored or deflated, no zip64). */
function readZip(buffer) {
  let eocd = -1;
  for (let i = buffer.length - 22; i >= Math.max(0, buffer.length - 22 - 65535); i--) {
    if (buffer.readUInt32LE(i) === 0x06054b50) { eocd = i; break; }
  }
  if (eocd < 0) throw new Error('not a zip file (no end-of-central-directory record)');
  const count = buffer.readUInt16LE(eocd + 10);
  let at = buffer.readUInt32LE(eocd + 16);
  const files = [];
  for (let n = 0; n < count; n++) {
    if (buffer.readUInt32LE(at) !== 0x02014b50) throw new Error('bad zip central directory');
    const method = buffer.readUInt16LE(at + 10);
    const packed = buffer.readUInt32LE(at + 20);
    const size = buffer.readUInt32LE(at + 24);
    const nameLength = buffer.readUInt16LE(at + 28);
    const extraLength = buffer.readUInt16LE(at + 30);
    const commentLength = buffer.readUInt16LE(at + 32);
    const local = buffer.readUInt32LE(at + 42);
    const name = buffer.toString('utf8', at + 46, at + 46 + nameLength).replace(/\\/g, '/');
    at += 46 + nameLength + extraLength + commentLength;
    if (name.endsWith('/')) continue;
    if (packed === 0xffffffff || size === 0xffffffff || local === 0xffffffff) throw new Error('zip64 archives are not supported');
    if (buffer.readUInt32LE(local) !== 0x04034b50) throw new Error('bad zip local header');
    const start = local + 30 + buffer.readUInt16LE(local + 26) + buffer.readUInt16LE(local + 28);
    const raw = buffer.subarray(start, start + packed);
    let data;
    if (method === 0) data = raw;
    else if (method === 8) data = zlib.inflateRawSync(raw);
    else throw new Error(`zip entry "${name}" uses compression method ${method}; only stored and deflate are supported`);
    if (data.length !== size) throw new Error(`zip entry "${name}" is ${data.length} bytes, its header says ${size}`);
    files.push({ name, data });
  }
  return files;
}

/** The binary inside an archive: at the top level or one folder down. */
function binaryFromArchive(file, target) {
  const buffer = fs.readFileSync(file);
  const files = file.endsWith('.zip') ? readZip(buffer) : readTarGz(buffer);
  const exe = exeName(target);
  const found = files.filter((f) => {
    const parts = f.name.replace(/^\.\//, '').split('/');
    return parts.length <= 2 && parts[parts.length - 1] === exe;
  });
  if (found.length !== 1) {
    die(`${path.basename(file)}: expected one "${exe}" at the top level or one folder down, found ${found.length}` +
      ` (the archive has: ${files.map((f) => f.name).slice(0, 8).join(', ')})`);
  }
  return found[0].data;
}

const sha256 = (data) => createHash('sha256').update(data).digest('hex');

/** Checks <archive>.sha256 and SHA256SUMS when they are there. Returns what was checked. */
function verifyChecksum(file) {
  const base = path.basename(file);
  const actual = sha256(fs.readFileSync(file));
  const checked = [];
  for (const sums of [`${file}.sha256`, path.join(path.dirname(file), 'SHA256SUMS')]) {
    if (!fs.existsSync(sums)) continue;
    for (const line of fs.readFileSync(sums, 'utf8').split('\n')) {
      const m = /^([0-9a-fA-F]{64})\s+\*?(.+?)\s*$/.exec(line);
      if (!m || path.basename(m[2]) !== base) continue;
      if (m[1].toLowerCase() !== actual) die(`${base}: SHA-256 is ${actual}, ${path.basename(sums)} says ${m[1].toLowerCase()}`);
      checked.push(path.basename(sums));
    }
  }
  return checked;
}

// ------------------------------------------------------------- the binary

/**
 * What the executable is, read from its header:
 * { format: 'elf' | 'macho' | 'pe', cpu: 'x64' | 'arm64' | <other>, interpreter?: string | null }.
 * `interpreter` (ELF only) is the dynamic loader, null for a static binary.
 */
function inspect(data) {
  if (data.length >= 64 && data.readUInt32BE(0) === 0x7f454c46) {
    if (data[4] !== 2 || data[5] !== 1) return { format: 'elf', cpu: 'not 64-bit little-endian' };
    const machine = data.readUInt16LE(18);
    const cpu = machine === 62 ? 'x64' : machine === 183 ? 'arm64' : `machine ${machine}`;
    const phoff = Number(data.readBigUInt64LE(0x20));
    const phentsize = data.readUInt16LE(0x36);
    const phnum = data.readUInt16LE(0x38);
    let interpreter = null;
    for (let i = 0; i < phnum; i++) {
      const p = phoff + i * phentsize;
      if (p + 56 > data.length) break;
      if (data.readUInt32LE(p) === 3) { // PT_INTERP
        const offset = Number(data.readBigUInt64LE(p + 8));
        const size = Number(data.readBigUInt64LE(p + 32));
        interpreter = data.toString('utf8', offset, offset + size).replace(/\0+$/, '');
      }
    }
    return { format: 'elf', cpu, interpreter };
  }
  if (data.length >= 8 && data.readUInt32LE(0) === 0xfeedfacf) {
    const type = data.readUInt32LE(4);
    return { format: 'macho', cpu: type === 0x01000007 ? 'x64' : type === 0x0100000c ? 'arm64' : `cputype 0x${type.toString(16)}` };
  }
  if (data.length >= 8 && data.readUInt32BE(0) === 0xcafebabe) return { format: 'macho', cpu: 'universal (fat)' };
  if (data.length >= 0x40 && data[0] === 0x4d && data[1] === 0x5a) {
    const pe = data.readUInt32LE(0x3c);
    if (pe + 6 <= data.length && data.readUInt32LE(pe) === 0x00004550) {
      const machine = data.readUInt16LE(pe + 4);
      return { format: 'pe', cpu: machine === 0x8664 ? 'x64' : machine === 0xaa64 ? 'arm64' : `machine 0x${machine.toString(16)}` };
    }
  }
  return { format: 'unknown', cpu: 'unknown' };
}

/**
 * Checks that the binary is what the target says and returns the "libc"
 * field of its package: undefined for a static Linux binary (musl targets:
 * it runs on every distribution) and for the other systems, ["glibc"] or
 * ["musl"] for a binary that needs that C library's loader.
 */
function libcField(data, target, where) {
  const { os, cpu } = TARGETS[target];
  const want = { linux: 'elf', darwin: 'macho', win32: 'pe' }[os];
  const info = inspect(data);
  if (info.format !== want || info.cpu !== cpu) {
    die(`${where}: expected a ${want} ${cpu} executable for ${target}, found ${info.format} ${info.cpu}`);
  }
  if (os !== 'linux') return undefined;
  if (!info.interpreter) return undefined;
  if (/ld-musl/.test(info.interpreter)) return ['musl'];
  if (/ld-linux/.test(info.interpreter)) return ['glibc'];
  return die(`${where}: unknown dynamic loader "${info.interpreter}"`);
}

/** Runs `--version` when the binary can run on this machine. */
function checkVersionOutput(file, target, version, libc) {
  const { os, cpu } = TARGETS[target];
  if (os !== process.platform || cpu !== process.arch) return 'not run (other platform)';
  if (libc) {
    const glibcHost = Boolean(process.report?.getReport?.().header?.glibcVersionRuntime);
    if ((libc[0] === 'glibc') !== glibcHost) return 'not run (other C library)';
  }
  let got;
  try {
    got = execFileSync(file, ['--version'], { encoding: 'utf8' }).trim();
  } catch (e) {
    return die(`${file} --version failed: ${e.message}`);
  }
  if (got !== `springshot ${version}`) die(`${file} --version printed "${got}", expected "springshot ${version}"`);
  return `"${got}"`;
}

// ------------------------------------------------------------- the output

function writeJson(file, value) {
  fs.writeFileSync(file, JSON.stringify(value, null, 2) + '\n');
}

// THIRD-PARTY-LICENSES.txt goes with compiled code (the crates in the binary),
// so the launcher, which is JavaScript only, does not carry it.
function copyLegal(dir, { withBinary = false } = {}) {
  const names = ['LICENSE', 'NOTICE', ...(withBinary ? ['THIRD-PARTY-LICENSES.txt'] : [])];
  for (const name of names) fs.copyFileSync(path.join(root, name), path.join(dir, name));
}

function writePlatformPackage({ out, version, target, data, meta, source }) {
  const name = packageName(target);
  const exe = exeName(target);
  const { os, cpu, label } = TARGETS[target];
  const dir = path.join(out, name);
  fs.rmSync(dir, { recursive: true, force: true });
  const libc = libcField(data, target, source); // exits when the binary is not what the target says
  fs.mkdirSync(path.join(dir, 'bin'), { recursive: true });

  const binary = path.join(dir, 'bin', exe);
  fs.writeFileSync(binary, data);
  fs.chmodSync(binary, 0o755);

  const manifest = {
    name,
    version,
    description: `The springshot binary for ${label}. Installed by the "springshot" package.`,
    license: meta.license,
    repository: { type: 'git', url: `git+${meta.repository}.git` },
    homepage: meta.homepage,
    bugs: `${meta.repository}/issues`,
    os: [os],
    cpu: [cpu],
    ...(libc ? { libc } : {}),
    files: [`bin/${exe}`, 'README.md', 'LICENSE', 'NOTICE', 'THIRD-PARTY-LICENSES.txt'],
    preferUnplugged: true,
    springshot: { target, sha256: sha256(data) },
  };
  writeJson(path.join(dir, 'package.json'), manifest);
  fs.writeFileSync(path.join(dir, 'README.md'), [
    `# ${name}`,
    '',
    `The [springshot](${meta.homepage}) command-line binary for ${label}`,
    `(\`${target}\`${os === 'linux' ? (libc ? `, needs ${libc[0]}` : ', statically linked: any distribution') : ''}).`,
    '',
    'This package is an optional dependency of [`springshot`](https://www.npmjs.com/package/springshot),',
    'which picks the right one for your machine. Install that instead:',
    '',
    '    npm install -g springshot',
    '',
    `Source and licence: <${meta.repository}> (Apache-2.0; see NOTICE for the embedded fonts and the icons,`,
    'THIRD-PARTY-LICENSES.txt for the Rust crates compiled into the binary).',
    '',
  ].join('\n'));
  copyLegal(dir, { withBinary: true });

  // A binary built on this machine carries this machine's paths (rustc puts
  // the source path of every dependency into panic messages). The release
  // archives come from CI runners; this catches a local build on its way out.
  const homes = new Set([homedir(), userInfo().homedir].filter((h) => h && h.length > 3));
  for (const home of homes) {
    if (data.includes(Buffer.from(home + path.sep))) {
      console.warn(`package-npm: warning: ${source} contains paths under ${home}: it was built on this machine. Fine for a local test; do not publish it.`);
      break;
    }
  }

  const ran = checkVersionOutput(binary, target, version, libc);
  console.log(`  ${name}@${version}  ${target}  ${(data.length / 1048576).toFixed(1)} MiB` +
    `  libc: ${os === 'linux' ? (libc ? libc[0] : 'none (static)') : 'n/a'}  --version: ${ran}`);
  return name;
}

function writeMainPackage({ out, version, meta }) {
  const src = path.join(root, 'npm', 'springshot');
  const dir = path.join(out, 'springshot');
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(path.join(dir, 'bin'), { recursive: true });

  const manifest = JSON.parse(fs.readFileSync(path.join(src, 'package.json'), 'utf8').replaceAll(DEFAULT_SITE, meta.site));
  const listed = Object.keys(manifest.optionalDependencies || {}).sort();
  if (listed.join() !== [...PACKAGES].sort().join()) {
    die(`npm/springshot/package.json lists optionalDependencies [${listed.join(', ')}], expected [${PACKAGES.join(', ')}]`);
  }
  manifest.version = version;
  manifest.license = meta.license;
  for (const name of listed) manifest.optionalDependencies[name] = version;
  writeJson(path.join(dir, 'package.json'), manifest);

  const launcher = path.join(dir, 'bin', 'springshot.js');
  fs.copyFileSync(path.join(src, 'bin', 'springshot.js'), launcher);
  fs.chmodSync(launcher, 0o755);
  fs.writeFileSync(path.join(dir, 'README.md'), fs.readFileSync(path.join(src, 'README.md'), 'utf8').replaceAll(DEFAULT_SITE, meta.site));
  copyLegal(dir);
  console.log(`  springshot@${version}  launcher, optionalDependencies pinned to ${version}`);
}

// ------------------------------------------------------------------- main

const args = parseArgs(process.argv.slice(2));
const ws = workspace();
const version = args.version || ws.version;
if (!version) die('no --version and no version under [workspace.package] in Cargo.toml');
if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) die(`"${version}" is not a version like 1.2.3 or 1.2.3-rc.1`);
if (ws.version && ws.version !== version) console.warn(`package-npm: warning: --version ${version} is not the workspace version ${ws.version}`);
const mainManifest = JSON.parse(fs.readFileSync(path.join(root, 'npm', 'springshot', 'package.json'), 'utf8'));
// The site links are written for DEFAULT_SITE in npm/springshot; SITE_URL moves them.
const site = (process.env.SITE_URL || DEFAULT_SITE).replace(/\/+$/, '');
if (!/^https:\/\/[^\s"'<>()]+$/.test(site)) die(`SITE_URL="${site}" is not an https URL`);
const meta = {
  license: ws.license || mainManifest.license,
  repository: (ws.repository || 'https://github.com/juanluisrto/springshot').replace(/\/$/, ''),
  homepage: mainManifest.homepage.replaceAll(DEFAULT_SITE, site),
  site,
};
const out = path.resolve(args.out || path.join(root, 'out', 'npm'));
fs.mkdirSync(out, { recursive: true });

console.log(`==> npm packages for springshot ${version} in ${path.relative(process.cwd(), out) || '.'}`);
const written = [];
if (args.binary) {
  if (!fs.existsSync(args.binary)) die(`${args.binary}: no such file`);
  const data = fs.readFileSync(args.binary);
  written.push(writePlatformPackage({ out, version, target: args.target, data, meta, source: args.binary }));
} else {
  if (!fs.existsSync(args.archives) || !fs.statSync(args.archives).isDirectory()) die(`${args.archives}: not a directory`);
  // One archive per package. A static musl build is preferred over a glibc one.
  const order = ['aarch64-apple-darwin', 'x86_64-apple-darwin', 'x86_64-unknown-linux-musl', 'x86_64-unknown-linux-gnu',
    'aarch64-unknown-linux-musl', 'aarch64-unknown-linux-gnu', 'x86_64-pc-windows-msvc'];
  const chosen = new Map();
  for (const target of order) {
    const ext = TARGETS[target].os === 'win32' ? '.zip' : '.tar.gz';
    const file = path.join(args.archives, `springshot-${version}-${target}${ext}`);
    if (!fs.existsSync(file)) continue;
    const name = packageName(target);
    if (chosen.has(name)) {
      console.warn(`package-npm: warning: ${path.basename(file)} ignored, ${name} is made from ${path.basename(chosen.get(name).file)}`);
      continue;
    }
    chosen.set(name, { target, file });
  }
  const missing = PACKAGES.filter((name) => !chosen.has(name));
  if (missing.length && !args.allowMissing) {
    die(`${args.archives} has no springshot-${version}-<target> archive for: ${missing.join(', ')}.\n` +
      '  Every platform must be packaged before publishing. For a local test, pass --allow-missing.');
  }
  for (const [, { target, file }] of chosen) {
    const checked = verifyChecksum(file);
    if (!checked.length) console.warn(`package-npm: warning: no checksum found for ${path.basename(file)} (no .sha256, no SHA256SUMS)`);
    const data = binaryFromArchive(file, target);
    written.push(writePlatformPackage({ out, version, target, data, meta, source: path.basename(file) }));
  }
  if (missing.length) console.warn(`package-npm: warning: not packaged (no archive): ${missing.join(', ')}`);
}
writeMainPackage({ out, version, meta });

const absent = PACKAGES.filter((name) => !fs.existsSync(path.join(out, name, 'package.json')));
if (absent.length) {
  console.log(`\nNot ready to publish: ${absent.length} platform package(s) are not in ${path.relative(process.cwd(), out) || '.'}: ${absent.join(', ')}`);
}
console.log('Next: tools/ship/pack-npm.sh, then tools/ship/publish-npm.sh (a dry run unless --yes). See docs/NPM.md.');
