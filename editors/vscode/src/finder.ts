// When `ferr` is looked for, and when a person is told that it cannot be used.

import { type Found, type Inspected, type PathProblem, findFerr, ownPath } from "./binary.ts";
import { pathMessage } from "./messages.ts";
import type { Notices } from "./notices.ts";

/** What the finder needs of the editor. */
export interface Editor {
  readonly platform: NodeJS.Platform;
  /** The settings of `ferrocup`, as they are now. */
  settings(): { inspect(name: string): Inspected | undefined };
  /** Whether a file that Ferrocup handles is open. */
  isHandledFileOpen(): boolean;
  /** Starts no server from now on, because the path may be another one. `use` follows. */
  wait(): void;
  /** Takes the path of the `ferr` to run from now on, or `undefined` when there is none. */
  use(path: string | undefined): void;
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
  #found: Found | undefined;

  /** The tests give a `find` that waits. */
  constructor(editor: Editor, notices: Notices, find: typeof findFerr = findFerr) {
    this.#editor = editor;
    this.#notices = notices;
    this.#find = find;
  }

  /** Looks at the path that is set now. Called at the start, and when the setting changes. */
  async look(): Promise<void> {
    this.#newest += 1;
    const current = this.#newest;
    this.#found = undefined;
    this.#editor.wait();
    const path = ownPath(this.#editor.settings().inspect("path"));
    const found = await this.#find(path, this.#editor.platform);
    if (current !== this.#newest) {
      return;
    }
    this.#found = found;
    if (found.kind === "found") {
      this.#editor.info(`ferrocup.path is "${found.path}"`);
    } else {
      this.#editor.error(pathMessage(found, this.#editor.platform).text);
    }
    this.#editor.use(found.kind === "found" ? found.path : undefined);
    await this.tell();
  }

  /**
   * Shows what is wrong with the path, once for each value and problem. Called after a look, and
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
    await this.#notices.show(keyOf(found), pathMessage(found, this.#editor.platform));
  }

  /** Drops the result of a look that is still on its way. */
  dispose(): void {
    this.#newest += 1;
    this.#found = undefined;
  }
}

function keyOf(problem: PathProblem): string {
  switch (problem.kind) {
    case "notSet":
      return problem.kind;
    case "notAbsolute":
      return `${problem.kind} ${problem.value}`;
    case "noFile":
    case "cannotRun":
      return `${problem.kind} ${problem.path}`;
  }
}
