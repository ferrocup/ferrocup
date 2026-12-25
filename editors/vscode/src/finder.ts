// When `ferr` is looked for, and when a person is told that it cannot be used.

import { type Found, type Inspected, type PathProblem, findFerr, ownPath } from "./binary.ts";
import { type Button, type Message, pathMessage } from "./messages.ts";

/** What the finder needs of the editor. */
export interface Editor {
  readonly platform: NodeJS.Platform;
  /** The settings of `ferrocup`, as they are now. */
  settings(): { inspect(name: string): Inspected | undefined };
  /** Whether a file that Ferrocup handles is open. */
  isHandledFileOpen(): boolean;
  show(message: Message): PromiseLike<Button | undefined>;
  press(button: Button): PromiseLike<void>;
  info(text: string): void;
  error(text: string): void;
}

export class Finder {
  readonly #editor: Editor;
  readonly #find: typeof findFerr;
  readonly #shown = new Set<string>();
  /** The number of the newest look. The result of an older one is dropped. */
  #newest = 0;
  /** The result of the newest look, once it is there. */
  #found: Found | undefined;

  /** The tests give a `find` that waits. */
  constructor(editor: Editor, find: typeof findFerr = findFerr) {
    this.#editor = editor;
    this.#find = find;
  }

  /** Looks at the path that is set now. Called at the start, and when the setting changes. */
  async look(): Promise<void> {
    this.#newest += 1;
    const current = this.#newest;
    this.#found = undefined;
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
    const key = keyOf(found);
    if (this.#shown.has(key)) {
      return;
    }
    this.#shown.add(key);
    const button = await this.#editor.show(pathMessage(found, this.#editor.platform));
    if (button !== undefined) {
      await this.#editor.press(button);
    }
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
