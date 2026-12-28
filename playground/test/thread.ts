// Runs the module on a thread of its own, whose call stack has the size that a test asks for.

import { parentPort } from "node:worker_threads";

import { first_configuration } from "../module/ferrocup_wasm.js";
import type { Run } from "../src/run.ts";
import { run } from "../src/run.ts";
import { load } from "./module.ts";
import { NESTED, deepest } from "./nested.ts";

export type Task =
  | { readonly kind: "run"; readonly texts: readonly string[] }
  /** Code at the most levels that the parser follows, and one level past it, for each construct. */
  | { readonly kind: "limits" };

export interface Limit {
  readonly name: string;
  readonly at: string;
  readonly past: string;
}

export type Done = { readonly runs: readonly Run[]; readonly limits: readonly Limit[] };

load();
const configuration = first_configuration();
const format = (java: string): Run => run({ java, configuration });

parentPort?.once("message", (task: Task) => {
  const done: Done =
    task.kind === "run"
      ? { runs: task.texts.map(format), limits: [] }
      : {
          runs: [],
          limits: Object.entries(NESTED).map(([name, nested]) => {
            const levels = deepest((n) => {
              const { answer, isBroken } = format(nested(n));
              if (isBroken) {
                throw new Error(`${n} levels of ${name}: ${JSON.stringify(answer)}`);
              }
              return answer.kind === "formatted";
            });
            return { name, at: nested(levels), past: nested(levels + 1) };
          }),
        };
  parentPort?.postMessage(done);
});
