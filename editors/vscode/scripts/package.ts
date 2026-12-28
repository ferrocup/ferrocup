// Makes the extension's package file, `<name>-<version>.vsix`, from what is built and committed.
//
// - `node scripts/package.ts <seconds> <folder>` writes it into a folder, which is made if it is not
//   there. The files in the package get the time that many seconds after 1970 began.
//
// `@vscode/vsce` makes it, from a folder that holds the files that ship and no other. The same files
// and the same time give the same package on Linux and macOS, when `LC_ALL` is `C`: the tool puts the
// files in the order of the language that Node starts with. The design document is `docs/design/vscode-extension.md`.

import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";

import { createVSIX } from "@vscode/vsce";

/**
 * The files that ship, with the path of each in the repository. `files` in `package.json` names them for
 * the packaging tool, but for `package.json` and `README.md`, which it always takes.
 */
const SHIPPED: readonly (readonly [string, string])[] = [
  ["dist/extension.cjs", "editors/vscode/dist/extension.cjs"],
  ["package.json", "editors/vscode/package.json"],
  ["README.md", "editors/vscode/README.md"],
  ["NOTICES.txt", "editors/vscode/NOTICES.txt"],
  ["LICENSE-MIT", "LICENSE-MIT"],
  ["LICENSE-APACHE", "LICENSE-APACHE"],
];

/** Makes the package of the repository at `root` in `folder`, and gives its path. */
export async function makePackage(root: string, seconds: number, folder: string): Promise<string> {
  // A `.zip` file has no time before 1980.
  if (!Number.isSafeInteger(seconds) || seconds < Date.UTC(1980, 0, 1) / 1000) {
    throw new Error("the time is a whole number of seconds, and not before 1980");
  }
  // A `.zip` file holds the local time, and the tool takes the time of every file from the environment.
  process.env["TZ"] = "UTC";
  process.env["SOURCE_DATE_EPOCH"] = String(seconds);
  const from = mkdtempSync(path.join(tmpdir(), "ferrocup-package-"));
  try {
    mkdirSync(path.join(from, "dist"));
    for (const [name, file] of SHIPPED) {
      const copy = path.join(from, name);
      copyFileSync(path.join(root, file), copy);
      // The package holds the permissions, which are not the same in every checkout.
      chmodSync(copy, 0o644);
    }
    const text = readFileSync(path.join(from, "package.json"), "utf8");
    const { name, version } = JSON.parse(text) as { name: string; version: string };
    const made = path.resolve(folder, `${name}-${version}.vsix`);
    mkdirSync(folder, { recursive: true });
    await createVSIX({
      cwd: from,
      packagePath: made,
      // The bundle holds the code of every dependency.
      dependencies: false,
      // Its two licenses have names of their own.
      skipLicense: true,
      // The README ships as it is written.
      rewriteRelativeLinks: false,
    });
    return made;
  } finally {
    rmSync(from, { recursive: true });
  }
}

if (import.meta.main) {
  const [seconds, folder, ...more] = process.argv.slice(2);
  if (seconds === undefined || !/^\d+$/.test(seconds) || folder === undefined || more.length > 0) {
    console.error("usage: node scripts/package.ts <seconds> <folder>");
    process.exit(2);
  }
  await makePackage(path.join(import.meta.dirname, "..", "..", ".."), Number(seconds), folder);
}
