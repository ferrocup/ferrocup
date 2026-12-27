// Starting the program at a path as a server. Every start goes through here.

import { type ChildProcessWithoutNullStreams, spawn } from "node:child_process";
import { once } from "node:events";

/** A server's process. */
export type Process = ChildProcessWithoutNullStreams;

/** Starts `ferr lsp`, with no shell. It fails with the system's reason when the file can't be run. */
export async function launch(path: string): Promise<Process> {
  // Without `windowsHide`, Windows opens a console window for the program.
  const child = spawn(path, ["lsp"], { shell: false, stdio: "pipe", windowsHide: true });
  // This comes first, because a child that did not start may have no streams.
  await once(child, "spawn");
  // A write to a program that has ended fails here too. That it ended is seen by its streams closing.
  child.stdin.on("error", () => {});
  // An error after the start is a signal that could not be sent.
  child.on("error", () => {});
  return child;
}
