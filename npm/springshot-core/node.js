// springshot-core for `import` in Node. The engine is loaded by node.cjs,
// which is CommonJS so that require() works everywhere (Jest included); this
// module only hands it on, so import and require give the same instance.

import springshot from './node.cjs';

export { springshot };

export default springshot;
