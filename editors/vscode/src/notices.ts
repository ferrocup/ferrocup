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

  /**
   * Forgets what was shown for each cause that starts with `start`, so that a person who asked for
   * another try is told how it went.
   */
  forget(start = ""): void {
    for (const cause of this.#shown) {
      if (cause.startsWith(start)) {
        this.#shown.delete(cause);
      }
    }
  }

  /** Shows a message, whatever was shown before, and acts on its button. */
  async showAgain(message: Message): Promise<void> {
    const button = await this.#editor.show({ ...message, text: withoutLinks(message.text) });
    if (button !== undefined) {
      await this.#editor.press(button, message);
    }
  }
}

/**
 * VS Code makes a link of `[text](href)` in a notification, and one that starts with `command:` runs a
 * command. A repository chooses the names of its folders, so no text of a message may form one.
 */
export function withoutLinks(text: string): string {
  return text.replaceAll("](", "] (");
}
