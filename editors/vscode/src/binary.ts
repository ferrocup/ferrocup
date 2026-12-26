// Finding the `ferr` at the path that a person sets. No search path is looked in, so a program that
// happens to be called `ferr` is never run.
//
// The platform is a parameter, so the tests cover the rules of every platform on any of them.

import { constants } from "node:fs";
import { access, stat } from "node:fs/promises";

/** What VS Code's `inspect` gives for a setting. Only `globalValue` is ever read. */
export interface Inspected {
  readonly globalValue?: unknown;
  readonly workspaceValue?: unknown;
  readonly workspaceFolderValue?: unknown;
}

/** Why the path that is set names no `ferr` to start. */
export type PathProblem =
  | { readonly kind: "notAbsolute"; readonly value: string }
  | { readonly kind: "noFile"; readonly path: string }
  /** `reason` is what the system said. */
  | { readonly kind: "cannotRun"; readonly path: string; readonly reason: string };

export type Found =
  | { readonly kind: "found"; readonly path: string }
  /** Each project then names the version to run. */
  | { readonly kind: "notSet" }
  | PathProblem;

/**
 * The path in a person's own settings, or `undefined` when there is none.
 *
 * The scope of the setting already makes VS Code ignore the value of a workspace. Reading nothing
 * else keeps a repository from choosing the program that runs even if VS Code did not.
 */
export function ownPath(inspected: Inspected | undefined): string | undefined {
  const value = inspected?.globalValue;
  if (value === undefined || value === null || value === "") {
    return undefined;
  }
  return typeof value === "string" ? value : JSON.stringify(value);
}

/**
 * Whether `text` is an absolute path. On Windows that is a drive with a separator after it, or a
 * host with a share, each also in its `\\?\` form. `\ferr.exe`, `C:ferr.exe` and `\\ferr.exe` depend
 * on the current drive or folder, the last because Node takes a host without a share for a folder.
 */
export function isAbsolute(text: string, platform: NodeJS.Platform): boolean {
  if (platform === "win32") {
    return (
      /^[A-Za-z]:[\\/]/.test(text) ||
      /^[\\/]{2}[^\\/?.][^\\/]*[\\/]+[^\\/]/.test(text) ||
      /^\\\\\?\\([A-Za-z]:\\|UNC\\[^\\]+\\[^\\])/i.test(text)
    );
  }
  return text.startsWith("/");
}

/** Whether there is a program at the path that was set. The path is used as it is. */
export async function findFerr(
  path: string | undefined,
  platform: NodeJS.Platform,
): Promise<Found> {
  if (path === undefined) {
    return { kind: "notSet" };
  }
  if (!isAbsolute(path, platform)) {
    return { kind: "notAbsolute", value: path };
  }
  try {
    if (!(await stat(path)).isFile()) {
      return { kind: "noFile", path };
    }
    // On Windows this says only that the file is there. Starting it shows the rest.
    await access(path, constants.X_OK);
  } catch (error) {
    const { code } = error as NodeJS.ErrnoException;
    if (code === "ENOENT" || code === "ENOTDIR") {
      return { kind: "noFile", path };
    }
    return { kind: "cannotRun", path, reason: String((error as Error).message) };
  }
  return { kind: "found", path };
}
