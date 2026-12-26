// The notifications. Each is shown once for its cause, and is also in the log.

import type { Button, Message } from "./messages.ts";

/** What the notices need of the editor. */
export interface NoticeEditor {
  show(message: Message): PromiseLike<Button | undefined>;
  press(button: Button, message: Message): PromiseLike<void>;
}

export class Notices {
  readonly #editor: NoticeEditor;
  readonly #shown = new Set<string>();

  constructor(editor: NoticeEditor) {
    this.#editor = editor;
  }

  /** Shows a message, unless one for the same cause was shown before. */
  async show(cause: string, message: Message): Promise<void> {
    if (this.#shown.has(cause)) {
      return;
    }
    this.#shown.add(cause);
    await this.showAgain(message);
  }

  /** Forgets what was shown, so that a person who asked for another try is told how it went. */
  forget(): void {
    this.#shown.clear();
  }

  /** Shows a message, whatever was shown before, and acts on its button. */
  async showAgain(message: Message): Promise<void> {
    const button = await this.#editor.show(message);
    if (button !== undefined) {
      await this.#editor.press(button, message);
    }
  }
}
