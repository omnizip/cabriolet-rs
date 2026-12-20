#!/usr/bin/env bash
# Build the wasm-bindgen npm package (@omnizip/cabriolet) into ./wasm.
#
# Used by .github/workflows/npm.yml and for the one-time local bootstrap
# publish (npm trusted publishing cannot create a package that does not
# exist yet):
#   bash scripts/build-npm-package.sh
#   (cd wasm && npm publish --access public)
set -euo pipefail
cd "$(dirname "$0")/.."

rm -rf wasm
wasm-pack build cabriolet-wasm --target web --scope omnizip --out-dir ../wasm --release
cd wasm

node -e "
const fs = require('fs');
const pkg = JSON.parse(fs.readFileSync('package.json', 'utf8'));
pkg.name = '@omnizip/cabriolet';
pkg.description = 'Microsoft CAB, CHM, HLP, LIT, KWAJ, SZDD, OAB and InstallShield readers — WebAssembly bindings';
pkg.repository = { type: 'git', url: 'https://github.com/omnizip/cabriolet-rs' };
pkg.keywords = ['cab', 'chm', 'hlp', 'lit', 'installshield', 'archive', 'compression', 'wasm', 'rust'];
pkg.license = 'MIT OR Apache-2.0';
pkg.files = ['cabriolet_wasm_bg.wasm', 'cabriolet_wasm_bg.wasm.d.ts', 'cabriolet_wasm.js', 'cabriolet_wasm.d.ts', 'README.md'];
delete pkg.main;
pkg.module = 'cabriolet_wasm.js';
pkg.types = 'cabriolet_wasm.d.ts';
pkg.exports = {
  '.': { types: './cabriolet_wasm.d.ts', default: './cabriolet_wasm.js' },
  './package.json': './package.json',
};
fs.writeFileSync('package.json', JSON.stringify(pkg, null, 2) + '\n');
"

cat > README.md <<'EOF'
# @omnizip/cabriolet

Microsoft CAB, CHM, HLP, LIT, KWAJ, SZDD, OAB and InstallShield
readers — WebAssembly bindings for the cabriolet Rust engine.

## Browser

```js
import init, { Cabinet, Chm, Lit, Hlp, InstallShieldHeader, detect } from "@omnizip/cabriolet";
await init();
const cab = new Cabinet(bytes);
for (const f of cab.files()) console.log(f.name, f.size);
const content = cab.extract(0);
```

## Node

The default init fetches relative to the module, which Node's fetch
does not serve; read the bytes and hand them to `initSync`:

```js
import { initSync, Cabinet } from "@omnizip/cabriolet";
import { readFileSync } from "node:fs";

initSync({ module: readFileSync("node_modules/@omnizip/cabriolet/cabriolet_wasm_bg.wasm") });
const cab = new Cabinet(readFileSync("example.cab"));
```

## API

- `detect(bytes)` — format name (`cab`, `chm`, `hlp`, `lit`, `kwaj`, `szdd`, `oab`, `install_shield`) or `undefined`
- `new Cabinet(bytes)`, `Cabinet.search(bytes)`
- `new Chm(bytes)`, `new Lit(bytes)`, `new Hlp(bytes)`, `new InstallShieldHeader(bytes)`
- `kwaj_extract`, `kwaj_compression`, `szdd_extract`, `szdd_format`, `oab_decompress_full`, `oab_decompress_incremental`

## License

MIT OR Apache-2.0
EOF
