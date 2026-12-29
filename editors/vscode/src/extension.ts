// What VS Code loads. Keep it thin: put a rule that needs no editor in a module that does not import
// `vscode`, with tests.

import assert from "node:assert/strict";
import { homedir, tmpdir } from "node:os";
import * as path from "node:path";

import * as vscode from "vscode";

import { RELEASES, isAllowed } from "./address.ts";
import { ownPath } from "./binary.ts";
import { cacheDirectory } from "./cache.ts";
import { type Connection, connect } from "./client.ts";
import { createConfig, printedVersion } from "./create-config.ts";
import { ANSWERS, Downloads, ownAsking } from "./downloads.ts";
import {
  type Failure,
  noVersionFailure,
  pathFailure,
  versionCause,
  versionFailure,
} from "./failures.ts";
import { Ferr } from "./ferr.ts";
import { FormatProject } from "./format-project.ts";
import { Finder, type Program } from "./finder.ts";
import { isWithin, projectsOfFile, projectsOfWindow } from "./folders.ts";
import { Installer } from "./install.ts";
import { RELEASE_KEYS } from "./keys.ts";
import { launch } from "./launch.ts";
import {
  type Message,
  NOT_ON_DISK,
  NO_FOLDER,
  isHandled,
  noPrintedVersionMessage,
  stoppedMessage,
} from "./messages.ts";
import { Notices, withoutLinks } from "./notices.ts";
import { Projects, type Runner } from "./projects.ts";
import { type Question, ask } from "./question.ts";
import { type Problem, Server, type ServerOptions } from "./server.ts";
import { Service } from "./service.ts";
import { showSettings } from "./show-settings.ts";
import { SettingsPages } from "./settings-pages.ts";
import { type Copies, Starter } from "./starter.ts";
import { SessionTarget, readReport } from "./target.ts";
import { versionFor } from "./version.ts";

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
  const documentFolders = (): string[] => handled().map(({ uri }) => path.dirname(uri.fsPath));
  const { platform } = process;
  const settings = (): vscode.WorkspaceConfiguration =>
    vscode.workspace.getConfiguration("ferrocup");
  const notices = new Notices({
    show: ({ text, buttons, isWarning, isNews }) =>
      isNews
        ? vscode.window.showInformationMessage(text, ...buttons)
        : isWarning
          ? vscode.window.showWarningMessage(text, ...buttons)
          : vscode.window.showErrorMessage(text, ...buttons),
    press: async (button, { setting = "ferrocup.path", createIn }) => {
      if (button === "Create ferrocup.toml") {
        await create(createIn);
      } else if (button === "Open Setting") {
        await vscode.commands.executeCommand("workbench.action.openSettings", setting);
      } else if (button === "Restart Server") {
        await vscode.commands.executeCommand("ferrocup.restartServer");
      } else {
        log.show();
      }
    },
  });
  /** Shows what is wrong, once for each cause, and writes it to the log each time. */
  const tell = ({ cause, message, logged = message.text }: Failure): void => {
    error(logged);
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
  const cache = cacheDirectory({ platform, env, home: homedir() });
  const copies: Copies = {
    target: new SessionTarget({
      platform,
      arch: process.arch,
      report: () => readReport(process.report),
    }),
    keys: RELEASE_KEYS,
    cache,
    platform,
  };
  // Without a cache directory no copy is looked for, so none is needed.
  const installer =
    cache === undefined
      ? undefined
      : new Installer(
          { cache, temporary: tmpdir(), platform },
          { keys: RELEASE_KEYS, source: { releases: RELEASES, isAllowed } },
        );
  /** Whether open files wait for a server of a version, by the version. */
  const waiting = new Map<string, () => boolean>();
  /** Starts the server of a version again when it failed, by the version. */
  const startAgain = new Map<string, () => Promise<void>>();
  const downloads = new Downloads({
    asking: () =>
      installer === undefined || ownPath(settings().inspect("path")) !== undefined
        ? undefined
        : ownAsking(settings().inspect("download")),
    isNeeded: (version, target) =>
      (waiting.get(version)?.() === true || ferr.isNeeded(version)) &&
      copies.target.current === target,
    offer: (text) => vscode.window.showInformationMessage(text, ...ANSWERS),
    setAlways: () => settings().update("download", "always", vscode.ConfigurationTarget.Global),
    obtain: async (version, target) => {
      assert.ok(installer);
      return vscode.window.withProgress(
        {
          location: vscode.ProgressLocation.Notification,
          title: `Downloading Ferrocup ${version}`,
        },
        () => installer.obtain(version, target),
      );
    },
    tell,
    info,
    error,
  });
  const runVersion = (
    version: string,
    workers: number | undefined,
    folders: () => ReadonlySet<string>,
  ): Runner => {
    const starter = new Starter(version, copies);
    // A file that was closed is one of the folders' until the versions are next looked for.
    const isOpen = (): boolean => documentFolders().some((it) => folders().has(it));
    const failed = async (problem: Problem): Promise<void> => {
      const { failure, next } = await versionFailure(version, problem, starter);
      if (failure !== undefined) {
        tell(failure);
      }
      const { target } = starter;
      if (next === "tryOther") {
        info(`The system did not run "${starter.binary}", so another build is used from now on`);
        await service.retry();
      } else if (next === "get" && target !== undefined) {
        const met = await downloads.need(version, target);
        // While the offer waited, another version may have shown that the system needs the other build.
        if (met === true || copies.target.current !== target) {
          // Another need may have started it by now, and that server stays.
          await service.update(true);
        } else if (met === "notNeeded") {
          await service.forget();
          // The next document starts it, and one may have been opened meanwhile.
          if (isOpen()) {
            service.startIfNeeded();
          }
        }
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
    waiting.set(version, () => service.isMissing && isOpen());
    startAgain.set(version, () => service.update(true));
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
  /** The open folder that a folder is in. */
  const openFolder = (folder: string): string | undefined =>
    vscode.workspace.getWorkspaceFolder(vscode.Uri.file(folder))?.uri.fsPath;
  const example = String(context.extension.packageJSON.version);
  const projects = new Projects({
    folders: documentFolders,
    find: versionFor,
    run: runVersion,
    noVersion: (problem) => tell(noVersionFailure(problem, example, openFolder)),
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
      settings,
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
  /** Shows a message to a person who asked for something, whatever was shown before. */
  const say = (message: Message): void => run(notices.showAgain(message));
  const tellAgain = ({ message, logged = message.text }: Failure): void => {
    error(logged);
    say(message);
  };
  /** What `ferr` runs with for a command, which is what a server would be started with. */
  const ferr: Ferr = new Ferr({
    platform,
    program: async () => {
      const read = await finder.program();
      if ("program" in read) {
        return read.program;
      }
      error(read.message.text);
      say(read.message);
      return undefined;
    },
    find: versionFor,
    starter: (version) => new Starter(version, copies),
    get: async (version, target) => {
      const met = await downloads.need(version, target);
      if (met === true) {
        // Its server may have failed for want of this copy.
        run(startAgain.get(version)?.() ?? Promise.resolve());
      }
      return met;
    },
    tell: tellAgain,
    noVersion: (problem) => tellAgain(noVersionFailure(problem, example, openFolder)),
    forget: (cause) => notices.forget(cause),
    info,
  });
  const openFolders = (): string[] =>
    (vscode.workspace.workspaceFolders ?? [])
      .filter(({ uri }) => uri.scheme === "file")
      .map(({ uri }) => uri.fsPath);
  /** Asks a question, whose names of files and folders form no link. */
  const askSafely = (question: Question): Promise<boolean> =>
    ask({ ...question, text: withoutLinks(question.text) });
  const create = (folder?: string): Promise<void> =>
    createConfig(
      {
        open: openFolders(),
        pickFolder: (folders) =>
          vscode.window.showQuickPick(folders, { placeHolder: "The top folder of the project" }),
        pickJava: (versions) =>
          vscode.window.showQuickPick(versions, {
            placeHolder: "The version of Java that the project's code is written in",
          }),
        find: versionFor,
        ask: askSafely,
        ferrocup: async (at) => {
          const printed = await ferr.printed(at);
          if (printed === undefined || printed === "notSet") {
            // One release has both, so there is a `ferr` of the extension's version.
            return printed && example;
          }
          const version = printedVersion(printed.ran.stdout);
          if (version === undefined) {
            say(noPrintedVersionMessage(printed.path));
          }
          return version;
        },
        show: async (file) => {
          await vscode.window.showTextDocument(vscode.Uri.file(file));
        },
        say,
      },
      folder,
    );
  /** The project that a command is for, which a person picks when there are several. */
  const project = async (placeHolder: string): Promise<string | undefined> => {
    const front = vscode.window.activeTextEditor?.document.uri;
    const open = openFolders();
    const isFile = front?.scheme === "file";
    const projects = isFile
      ? await projectsOfFile(front.fsPath, vscode.workspace.getWorkspaceFolder(front)?.uri.fsPath)
      : await projectsOfWindow(open);
    if (projects.length > 1) {
      return vscode.window.showQuickPick(projects, { placeHolder });
    }
    const [only] = projects;
    if (only === undefined) {
      const folder = isFile ? path.dirname(front.fsPath) : open[0];
      if (folder === undefined) {
        say(NO_FOLDER);
      } else {
        tellAgain(noVersionFailure({ kind: "noFile", folder }, example, openFolder));
      }
    }
    return only;
  };
  const formatProject = new FormatProject({
    platform,
    run: (...run) => ferr.run(...run),
    unsaved: (folder) =>
      vscode.workspace.textDocuments
        .filter(
          (document) =>
            document.isDirty &&
            ((isHandled(document) && isWithin(folder, document.uri.fsPath)) ||
              // One above the project counts there too.
              (isSettingsFile(document) &&
                (isWithin(folder, document.uri.fsPath) ||
                  isWithin(path.dirname(document.uri.fsPath), folder)))),
        )
        .map((document) => ({
          name: path.basename(document.fileName),
          save: () => document.save(),
        })),
    ask: askSafely,
    progress: (title, cancellable, work) =>
      vscode.window.withProgress(
        {
          location: vscode.ProgressLocation.Notification,
          title: withoutLinks(title),
          cancellable,
        },
        (_progress, token) => {
          const cancel = new AbortController();
          token.onCancellationRequested(() => cancel.abort());
          return work(cancel.signal);
        },
      ),
    show: say,
  });
  const pages = new SettingsPages();
  const showSettingsInFront = async (): Promise<void> => {
    const front = vscode.window.activeTextEditor?.document.uri;
    if (front !== undefined && front.scheme !== "file") {
      say(NOT_ON_DISK);
      return;
    }
    const target = front?.fsPath ?? (await project("The project to show the settings of"));
    if (target === undefined) {
      return;
    }
    const folder = front === undefined ? target : path.dirname(target);
    await vscode.window.withProgress(
      { location: vscode.ProgressLocation.Window, title: "Ferrocup: reading the settings" },
      () =>
        showSettings(target, folder, {
          run: (...run) => ferr.run(...run),
          find: versionFor,
          isUnsaved: (file) =>
            vscode.workspace.textDocuments.some(
              ({ uri, isDirty }) => isDirty && uri.scheme === "file" && uri.fsPath === file,
            ),
          display: (name, text) => pages.display(name, text),
          noVersion: (problem) => tellAgain(noVersionFailure(problem, example, openFolder)),
          show: say,
        }),
    );
  };
  stop = async () => {
    finder.dispose();
    ferr.dispose();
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
    vscode.commands.registerCommand("ferrocup.formatProject", () =>
      formatProject.run(() => project("The project to format")),
    ),
    vscode.commands.registerCommand("ferrocup.showSettings", showSettingsInFront),
    // What a key binding hands to a command is no folder.
    vscode.commands.registerCommand("ferrocup.createConfig", () => create()),
    pages,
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
      // The setting for downloads concerns no server that runs.
      if (
        change.affectsConfiguration("ferrocup.path") ||
        change.affectsConfiguration("ferrocup.workers")
      ) {
        downloads.changed();
        run(finder.look());
      } else if (change.affectsConfiguration("ferrocup.download")) {
        downloads.changed();
        projects.tryAgain();
      }
    }),
  );
  run(finder.look());
}

/** Whether a document is a file on the disk that says what is formatted, and how. */
function isSettingsFile({ uri, fileName }: vscode.TextDocument): boolean {
  return uri.scheme === "file" && ["ferrocup.toml", ".gitignore"].includes(path.basename(fileName));
}

/** VS Code calls this when the window closes or the extension is turned off, and waits for it. */
export async function deactivate(): Promise<void> {
  await stop?.();
}
