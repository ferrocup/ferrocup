// Builds the extension into the one file that VS Code loads.

import { existsSync } from "node:fs";
import * as path from "node:path";

import { type Plugin, defineConfig } from "rolldown";

import manifest from "./package.json" with { type: "json" };
import { missingFiles } from "./test/manifest-files.ts";

/** Fails the build when a file that the manifest names is not there once the build is written. */
const checkManifest: Plugin = {
  name: "ferrocup-check-manifest",
  writeBundle() {
    const missing = missingFiles(manifest, (file) =>
      existsSync(path.join(import.meta.dirname, file)),
    );
    if (missing.length > 0) {
      this.error(`package.json names files that are not there: ${missing.join(", ")}`);
    }
  },
};

export default defineConfig({
  input: "src/extension.ts",
  platform: "node",
  // VS Code gives the extension this module.
  external: ["vscode"],
  // The Node in the oldest VS Code that the extension supports.
  transform: { target: "node24" },
  // An import that is not found would otherwise be left in the bundle, with a warning.
  onLog(level, log, handler) {
    handler(level === "warn" ? "error" : level, log);
  },
  plugins: [checkManifest],
  // `cleanDir` works only with `dir`. A file that an earlier build left would pass the check above.
  output: {
    dir: "dist",
    entryFileNames: "extension.cjs",
    format: "cjs",
    sourcemap: true,
    cleanDir: true,
  },
});
