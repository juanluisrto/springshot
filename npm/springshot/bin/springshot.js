#!/usr/bin/env node
'use strict';

// Launcher for the springshot CLI.
//
// The real program is a native binary that ships in one of the optional
// dependencies of this package (springshot-<platform>-<arch>). npm installs
// the one that matches the machine. This file finds it and runs it with the
// same arguments, standard streams, exit code and signals. There is no
// install script, so it works with --ignore-scripts and from offline caches.
//
// SPRINGSHOT_BINARY=<path> runs that binary instead.

const { spawn } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');

const INSTALL_DOC = 'https://github.com/juanluisrto/springshot/blob/main/docs/INSTALL.md';

// "<process.platform> <process.arch>" -> the package that carries the binary.
const PACKAGES = {
  'darwin arm64': 'springshot-darwin-arm64',
  'darwin x64': 'springshot-darwin-x64',
  'linux arm64': 'springshot-linux-arm64',
  'linux x64': 'springshot-linux-x64',
  // Not "win32-x64": npm's registry refuses that package name.
  'win32 x64': 'springshot-windows-x64',
};

// Exit codes of the launcher itself (the CLI's own codes are 0 to 5).
const EXIT_NOT_FOUND = 127;
const EXIT_NOT_EXECUTABLE = 126;

function fail(code, lines) {
  process.stderr.write(lines.join('\n') + '\n');
  process.exit(code);
}

function ownVersion() {
  try {
    return require('../package.json').version;
  } catch {
    return null;
  }
}

/** "glibc", "musl" or null (not Linux, or unknown). */
function libc() {
  if (process.platform !== 'linux') return null;
  try {
    const report = process.report.getReport();
    if (report.header && report.header.glibcVersionRuntime) return 'glibc';
    const objects = Array.isArray(report.sharedObjects) ? report.sharedObjects : [];
    if (objects.some((f) => /libc\.musl-|ld-musl-/.test(f))) return 'musl';
  } catch {
    // process.report is not available everywhere; the libc is only used in messages.
  }
  return null;
}

function describePlatform() {
  const c = libc();
  return `${process.platform} ${process.arch}${c ? ` (${c})` : ''}`;
}

function locate() {
  const override = process.env.SPRINGSHOT_BINARY;
  if (override) {
    let ok = false;
    try {
      ok = fs.statSync(override).isFile();
    } catch {
      ok = false;
    }
    if (!ok) {
      fail(EXIT_NOT_FOUND, [
        `springshot: SPRINGSHOT_BINARY is set to "${override}", which is not a file.`,
        'Point it at a springshot binary, or unset it to use the one installed by npm.',
      ]);
    }
    return { binary: override, pkg: null };
  }

  const pkg = PACKAGES[`${process.platform} ${process.arch}`];
  if (!pkg) {
    fail(EXIT_NOT_FOUND, [
      `springshot: there is no prebuilt binary for this platform: ${describePlatform()}.`,
      `Prebuilt binaries exist for: ${Object.keys(PACKAGES).map((k) => k.replace(' ', '-')).join(', ')}.`,
      'Build it from source (a stable Rust toolchain is all it needs) and point',
      'SPRINGSHOT_BINARY at the result, or see the other ways to install:',
      `  ${INSTALL_DOC}`,
    ]);
  }

  const exe = process.platform === 'win32' ? 'springshot.exe' : 'springshot';
  try {
    return { binary: require.resolve(`${pkg}/bin/${exe}`), pkg };
  } catch {
    const version = ownVersion();
    const spec = version ? `${pkg}@${version}` : pkg;
    fail(EXIT_NOT_FOUND, [
      `springshot: the package "${pkg}", which carries the binary for this platform`,
      `(${describePlatform()}), is not installed.`,
      '',
      'It is an optional dependency of "springshot". The usual reasons it is missing:',
      '  * the install ran with --omit=optional or --no-optional (or optional=false in .npmrc);',
      '  * node_modules or the lockfile was made on another operating system, CPU',
      '    or C library (for example copied into a container) and reused here;',
      '  * the download of that one package failed.',
      '',
      'To fix it, install again on this machine, or add the package directly:',
      `  npm install ${spec}`,
      'or set SPRINGSHOT_BINARY to the path of a springshot binary. Other ways to install:',
      `  ${INSTALL_DOC}`,
    ]);
  }
  return null; // not reached: fail() exits
}

function run(binary, pkg, retried) {
  const child = spawn(binary, process.argv.slice(2), { stdio: 'inherit', windowsHide: true });

  // Pass signals sent to this process on to the binary. On a terminal, Ctrl+C
  // already reaches both processes; the binary exits on the first one.
  const names = process.platform === 'win32'
    ? ['SIGINT', 'SIGTERM', 'SIGHUP', 'SIGBREAK']
    : ['SIGINT', 'SIGTERM', 'SIGHUP', 'SIGQUIT'];
  const handlers = [];
  for (const name of names) {
    const handler = () => {
      try {
        child.kill(name);
      } catch {
        // The child is already gone.
      }
    };
    try {
      process.on(name, handler);
      handlers.push([name, handler]);
    } catch {
      // A signal this platform cannot listen for.
    }
  }
  const release = () => {
    for (const [name, handler] of handlers) process.removeListener(name, handler);
  };

  child.on('error', (err) => {
    release();
    if (err.code === 'EACCES' && pkg && !retried && process.platform !== 'win32') {
      // The package's binary lost its executable bit on the way (some archive
      // tools drop it). A SPRINGSHOT_BINARY file is left as it is.
      try {
        fs.chmodSync(binary, 0o755);
        return run(binary, pkg, true);
      } catch {
        // Fall through to the message.
      }
    }
    const lines = [`springshot: could not run ${binary}: ${err.message}`];
    if (err.code === 'ENOENT' && process.platform === 'linux' && fs.existsSync(binary)) {
      lines.push(
        'The file exists, so the system has no loader for it: the binary was built',
        `for another C library than this system's${libc() ? ` (${libc()})` : ''}.`,
      );
    }
    if (err.code === 'EACCES') lines.push('The file is not executable: run chmod +x on it.');
    lines.push('Other ways to install:', `  ${INSTALL_DOC}`);
    fail(err.code === 'ENOENT' ? EXIT_NOT_FOUND : EXIT_NOT_EXECUTABLE, lines);
    return undefined;
  });

  child.on('exit', (code, signal) => {
    release();
    if (signal) {
      // End the same way the binary did, so the caller sees the signal.
      const number = (os.constants.signals && os.constants.signals[signal]) || 0;
      process.exitCode = 128 + number;
      try {
        process.kill(process.pid, signal);
      } catch {
        process.exit(128 + number);
      }
      return;
    }
    process.exit(code === null ? 1 : code);
  });
}

const found = locate();
run(found.binary, found.pkg, false);
