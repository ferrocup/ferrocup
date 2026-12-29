// What the settings say to run, and when a person is told that they can't be used.

import { type Inspected, type PathProblem, findFerr, ownPath } from "./binary.ts";
import { type Message, pathMessage, workersMessage } from "./messages.ts";
import type { Notices } from "./notices.ts";
import { ownWorkers } from "./workers.ts";

/**
 * What to run: the `ferr` at a path, or the version that each project names when there is no path. And
 * the number of workers to send it, if any.
 */
export interface Program {
  readonly path?: string;
  readonly workers?: number;
}

/** What is wrong with the settings. */
type Wrong = PathProblem | { readonly kind: "notWhole"; readonly value: string };

/** What the finder needs of the editor. */
export interface Editor {
  readonly platform: NodeJS.Platform;
  /** The settings of `ferrocup`, as they are now. */
  settings(): { inspect(name: string): Inspected | undefined };
  /** Starts no server from now on, because the settings may have changed. `use` follows. */
  wait(): void;
  /** Takes what to run from now on, or `undefined` when the settings can't be used. */
  use(program: Program | undefined): void;
  info(text: string): void;
  error(text: string): void;
}

export class Finder {
  readonly #editor: Editor;
  readonly #notices: Notices;
  readonly #find: typeof findFerr;
  /** The number of the newest look. The result of an older one is dropped. */
  #newest = 0;

  /** The tests give a `find` that waits. */
  constructor(editor: Editor, notices: Notices, find: typeof findFerr = findFerr) {
    this.#editor = editor;
    this.#notices = notices;
    this.#find = find;
  }

  /**
   * Looks at what is set now, and shows what is wrong with it, once for each value and problem.
   * Called at the start, and when a setting changes.
   */
  async look(): Promise<void> {
    this.#newest += 1;
    const current = this.#newest;
    this.#editor.wait();
    const read = await this.#read();
    if (current !== this.#newest) {
      return;
    }
    if ("wrong" in read) {
      const { wrong } = read;
      const message = this.#messageOf(wrong);
      this.#editor.error(message.text);
      this.#editor.use(undefined);
      await this.#notices.show(keyOf(wrong), message);
      return;
    }
    const { program } = read;
    const what =
      program.path !== undefined
        ? `ferrocup.path is "${program.path}"`
        : "ferrocup.path is not set, so each project names the version to run";
    const sent =
      program.workers === undefined ? "" : `, and ferrocup.workers is ${program.workers}`;
    this.#editor.info(`${what}${sent}`);
    this.#editor.use(program);
  }

  /**
   * What the settings say to run now, or what to tell a person who asked for a run when they can't be
   * used. No server is started or stopped for it.
   */
  async program(): Promise<{ readonly program: Program } | { readonly message: Message }> {
    const read = await this.#read();
    return "wrong" in read ? { message: this.#messageOf(read.wrong) } : read;
  }

  async #read(): Promise<{ readonly program: Program } | { readonly wrong: Wrong }> {
    const path = ownPath(this.#editor.settings().inspect("path"));
    const workers = ownWorkers(this.#editor.settings().inspect("workers"));
    const place = await this.#find(path, this.#editor.platform);
    // A path that can't be used is told of first.
    if (place.kind !== "found" && place.kind !== "notSet") {
      return { wrong: place };
    }
    if (workers.kind === "notWhole") {
      return { wrong: workers };
    }
    return {
      program: {
        ...(place.kind === "found" && { path: place.path }),
        ...(workers.count !== undefined && { workers: workers.count }),
      },
    };
  }

  #messageOf(problem: Wrong): Message {
    return problem.kind === "notWhole"
      ? workersMessage(problem.value)
      : pathMessage(problem, this.#editor.platform);
  }

  /** Drops the result of a look that is still on its way. */
  dispose(): void {
    this.#newest += 1;
  }
}

/** A problem is shown once for each value. */
function keyOf(problem: Wrong): string {
  return `${problem.kind} ${"path" in problem ? problem.path : problem.value}`;
}
