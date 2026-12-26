// What VS Code loads. Keep it thin: put a rule that needs no editor in a module that does not import
// `vscode`, with tests.

import { homedir } from "node:os";
import * as path from "node:path";

import * as vscode from "vscode";

import { cacheDirectory } from "./cache.ts";
import { type Connection, connect } from "./client.ts";
import { type Failure, pathFailure, versionCause, versionFailure } from "./failures.ts";
import { Finder, type Program } from "./finder.ts";
import { RELEASE_KEYS } from "./keys.ts";
import { launch } from "./launch.ts";
import { isHandled, noVersionMessage, stoppedMessage } from "./messages.ts";
import { Notices } from "./notices.ts";
import { Projects, type Runner } from "./projects.ts";
import { type Problem, Server, type ServerOptions } from "./server.ts";
import { Service } from "./service.ts";
import { type Copies, Starter } from "./starter.ts";
import { SessionTarget, readReport } from "./target.ts";
import { type NoVersion, versionFor } from "./version.ts";

/** Stops every server. Set while the extension is active. */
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
  const handled = (): vscode.TextDocument[] => vscode.workspace.textDocuments.filter(isHandled);
  const { platform } = process;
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
  /** Shows what is wrong, once for each cause, and writes it to the log each time. */
  const tell = ({ cause, message }: Failure): void => {
    error(message.text);
    run(notices.show(cause, message));
  };
  const gaveUp = (which: string): void => {
    const message = stoppedMessage(which);
    error(message.text);
    run(notices.showAgain(message));
  };

  /** Makes a server, whose client sends it what `connection` says. */
  const makeServer = (
    connection: Pick<Connection, "workers" | "folders">,
    options: Pick<ServerOptions, "launch" | "failed" | "lost" | "opened">,
  ): Server => {
    const server: Server = new Server({
      ...options,
      connect: (steps) =>
        connect(steps, {
          ...connection,
          isUsed: () => server.isUsed,
          show: (message) => run(notices.show(`server ${message.text}`, message)),
          log,
        }),
      info,
      error,
    });
    return server;
  };

  // The `ferr` at the path that is set, which serves every document.
  type AtPath = Program & { readonly path: string };
  const atPath = new Service<Server, AtPath>({
    isNeeded: () => handled().length > 0,
    now: () => performance.now(),
    gaveUp: (program) => gaveUp(`at "${program.path}"`),
    create: ({ path: ferr, workers }, lost) =>
      makeServer(
        { workers },
        {
          launch: () => launch(ferr),
          lost,
          failed: (problem) => tell(pathFailure(ferr, problem, platform)),
        },
      ),
  });

  // The versions that the projects name, each of which serves the documents of its projects.
  const { env } = process;
  const copies: Copies = {
    target: new SessionTarget({
      platform,
      arch: process.arch,
      report: () => readReport(process.report),
    }),
    keys: RELEASE_KEYS,
    cache: cacheDirectory({ platform, env, home: homedir() }),
    platform,
  };
  const runVersion = (
    version: string,
    workers: number | undefined,
    folders: () => ReadonlySet<string>,
  ): Runner => {
    const starter = new Starter(version, copies);
    const failed = async (problem: Problem): Promise<void> => {
      const failure = await versionFailure(version, problem, starter);
      if (failure === "tryOther") {
        info(`The system did not run "${starter.binary}", so another build is used from now on`);
        await service.retry();
      } else {
        tell(failure);
      }
    };
    const service = new Service<Server, string>({
      isNeeded: () => folders().size > 0,
      now: () => performance.now(),
      gaveUp: () => gaveUp(`of version ${version}`),
      create: (_version, lost) =>
        makeServer(
          { workers, folders },
          {
            launch: (isWanted) => starter.launch(isWanted),
            opened: () => starter.opened(),
            lost,
            failed: (problem) => run(failed(problem)),
          },
        ),
    });
    run(service.use(version));
    return {
      letGo: () => service.letGo(),
      update: (isNew) => {
        if (isNew) {
          notices.forget(versionCause(version));
        }
        run(service.update(isNew));
      },
      wait: () => service.wait(),
      stop: () => service.use(undefined),
    };
  };
  /** The folder that a person is told of: the one that is open, or else the file's own. */
  const openFolder = (folder: string): string =>
    vscode.workspace.getWorkspaceFolder(vscode.Uri.file(folder))?.uri.fsPath ?? folder;
  const example = String(context.extension.packageJSON.version);
  const projects = new Projects({
    folders: () => handled().map(({ uri }) => path.dirname(uri.fsPath)),
    find: versionFor,
    run: runVersion,
    noVersion: (problem: NoVersion) => {
      const told =
        problem.kind === "noFile" ? { ...problem, folder: openFolder(problem.folder) } : problem;
      const place = told.kind === "noFile" ? told.folder : told.file;
      tell({ cause: `${told.kind} ${place}`, message: noVersionMessage(told, example) });
    },
    info,
  });

  /** The number of the newest program. */
  let newest = 0;
  const use = async (program: Program | undefined): Promise<void> => {
    newest += 1;
    const current = newest;
    // Every server has ended before the next one starts, so there are never two formatters.
    await Promise.all([atPath.use(undefined), projects.stop()]);
    if (current !== newest || program === undefined) {
      return;
    }
    const { path: ferr } = program;
    await (ferr === undefined
      ? projects.start(program.workers)
      : atPath.use({ ...program, path: ferr }));
  };
  const finder = new Finder(
    {
      platform,
      settings: () => vscode.workspace.getConfiguration("ferrocup"),
      wait: () => {
        atPath.wait();
        projects.wait();
      },
      use: (program) => run(use(program)),
      info,
      error,
    },
    notices,
  );
  stop = async () => {
    finder.dispose();
    try {
      await use(undefined);
    } finally {
      // VS Code disposes the subscriptions without waiting for this, and a log that is disposed throws.
      log.dispose();
    }
  };
  const look = (): void => run(projects.look());
  // It covers the open folders. A file above them is read again when a document is opened.
  const watcher = vscode.workspace.createFileSystemWatcher("**/ferrocup.toml");
  // A program may delete the file and write it again, so a change is looked at when that is over.
  let later: NodeJS.Timeout | undefined;
  const lookSoon = (): void => {
    clearTimeout(later);
    later = setTimeout(look, 200);
  };
  context.subscriptions.push(
    finder,
    watcher,
    watcher.onDidCreate(lookSoon),
    watcher.onDidChange(lookSoon),
    watcher.onDidDelete(lookSoon),
    vscode.commands.registerCommand("ferrocup.restartServer", async () => {
      notices.forget();
      // The settings are read afresh, and every server there is gives way to a new one.
      await finder.look();
    }),
    vscode.commands.registerCommand("ferrocup.showLog", () => log.show()),
    vscode.workspace.onDidOpenTextDocument((document) => {
      if (isHandled(document)) {
        atPath.startIfNeeded();
        look();
      }
    }),
    vscode.workspace.onDidSaveTextDocument((document) => {
      if (path.basename(document.fileName) === "ferrocup.toml") {
        look();
      }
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
