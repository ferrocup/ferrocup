// What VS Code loads. Keep it thin: put a rule that needs no editor in a module that does not import
// `vscode`, with tests.

import * as vscode from "vscode";

import { Finder } from "./finder.ts";
import { isHandled } from "./messages.ts";

/** VS Code calls this once, when a Java file is opened or the workspace holds a `ferrocup.toml`. */
export function activate(context: vscode.ExtensionContext): void {
  const log = vscode.window.createOutputChannel("Ferrocup", { log: true });
  const finder = new Finder({
    platform: process.platform,
    settings: () => vscode.workspace.getConfiguration("ferrocup"),
    isHandledFileOpen: () => vscode.workspace.textDocuments.some(isHandled),
    show: ({ text, buttons }) => vscode.window.showErrorMessage(text, ...buttons),
    press: async (button) => {
      if (button === "Open Setting") {
        await vscode.commands.executeCommand("workbench.action.openSettings", "ferrocup.path");
      } else {
        log.show();
      }
    },
    info: (text) => log.info(text),
    error: (text) => log.error(text),
  });
  // Nothing waits for these, so an error that got out would be nobody's.
  const run = (work: Promise<void>): void => {
    work.catch((error: unknown) => console.error("Ferrocup:", error));
  };
  context.subscriptions.push(
    log,
    finder,
    vscode.workspace.onDidOpenTextDocument(() => run(finder.tell())),
    vscode.workspace.onDidChangeConfiguration((change) => {
      if (change.affectsConfiguration("ferrocup.path")) {
        run(finder.look());
      }
    }),
  );
  run(finder.look());
}
