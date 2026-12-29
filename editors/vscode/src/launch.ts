// Starting the program at a path. Every start goes through here.

import { type ChildProcessWithoutNullStreams, spawn } from "node:child_process";
import { once } from "node:events";
import { access, constants, stat } from "node:fs/promises";

/** The process of a program. */
export type Process = ChildProcessWithoutNullStreams;

/** What starts `ferr` as a server. */
const SERVER: readonly string[] = ["lsp"];

export interface LaunchOptions {
  /** The current folder for the program. */
  readonly folder?: string;
  /** Whether the program goes on when the editor is ended. */
  readonly outlives?: boolean;
}

/** What a start fails with when the current folder for the program can't be used. */
export class NoFolder extends Error {
  readonly folder: string;
  /** What the system says of it. */
  readonly reason: string;

  constructor(folder: string, reason: string) {
    super(`nothing can run in "${folder}": ${reason}`);
    this.folder = folder;
    this.reason = reason;
  }
}

/**
 * Starts the program with these arguments, as a server when none are given, and with no shell. It fails
 * with {@link NoFolder}, or with the system's reason when the file can't be run.
 */
export async function launch(
  path: string,
  args = SERVER,
  { folder, outlives = false }: LaunchOptions = {},
): Promise<Process> {
  let child: Process;
  try {
    child = spawn(path, args, {
      shell: false,
      stdio: "pipe",
      // Without this, Windows opens a console window for the program.
      windowsHide: true,
      // Node has Windows end each program that it started when it ends itself, but for one that is
      // detached. Elsewhere a program goes on by itself.
      detached: outlives && process.platform === "win32",
      ...(folder !== undefined && { cwd: folder }),
    });
    // This comes first, because a child that did not start may have no streams.
    await once(child, "spawn");
  } catch (error) {
    // The system gives the same errors for the folder as for the program.
    const reason = folder === undefined ? undefined : await whyNotIn(folder);
    throw folder === undefined || reason === undefined ? error : new NoFolder(folder, reason);
  }
  // A write to a program that has ended fails here too. That it ended is seen by its streams closing.
  child.stdin.on("error", () => {});
  // An error after the start is a signal that could not be sent.
  child.on("error", () => {});
  return child;
}

/** Why no program can have a folder as its current one, or nothing when it can. */
async function whyNotIn(folder: string): Promise<string | undefined> {
  try {
    if (!(await stat(folder)).isDirectory()) {
      return "it is not a folder";
    }
    await access(folder, constants.X_OK);
    return undefined;
  } catch (error) {
    return (error as Error).message;
  }
}
