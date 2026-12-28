// The built module, for the tests that run it in Node.

import { readFileSync } from "node:fs";
import * as path from "node:path";

import { initSync } from "../module/ferrocup_wasm.js";

export function load(): void {
  const file = path.join(import.meta.dirname, "../module/ferrocup_wasm_bg.wasm");
  initSync({ module: new WebAssembly.Module(readFileSync(file)) });
}
