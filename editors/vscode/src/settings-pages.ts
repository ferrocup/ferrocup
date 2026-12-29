// The tabs with the settings for a file. Their text comes from here, so VS Code lets nobody edit it.

import * as path from "node:path";

import * as vscode from "vscode";

const SCHEME = "ferrocup-settings";

export class SettingsPages implements vscode.Disposable {
  /** The text of each page that is open, by its address. */
  readonly #texts = new Map<string, string>();
  readonly #changed = new vscode.EventEmitter<vscode.Uri>();
  readonly #disposables: vscode.Disposable[];

  constructor() {
    this.#disposables = [
      this.#changed,
      vscode.workspace.registerTextDocumentContentProvider(SCHEME, {
        onDidChange: this.#changed.event,
        provideTextDocumentContent: (uri) => this.#texts.get(uri.toString()),
      }),
      vscode.workspace.onDidCloseTextDocument(({ uri }) => this.#texts.delete(uri.toString())),
    ];
  }

  /** Shows the text for a file or a folder. A page that is open for it gets the new text. */
  async display(target: string, text: string): Promise<void> {
    // The end of the name makes an extension for TOML color the page.
    const uri = vscode.Uri.from({
      scheme: SCHEME,
      path: `/Settings for ${path.basename(target) || "this folder"}.toml`,
      query: target,
    });
    this.#texts.set(uri.toString(), text);
    this.#changed.fire(uri);
    await vscode.window.showTextDocument(await vscode.workspace.openTextDocument(uri));
  }

  dispose(): void {
    for (const disposable of this.#disposables) {
      disposable.dispose();
    }
  }
}
