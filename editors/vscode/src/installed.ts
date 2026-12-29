// The check of an installed copy of `ferr`, which runs before each start of it. The folder is one
// that any program of the person's can write, so a copy that was good may not be the one there now.

import { randomBytes } from "node:crypto";
import { lstat, readFile, rename, stat } from "node:fs/promises";
import * as path from "node:path";
import { setTimeout as pause } from "node:timers/promises";

import { LIMITS } from "./download.ts";
import { type Place, copyFolder, fileNames, mayBeHeld, moveTo } from "./install.ts";
import { type Target, checks, isVersion } from "./signature.ts";

export type Copy =
  /** The copy checks, and `binary` is the program to start. */
  | { readonly kind: "good"; readonly binary: string }
  | { readonly kind: "notInstalled" }
  /** The extension carries no key, so no copy can be checked, and none was looked for. */
  | { readonly kind: "noKeys" }
  /** What was at `folder` is not that release. It is now at `movedTo`, and nothing was deleted. */
  | { readonly kind: "movedAside"; readonly folder: string; readonly movedTo: string }
  /**
   * What is at `folder` is not that release, and the system would not move it, for `reason`. A new
   * copy could not take its place.
   */
  | { readonly kind: "stuck"; readonly folder: string; readonly reason: string }
  /** A file of the copy can't be read, for `reason`, which may pass. Nothing was moved. */
  | { readonly kind: "unreadable"; readonly folder: string; readonly reason: string };

/**
 * Checks the copy of one version for one target, against the version and the target that its folder
 * is for. Only a `good` one may be started, right away, and each start has a check of its own. It
 * never throws. `rechecks` is how often it starts again when a copy is replaced before it is moved.
 * `limits` are the most bytes of each file, which are those of a download: a larger one is no release.
 */
export async function checkCopy(
  version: string,
  target: Target,
  keys: readonly string[],
  place: Omit<Place, "temporary">,
  rechecks = 3,
  limits: Pick<typeof LIMITS, "binary" | "signature"> = LIMITS,
): Promise<Copy> {
  if (keys.length === 0) {
    return { kind: "noKeys" };
  }
  // Anything else could name a folder outside the cache.
  if (!isVersion(version)) {
    return { kind: "notInstalled" };
  }
  const { cache, platform, rename: move = rename, patience = 1_000 } = place;
  const folder = copyFolder(cache, version, target);
  const names = fileNames(target);

  /** Whether the files in a folder are this release's. It throws when one can't be read. */
  const isRelease = async (at: string): Promise<boolean> => {
    // One that is missing decides, whatever is wrong with the other.
    const [program, signature] = await Promise.all([
      read(path.join(at, names.binary), limits.binary),
      read(path.join(at, names.signature), limits.signature),
    ]);
    if (program === "none" || signature === "none") {
      return false;
    }
    for (const file of [program, signature]) {
      if ("error" in file) {
        throw file.error;
      }
    }
    return checks(version, target, program as Buffer, signature as Buffer, keys);
  };

  try {
    // A folder that is not there is not moved: another window may be about to put its copy there.
    if (!(await isThere(folder))) {
      return { kind: "notInstalled" };
    }
    if (await isRelease(folder)) {
      return { kind: "good", binary: path.join(folder, names.binary) };
    }
  } catch (error) {
    return { kind: "unreadable", folder, reason: words(error) };
  }

  // No version starts with a full stop, so this name is never taken for one.
  const movedTo = path.join(cache, "ferr", `.bad-${randomBytes(8).toString("hex")}`);
  const until = Date.now() + patience;
  for (;;) {
    try {
      await move(folder, movedTo);
      break;
    } catch (error) {
      // Another window may have moved it first.
      if (!(await isThere(folder).catch(() => true))) {
        return { kind: "notInstalled" };
      }
      // It did, and what is there now was put there since.
      if ((error as NodeJS.ErrnoException).code === "ENOENT" && rechecks > 0) {
        return checkCopy(version, target, keys, place, rechecks - 1, limits);
      }
      // Another window that reads the files holds them up for a moment, and one that runs `ferr`
      // from them for longer.
      if (!mayBeHeld(error, platform) || Date.now() >= until) {
        return { kind: "stuck", folder, reason: words(error) };
      }
    }
    await pause(50);
  }

  // Since the files were read, another window may have put a good copy in the place of the bad one.
  if (await isRelease(movedTo).catch(() => false)) {
    // It is left aside when a new one is there already, or when the system refuses for too long.
    await moveTo(movedTo, folder, { ...place, patience }).catch(() => {});
    return checkCopy(version, target, keys, place, rechecks, limits);
  }
  return { kind: "movedAside", folder, movedTo };
}

/**
 * The bytes of a file, `none` when there is no file that could be one of a release's, or the error
 * of a read that another try may get past. A file of more than `most` bytes is not read.
 */
async function read(
  file: string,
  most: number,
): Promise<Buffer | "none" | { readonly error: unknown }> {
  try {
    const facts = await stat(file);
    return facts.isFile() && facts.size <= most ? await readFile(file) : "none";
  } catch (error) {
    const { code = "" } = error as NodeJS.ErrnoException;
    // A link that leads to itself.
    return code === "ELOOP" || isAbsent(error) ? "none" : { error };
  }
}

async function isThere(file: string): Promise<boolean> {
  try {
    await lstat(file);
    return true;
  } catch (error) {
    if (isAbsent(error)) {
      return false;
    }
    throw error;
  }
}

/** Whether the system says that nothing is at a path, or could be. */
function isAbsent(error: unknown): boolean {
  const { code = "" } = error as NodeJS.ErrnoException;
  return ["ENOENT", "ENOTDIR", "ENAMETOOLONG"].includes(code);
}

function words(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
