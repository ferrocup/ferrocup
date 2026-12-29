// The version of Ferrocup that a project names, read from the `ferrocup.toml` closest to a file.

import { isUtf8 } from "node:buffer";
import { lstat, readFile, stat } from "node:fs/promises";
import * as path from "node:path";

/**
 * The one form of the line that names the version, whose one group is the version. It is copied from
 * the design document for the configuration, and `ferr` holds each `ferrocup.toml` to it.
 */
export const VERSION_LINE =
  /(?:^|\n)[ \t]*ferrocup-version[ \t]*=[ \t]*"((?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*))"[ \t]*(?:#[^\n]*)?\r?(?:\n|$)/;

/** Why there is no version for the files of a folder. */
export type NoVersion =
  /** No `ferrocup.toml` is in the folder or in one above it. */
  | { readonly kind: "noFile"; readonly folder: string }
  /** The one that applies has no line of the one form. */
  | { readonly kind: "noLine"; readonly file: string }
  /** The one that applies can't be read, or found. `reason` is what the system said, or what is wrong. */
  | { readonly kind: "unreadable"; readonly file: string; readonly reason: string };

export type Named =
  | { readonly kind: "version"; readonly version: string; readonly file: string }
  | NoVersion;

/**
 * Finds the version for the files of a folder, as `ferr` finds the `ferrocup.toml` that applies: the
 * path is text, no link in it is resolved, and an entry of that name counts even when it is no file.
 * It never throws.
 */
export async function versionFor(folder: string): Promise<Named> {
  for (let current = folder; ; current = path.dirname(current)) {
    const file = path.join(current, "ferrocup.toml");
    try {
      if (await isThere(file)) {
        // Reading something else, such as a pipe, may never end.
        if (!(await stat(file)).isFile()) {
          return { kind: "unreadable", file, reason: "it is not a file" };
        }
        const bytes = await readFile(file);
        const version = VERSION_LINE.exec(bytes.toString())?.[1];
        if (version !== undefined) {
          return { kind: "version", version, file };
        }
        // The line may be there, and the form of the line is then not what a person has to correct.
        const reason = whyRefused(bytes);
        return reason === undefined
          ? { kind: "noLine", file }
          : { kind: "unreadable", file, reason };
      }
    } catch (error) {
      // One further up may not be the one that applies, so none is looked for.
      const reason = error instanceof Error ? error.message : String(error);
      return { kind: "unreadable", file, reason };
    }
    if (path.dirname(current) === current) {
      return { kind: "noFile", folder };
    }
  }
}

/** Why `ferr` refuses the bytes of a file, whatever they say, or nothing when it does not. */
function whyRefused(bytes: Buffer): string | undefined {
  if (bytes.subarray(0, 3).equals(Buffer.from([0xef, 0xbb, 0xbf]))) {
    return "it starts with a byte-order mark. Save it as UTF-8 without one.";
  }
  return isUtf8(bytes) ? undefined : "it is not UTF-8. Save it as UTF-8.";
}

async function isThere(file: string): Promise<boolean> {
  try {
    await lstat(file);
    return true;
  } catch (error) {
    if (["ENOENT", "ENOTDIR"].includes((error as NodeJS.ErrnoException).code ?? "")) {
      return false;
    }
    throw error;
  }
}
