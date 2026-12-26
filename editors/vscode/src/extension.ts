// What VS Code loads. Keep it thin: put a rule that needs no editor in a module that does not import
// `vscode`, with tests.

import * as vscode from "vscode";

import { connect } from "./client.ts";
import { Finder, type Program } from "./finder.ts";
import { launch } from "./launch.ts";
import { isHandled, stoppedMessage } from "./messages.ts";
import { Notices } from "./notices.ts";
import { Server } from "./server.ts";
import { Service } from "./service.ts";

/** Stops the server. Set while the extension is active. */
let stop: (() => Promise<void>) | undefined;

/** VS Code calls this once, when a Java file is opened or the workspace holds a `ferrocup.toml`. */
export function activate(context: vscode.ExtensionContext): void {
  const log = vscode.window.createOutputChannel("Ferrocup", { log: true });
  const info = (text: string): void => log.info(text);
  const error = (text: string): void => log.error(text);
  // Nothing waits for these, so an error that got out would be nobody's.
  const run = (work: Promise<void>): void => {
    work.catch((failure: unknown) => console.error("Ferrocup:", failure));
  };
  const isHandledFileOpen = (): boolean => vscode.workspace.textDocuments.some(isHandled);
  const notices = new Notices({
    show: ({ text, buttons, isWarning }) =>
      isWarning
        ? vscode.window.showWarningMessage(text, ...buttons)
        : vscode.window.showErrorMessage(text, ...buttons),
    press: async (button, { setting = "ferrocup.path" }) => {
      if (button === "Open Setting") {
        await vscode.commands.executeCommand("workbench.action.openSettings", setting);
      } else if (button === "Restart Server") {
        await vscode.commands.executeCommand("ferrocup.restartServer");
      } else {
        log.show();
      }
    },
  });
  const service = new Service<Server, Program>({
    isHandledFileOpen,
    now: () => performance.now(),
    gaveUp: ({ path }) => {
      const message = stoppedMessage(path);
      log.error(message.text);
      run(notices.showAgain(message));
    },
    create: ({ path, workers }, lost) => {
      const server: Server = new Server({
        path,
        platform: process.platform,
        launch,
        connect: (steps) =>
          connect(
            steps,
            workers,
            () => server.isUsed,
            (message) => run(notices.show(`server ${message.text}`, message)),
            log,
          ),
        tell: (cause, message) => run(notices.show(cause, message)),
        lost,
        info,
        error,
      });
      return server;
    },
  });
  const finder = new Finder(
    {
      platform: process.platform,
      settings: () => vscode.workspace.getConfiguration("ferrocup"),
      isHandledFileOpen,
      wait: () => service.wait(),
      use: (program) => run(service.use(program)),
      info,
      error,
    },
    notices,
  );
  stop = async () => {
    finder.dispose();
    try {
      await service.use(undefined);
    } finally {
      // VS Code disposes the subscriptions without waiting for this, and a log that is disposed throws.
      log.dispose();
    }
  };
  context.subscriptions.push(
    finder,
    vscode.commands.registerCommand("ferrocup.restartServer", async () => {
      notices.forget();
      // The path is read afresh, and the server there is gives way to a new one.
      await finder.look();
    }),
    vscode.commands.registerCommand("ferrocup.showLog", () => log.show()),
    vscode.workspace.onDidOpenTextDocument(() => {
      service.startIfNeeded();
      run(finder.tell());
    }),
    vscode.workspace.onDidChangeConfiguration((change) => {
      if (change.affectsConfiguration("ferrocup")) {
        run(finder.look());
      }
    }),
  );
  run(finder.look());
}

/** VS Code calls this when the window closes or the extension is turned off, and waits for it. */
export async function deactivate(): Promise<void> {
  await stop?.();
}
