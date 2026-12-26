// When `ferr` is looked for, and when a person is told that the settings give none to start.

import { type Found, type Inspected, type PathProblem, findFerr, ownPath } from "./binary.ts";
import { type Message, pathMessage, workersMessage } from "./messages.ts";
import type { Notices } from "./notices.ts";
import { ownWorkers } from "./workers.ts";

/** The `ferr` to run, and the number of workers to send it, if any. */
export interface Program {
  readonly path: string;
  readonly workers?: number;
}

/** What a look came to. */
type Outcome = Found | { readonly kind: "notWhole"; readonly value: string };

/** What the finder needs of the editor. */
export interface Editor {
  readonly platform: NodeJS.Platform;
  /** The settings of `ferrocup`, as they are now. */
  settings(): { inspect(name: string): Inspected | undefined };
  /** Whether a file that Ferrocup handles is open. */
  isHandledFileOpen(): boolean;
  /** Starts no server from now on, because the settings may have changed. `use` follows. */
  wait(): void;
  /** Takes the `ferr` to run from now on, or `undefined` when there is none. */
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
  /** The result of the newest look, once it is there. */
  #found: Outcome | undefined;

  /** The tests give a `find` that waits. */
  constructor(editor: Editor, notices: Notices, find: typeof findFerr = findFerr) {
    this.#editor = editor;
    this.#notices = notices;
    this.#find = find;
  }

  /** Looks at what is set now. Called at the start, and when a setting changes. */
  async look(): Promise<void> {
    this.#newest += 1;
    const current = this.#newest;
    this.#found = undefined;
    this.#editor.wait();
    const path = ownPath(this.#editor.settings().inspect("path"));
    const workers = ownWorkers(this.#editor.settings().inspect("workers"));
    const place = await this.#find(path, this.#editor.platform);
    if (current !== this.#newest) {
      return;
    }
    // A path that can't be used is told of first.
    const found = place.kind === "found" && workers.kind === "notWhole" ? workers : place;
    this.#found = found;
    if (found.kind === "found") {
      const count = workers.kind === "workers" ? workers.count : undefined;
      const sent = count === undefined ? "" : `, and ferrocup.workers is ${count}`;
      this.#editor.info(`ferrocup.path is "${found.path}"${sent}`);
      this.#editor.use({ path: found.path, ...(count !== undefined && { workers: count }) });
    } else {
      this.#editor.error(this.#messageOf(found).text);
      this.#editor.use(undefined);
    }
    await this.tell();
  }

  /**
   * Shows what is wrong with the settings, once for each value and problem. Called after a look, and
   * when a document is opened: a path that is not set is shown only once a file that Ferrocup
   * handles is open, so that a person who uses Ferrocup in one project is not asked in every window.
   */
  async tell(): Promise<void> {
    const found = this.#found;
    if (found === undefined || found.kind === "found") {
      return;
    }
    if (found.kind === "notSet" && !this.#editor.isHandledFileOpen()) {
      return;
    }
    await this.#notices.show(keyOf(found), this.#messageOf(found));
  }

  #messageOf(problem: Exclude<Outcome, { kind: "found" }>): Message {
    return problem.kind === "notWhole"
      ? workersMessage(problem.value)
      : pathMessage(problem, this.#editor.platform);
  }

  /** Drops the result of a look that is still on its way. */
  dispose(): void {
    this.#newest += 1;
    this.#found = undefined;
  }
}

function keyOf(
  problem: PathProblem | { readonly kind: "notWhole"; readonly value: string },
): string {
  switch (problem.kind) {
    case "notSet":
      return problem.kind;
    case "notAbsolute":
    case "notWhole":
      return `${problem.kind} ${problem.value}`;
    case "noFile":
    case "cannotRun":
      return `${problem.kind} ${problem.path}`;
  }
}
