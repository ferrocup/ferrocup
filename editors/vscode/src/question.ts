// The one question that stops everything until it is answered. VS Code shows no such dialog in a test, so
// the test in a real VS Code has another text for this file.

import * as vscode from "vscode";

export interface Question {
  readonly text: string;
  readonly detail: string;
  /** The button that says yes. The other one is VS Code's Cancel. */
  readonly button: string;
}

/** Asks, and gives whether the answer was yes. */
export async function ask({ text, detail, button }: Question): Promise<boolean> {
  const options = { modal: true, detail };
  return (await vscode.window.showWarningMessage(text, options, button)) === button;
}
