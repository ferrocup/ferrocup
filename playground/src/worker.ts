// Runs the module away from the page, so that the page stays usable while it works.

import { first_configuration, initSync, version } from "../module/ferrocup_wasm.js";
import type { FromWorker, ToWorker } from "./answer.ts";
import { run } from "./run.ts";

/** What is used of a Worker's own side. The types of a page do not have it. */
interface Side {
  onmessage: ((event: MessageEvent<ToWorker>) => void) | null;
  postMessage(message: FromWorker): void;
}
const side = globalThis as unknown as Side;

side.onmessage = ({ data }) => {
  if (data.kind === "module") {
    initSync({ module: data.module });
    side.postMessage({
      kind: "ready",
      version: version(),
      configuration: first_configuration(),
    });
  } else {
    side.postMessage({ kind: "answer", ...run(data) });
  }
};
