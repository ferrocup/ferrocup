// Which project a command is for. A project is a folder with a `ferrocup.toml`, or an open folder that
// one further up applies to.

import * as path from "node:path";

import { type Named, versionFor } from "./version.ts";

/** Whether `inner` is `folder` or in it. */
export function isWithin(folder: string, inner: string, paths: path.PlatformPath = path): boolean {
  const way = paths.relative(folder, inner);
  return way !== ".." && !way.startsWith(`..${paths.sep}`) && !paths.isAbsolute(way);
}

/**
 * The projects that a file is in, the closest first. `open` is the open folder that the file is in, and
 * nothing above it is a project of its own. For a file outside every open folder it is the closest
 * project alone.
 */
export async function projectsOfFile(
  file: string,
  open: string | undefined,
  find: (folder: string) => Promise<Named> = versionFor,
): Promise<string[]> {
  const projects: string[] = [];
  for (let folder = path.dirname(file); ; folder = path.dirname(folder)) {
    const named = await find(folder);
    if (named.kind === "noFile") {
      return projects;
    }
    folder = path.dirname(named.file);
    if (open !== undefined && !isWithin(open, folder)) {
      return [...projects, open];
    }
    projects.push(folder);
    if (open === undefined || isWithin(folder, open) || path.dirname(folder) === folder) {
      return projects;
    }
  }
}

/** The open folders that a `ferrocup.toml` applies to. */
export async function projectsOfWindow(
  open: readonly string[],
  find: (folder: string) => Promise<Named> = versionFor,
): Promise<string[]> {
  const found = await Promise.all(open.map(find));
  return open.filter((_folder, index) => found[index]?.kind !== "noFile");
}
