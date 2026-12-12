'use strict';

// springshot-core for Node, as CommonJS: what require() gets, and what
// node.js hands to `import`. The .wasm file is read from disk, next to this
// file. api.cjs and springshot_core.cjs are api.js and springshot_core.js
// converted by tools/ship/build-core.mjs.

const { entry, loadError } = require('./api.cjs');

// Node's own modules are asked for when they are needed and, where Node has
// it (20.16, 22.3), through process.getBuiltinModule: unlike require(), that
// still works after a bundler has put this file into an ES module.
const builtin = typeof process === 'object' && typeof process.getBuiltinModule === 'function'
  ? (name) => process.getBuiltinModule(name)
  : null;
const fs = () => (builtin ? builtin('node:fs') : require('node:fs'));
const url = () => (builtin ? builtin('node:url') : require('node:url'));

const read = (file) => fs().promises.readFile(file);

let file;

function locate(wasm) {
  if (wasm === undefined) {
    file = undefined;
    if (typeof __dirname !== 'string') {
      throw new Error('this code has been bundled into an ES module, which does not know where its files are');
    }
    file = `${__dirname}/springshot_core_bg.wasm`;
    return read(file);
  }
  // A path or a file: URL is read here: fetch() in Node does not do files.
  // (No `instanceof URL`: under Jest the URL can come from another realm.)
  if (wasm !== null && typeof wasm === 'object' && wasm.protocol === 'file:' && typeof wasm.href === 'string') {
    return read(url().fileURLToPath(wasm.href));
  }
  if (typeof wasm === 'string') {
    if (/^file:/i.test(wasm)) return read(url().fileURLToPath(wasm));
    if (!/^[a-z][a-z0-9+.-]+:\/\//i.test(wasm)) return read(wasm);
  }
  return wasm;
}

const springshot = entry(locate, (error) => loadError(error, file));

module.exports = springshot;
module.exports.springshot = springshot;
module.exports.default = springshot;
