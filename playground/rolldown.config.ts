// Builds the page into `dist/`, whose files are all that a site needs.

import { readFileSync } from "node:fs";
import * as path from "node:path";

import { type Plugin, defineConfig } from "rolldown";

const at = (file: string): string => path.join(import.meta.dirname, file);

/** The files that the page needs beside its scripts, by the names they get. */
const FILES: Readonly<Record<string, string>> = {
  "index.html": "index.html",
  "style.css": "style.css",
  "NOTICES.txt": "NOTICES.txt",
  "ferrocup_wasm_bg.wasm": "module/ferrocup_wasm_bg.wasm",
};

const addFiles: Plugin = {
  name: "ferrocup-add-files",
  generateBundle() {
    for (const [fileName, source] of Object.entries(FILES)) {
      this.emitFile({ type: "asset", fileName, source: readFileSync(at(source)) });
    }
  },
};

/** The id that Rolldown gives the helpers of its own that it writes into a bundle. */
const RUNTIME = "\0rolldown/runtime.js";

/** NOTICES.txt lists what the module is built from. Code of an npm package would go unseen. */
const refusePackages: Plugin = {
  name: "ferrocup-refuse-packages",
  transform(_code, id) {
    if (id !== RUNTIME && ![at("src"), at("module")].includes(path.dirname(id))) {
      this.error(`${JSON.stringify(id)} is bundled, and NOTICES.txt has no notice for it`);
    }
  },
  generateBundle(_options, bundle) {
    // Rolldown reads its helpers for every bundle, and leaves out the ones that nothing uses.
    for (const file of Object.values(bundle)) {
      if (file.type === "chunk" && (file.modules[RUNTIME]?.renderedLength ?? 0) > 0) {
        this.error("helpers of Rolldown are bundled, and NOTICES.txt has no notice for them");
      }
    }
  },
};

export default defineConfig({
  input: { page: at("src/page.ts"), worker: at("src/worker.ts") },
  platform: "browser",
  transform: { target: "es2023" },
  // An import that is not found would otherwise be left in the bundle, with a warning.
  onLog(level, log, handler) {
    handler(level === "warn" ? "error" : level, log);
  },
  plugins: [refusePackages, addFiles],
  output: { dir: at("dist"), entryFileNames: "[name].js", format: "esm", cleanDir: true },
});
