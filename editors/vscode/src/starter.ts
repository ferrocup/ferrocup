// Starting the installed copy of one version of `ferr`, which is checked before each start, whatever it is
// started for.

import { existsSync } from "node:fs";

import type { Place } from "./install.ts";
import { type Copy, checkCopy } from "./installed.ts";
import { type LaunchOptions, type Process, launch } from "./launch.ts";
import type { Target } from "./signature.ts";
import type { SessionTarget } from "./target.ts";

/** Why no copy was started. */
export type CopyProblem =
  | Exclude<Copy, { readonly kind: "good" }>
  /** A release has no build for this machine. */
  | { readonly kind: "noBuild" }
  /** The system names no folder for caches. */
  | { readonly kind: "noCache" };

/** What a start fails with when there is no copy that may be started. */
export class NoCopy extends Error {
  readonly problem: CopyProblem;

  constructor(problem: CopyProblem) {
    super(`there is no copy to start: ${problem.kind}`);
    this.problem = problem;
  }
}

/** What is the same for every version. */
export interface Copies {
  readonly target: SessionTarget;
  readonly keys: readonly string[];
  /** The cache directory, or `undefined` when the system names no folder for it. */
  readonly cache: string | undefined;
  readonly platform: NodeJS.Platform;
  /** The tests give one that does not start a program. */
  readonly launch?: typeof launch;
  /** The system's rename, which a test replaces. */
  readonly rename?: Place["rename"];
}

export class Starter {
  readonly #version: string;
  readonly #copies: Copies;
  /** What was started last, or was about to be. */
  #last: { readonly target: Target; readonly binary: string } | undefined;

  /** The build that was started last, or was about to be. */
  get tried(): Target | undefined {
    return this.#last?.target;
  }

  /** The build that the next start looks for. */
  get target(): Target | undefined {
    return this.#copies.target.current;
  }

  constructor(version: string, copies: Copies) {
    this.#version = version;
    this.#copies = copies;
  }

  /** The program that was started last, or was about to be. */
  get binary(): string | undefined {
    return this.#last?.binary;
  }

  /**
   * Checks the copy and starts it. It fails with {@link NoCopy} when none may be started, and starts
   * nothing when `isWanted` says after the check that nobody waits for it any more. `args` and `options`
   * are those of `launch`.
   */
  async launch(
    isWanted: () => boolean,
    args?: readonly string[],
    options?: LaunchOptions,
  ): Promise<Process> {
    const { target: session, keys, cache, platform, rename } = this.#copies;
    this.#last = undefined;
    // Without a key nothing can be done here at all, so that is said first.
    if (keys.length === 0) {
      throw new NoCopy({ kind: "noKeys" });
    }
    const target = session.current;
    if (target === undefined) {
      throw new NoCopy({ kind: "noBuild" });
    }
    if (cache === undefined) {
      throw new NoCopy({ kind: "noCache" });
    }
    const place = { cache, platform, ...(rename !== undefined && { rename }) };
    for (let isAgain = false; ; isAgain = true) {
      const copy = await checkCopy(this.#version, target, keys, place);
      if (copy.kind !== "good") {
        throw new NoCopy(copy);
      }
      if (!isWanted()) {
        throw new Error("It was stopped while the copy was checked.");
      }
      const { binary } = copy;
      this.#last = { target, binary };
      try {
        return await (this.#copies.launch ?? launch)(binary, args, options);
      } catch (error) {
        if (existsSync(binary)) {
          throw error;
        }
        // Another window may have moved the copy aside since the check. That says nothing of the build,
        // so the check says once more what is there.
        this.#last = undefined;
        if (isAgain) {
          throw new NoCopy({ kind: "notInstalled" });
        }
      }
    }
  }

  /** Whether the system may be unable to load the build that was started last. */
  isInDoubt(): boolean {
    return this.#last !== undefined && this.#copies.target.isInDoubt(this.#last.target);
  }

  /** Called when the program that was started last opened a session, or did what it was run for. */
  opened(): void {
    if (this.#last !== undefined) {
      this.#copies.target.opened(this.#last.target);
    }
  }

  /**
   * Called when the program that was started last could not be run, or ended before it opened a
   * session. Gives whether another build is to be tried: on Linux the system may not be able to load
   * the glibc build.
   */
  didNotStart(): boolean {
    const target = this.#last?.target;
    return target !== undefined && this.#copies.target.didNotStart(target);
  }
}
