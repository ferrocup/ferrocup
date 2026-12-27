// How a build that was downloaded and checked becomes a copy in the cache directory.

import { constants } from "node:fs";
import { chmod, copyFile, lstat, mkdir, mkdtemp, rename, rm, writeFile } from "node:fs/promises";
import * as path from "node:path";
import { setTimeout as pause } from "node:timers/promises";

import { type Build, type Download, type Request, download } from "./download.ts";
import type { Target } from "./signature.ts";

/** The folder of one copy. Every client tool of Ferrocup shares this layout. */
export function copyFolder(cache: string, version: string, target: Target): string {
  return path.join(cache, "ferr", version, target);
}

/** The names of the two files of a copy. */
export function fileNames(target: Target): { readonly binary: string; readonly signature: string } {
  return {
    binary: target.endsWith("-windows-msvc") ? "ferr.exe" : "ferr",
    signature: "ferr.sig",
  };
}

/** Where a copy is put, and how the system behaves there. */
export interface Place {
  /** The cache directory. */
  readonly cache: string;
  /** The system's own folder for temporary files. */
  readonly temporary: string;
  readonly platform: NodeJS.Platform;
  /** The system's rename. A test passes one that refuses as a system would. */
  readonly rename?: (from: string, to: string) => Promise<void>;
  /** For how many milliseconds a rename is tried again while something holds a file. */
  readonly patience?: number;
}

export type Installed =
  /** A copy is in `folder`. It may be another window's, so nothing is known of it but that. */
  | { readonly kind: "installed"; readonly folder: string }
  /** `reason` is what the system said. */
  | { readonly kind: "notInstalled"; readonly folder: string; readonly reason: string };

/**
 * Puts a build whose signature checked into the cache. Another window never sees a part of it,
 * because the last step is a rename inside one file system. It never throws.
 */
export async function install(
  build: Build,
  version: string,
  target: Target,
  place: Place,
): Promise<Installed> {
  const folder = copyFolder(place.cache, version, target);
  // Nothing but these is ever deleted, and each was made here.
  const made: string[] = [];
  try {
    // The name can't be guessed, and only the owner can enter: everyone on the machine may share the
    // folder for temporary files.
    const staged = await mkdtemp(path.join(place.temporary, "ferrocup-"));
    made.push(staged);
    await write(build, target, staged);

    const versionFolder = path.dirname(folder);
    await mkdir(versionFolder, { recursive: true, mode: 0o700 });
    let outcome = await moveTo(staged, folder, place);
    if (outcome === "otherFileSystem") {
      // No target starts with a full stop, so what a cut-off copy leaves is never taken for one.
      const beside = await mkdtemp(path.join(versionFolder, ".new-"));
      made.push(beside);
      for (const name of Object.values(fileNames(target))) {
        // This keeps the permissions of the file.
        await copyFile(path.join(staged, name), path.join(beside, name), constants.COPYFILE_EXCL);
      }
      outcome = await moveTo(beside, folder, place);
      if (outcome === "otherFileSystem") {
        throw new Error("the system refuses to rename a folder there");
      }
    }
    if (outcome === "moved") {
      // Its old name is free now, and may be somebody else's by the time the rest is deleted.
      made.pop();
    }
    return { kind: "installed", folder };
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    return { kind: "notInstalled", folder, reason };
  } finally {
    // One that can't be deleted harms nothing.
    for (const left of made) {
      await rm(left, { recursive: true, force: true, maxRetries: 3 }).catch(() => {});
    }
  }
}

async function write({ binary, signature }: Build, target: Target, folder: string): Promise<void> {
  const names = fileNames(target);
  const program = path.join(folder, names.binary);
  await writeFile(program, binary, { flag: "wx" });
  await chmod(program, 0o700);
  await writeFile(path.join(folder, names.signature), signature, { flag: "wx" });
}

/**
 * Renames `from` to `to`, when both are on one file system. It changes nothing when something is
 * `there` already, which is what another window put there first.
 */
export async function moveTo(
  from: string,
  to: string,
  { platform, rename: move = rename, patience = 5_000 }: Omit<Place, "cache" | "temporary">,
): Promise<"moved" | "there" | "otherFileSystem"> {
  const until = Date.now() + patience;
  for (;;) {
    // Windows may refuse to rename onto a folder with the error that it also gives for a file that a
    // scanner holds, so only looking tells the two apart.
    if (await isThere(to)) {
      return "there";
    }
    try {
      await move(from, to);
      return "moved";
    } catch (error) {
      const code = (error as NodeJS.ErrnoException).code ?? "";
      if (code === "EXDEV") {
        return "otherFileSystem";
      }
      const isTaken = code === "ENOTEMPTY" || code === "EEXIST";
      if (!(isTaken || mayBeHeld(error, platform)) || Date.now() >= until) {
        throw error;
      }
    }
    await pause(50);
  }
}

/** Whether a rename failed as Windows makes it fail while a program has a file open. */
export function mayBeHeld(error: unknown, platform: NodeJS.Platform): boolean {
  const { code = "" } = error as NodeJS.ErrnoException;
  return platform === "win32" && ["EPERM", "EACCES", "EBUSY"].includes(code);
}

async function isThere(file: string): Promise<boolean> {
  try {
    await lstat(file);
    return true;
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") {
      return false;
    }
    throw error;
  }
}

/** What became of a need for a build. */
export type Obtained = Exclude<Download, { readonly kind: "downloaded" }> | Installed;

/** Downloads, checks and installs builds. */
export class Installer {
  readonly #place: Place;
  readonly #from: Omit<Request, "version" | "target">;
  readonly #running = new Map<string, Promise<Obtained>>();

  constructor(place: Place, from: Omit<Request, "version" | "target">) {
    this.#place = place;
    this.#from = from;
  }

  /** Gets one build. A second need for it waits for the first, and has the same outcome. */
  obtain(version: string, target: Target): Promise<Obtained> {
    const key = `${version} ${target}`;
    let running = this.#running.get(key);
    if (running === undefined) {
      running = this.#obtain(version, target).finally(() => this.#running.delete(key));
      this.#running.set(key, running);
    }
    return running;
  }

  async #obtain(version: string, target: Target): Promise<Obtained> {
    const result = await download({ ...this.#from, version, target });
    return result.kind === "downloaded" ? install(result, version, target, this.#place) : result;
  }
}
