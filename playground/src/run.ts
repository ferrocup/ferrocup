// Calls the module, and says what an exception of the browser means.

import { Kind, format } from "../module/ferrocup_wasm.js";
import type { Answer, Texts } from "./answer.ts";

export interface Run {
  readonly answer: Answer;
  /** The module was stopped part way, so its memory is in an unknown state. */
  readonly isBroken: boolean;
}

export function run({ java, configuration }: Texts): Run {
  return guarded(() => {
    const answer = format(java, configuration);
    const { kind, text } = answer;
    answer.free();
    switch (kind) {
      case Kind.Formatted:
        return { kind: "formatted", text };
      case Kind.Reported:
        return { kind: "reported", text };
      case Kind.LeftOut:
        return { kind: "leftOut" };
      case Kind.Failed:
        return { kind: "failed", text };
    }
  });
}

/** What `work` gives, or what the exception that ended it means. */
export function guarded(work: () => Answer): Run {
  try {
    return { answer: work(), isBroken: false };
  } catch (error) {
    const answer: Answer = isStackOverflow(error)
      ? { kind: "tooDeep" }
      : { kind: "failed", text: String(error) };
    return { answer, isBroken: true };
  }
}

/**
 * Whether the exception says that the browser's call stack is full. No standard says how a browser says
 * so. Each form here is what a browser gave, and `browser/page.spec.ts` meets them.
 */
export function isStackOverflow(error: unknown): boolean {
  if (!(error instanceof Error)) {
    return false;
  }
  return (
    // Chromium and WebKit.
    (error.name === "RangeError" && error.message.startsWith("Maximum call stack size exceeded")) ||
    // Firefox.
    (error.name === "InternalError" && error.message === "too much recursion")
  );
}
