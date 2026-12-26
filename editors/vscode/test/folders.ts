// Folders that a test works in, and what is in them afterwards.

import { mkdirSync, mkdtempSync, readdirSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { after } from "node:test";

import type { Place } from "../src/install.ts";

const root = mkdtempSync(path.join(tmpdir(), "ferrocup-vscode-"));
after(() => rmSync(root, { recursive: true }));

let count = 0;

/** A place of its own for a copy: a cache directory that is not there yet, and an empty folder. */
export function newPlace(more: Partial<Place> = {}): Place {
  count += 1;
  const temporary = path.join(root, String(count), "temporary");
  mkdirSync(temporary, { recursive: true });
  const cache = path.join(root, String(count), "home", "caches", "ferrocup");
  return { cache, temporary, platform: process.platform, ...more };
}

/** Every file and folder below a folder, with `/` between names. */
export function list(folder: string): string[] {
  return readdirSync(folder, { recursive: true, encoding: "utf8" })
    .map((name) => name.replaceAll("\\", "/"))
    .sort();
}

/** The permissions of a file or folder, as `chmod` writes them. */
export function mode(file: string): string {
  return (statSync(file).mode & 0o777).toString(8);
}

/** An error as the system gives one. */
export function systemError(code: string): Error {
  return Object.assign(new Error(`${code}: refused`), { code });
}
