// Programs that a test runs in the place of `ferr`: each is a script for the Node that runs the test.

import { launch } from "../src/launch.ts";

export interface Started {
  readonly path: string;
  readonly args: readonly string[];
  readonly folder: string | undefined;
  readonly outlives: boolean;
}

/** A `launch` that runs a script, which `script` picks for each start, and keeps what was started. */
export function scripts(script: (started: Started, count: number) => string): {
  readonly started: Started[];
  readonly launch: typeof launch;
} {
  const started: Started[] = [];
  return {
    started,
    launch: async (path, args = [], { folder, outlives = false } = {}) => {
      const one = { path, args, folder, outlives };
      started.push(one);
      return launch(process.execPath, ["--eval", script(one, started.length)]);
    },
  };
}

/** A script that writes these texts, and ends with a code. */
export const says = (code: number, stdout = "", stderr = ""): string =>
  `process.stdout.write(${JSON.stringify(stdout)});
   process.stderr.write(${JSON.stringify(stderr)});
   process.exitCode = ${code};`;
