// The notifications, each shown once for its cause.

import type { Button, Message } from "./messages.ts";

/** What the notices need of the editor. */
export interface NoticeEditor {
  show(message: Message): PromiseLike<Button | undefined>;
  press(button: Button): PromiseLike<void>;
}

export class Notices {
  readonly #editor: NoticeEditor;
  readonly #shown = new Set<string>();

  constructor(editor: NoticeEditor) {
    this.#editor = editor;
  }

  /** Shows a message, unless one for the same cause was shown before, and acts on its button. */
  async show(cause: string, message: Message): Promise<void> {
    if (this.#shown.has(cause)) {
      return;
    }
    this.#shown.add(cause);
    const button = await this.#editor.show(message);
    if (button !== undefined) {
      await this.#editor.press(button);
    }
  }
}
