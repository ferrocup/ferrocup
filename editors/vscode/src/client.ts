// The language client, which speaks the protocol with a server and connects it to VS Code. What is said
// here of the order of its steps is from the source of vscode-languageclient 12.0.0, under the MIT
// license: `client.js`, `features.js` and `textSynchronization.js` in `lib/common`, and
// `lib/node/main.js`.

import { randomUUID } from "node:crypto";

import {
  CancellationToken,
  CloseAction,
  DidChangeTextDocumentNotification,
  DidCloseTextDocumentNotification,
  DidOpenTextDocumentNotification,
  DocumentFormattingRequest,
  DocumentRangeFormattingRequest,
  type DynamicFeature,
  ErrorAction,
  ErrorCodes,
  type GlobPattern,
  LanguageClient,
  type LanguageClientOptions,
  MessageType,
  ResponseError,
  type Registration,
  RevealOutputChannelOn,
  type ServerCapabilities,
  ShowMessageNotification,
  State,
  type TextDocumentFilter,
} from "vscode-languageclient/node";
import { EndOfLine, type LogOutputChannel, type TextDocument, TextEdit, Uri } from "vscode";

import { fitEndings } from "./endings.ts";
import type { Message } from "./messages.ts";
import type { Client, Steps } from "./server.ts";
import { NoCopy } from "./starter.ts";

/** A client whose errors go to the log alone. The extension itself shows what a person must know. */
class QuietClient extends LanguageClient {
  override error(message: string, data?: unknown): void {
    // The extension says in the log what follows from that, and most often it is only a download.
    if (data instanceof NoCopy) {
      return;
    }
    super.error(message, data, false);
  }
}

/** What is the server's, and what becomes of its words. */
export interface Connection {
  /** The number of workers to send it, when there is one. */
  readonly workers: number | undefined;
  /**
   * The folders whose documents are the server's own, as they are now. Without it every document that
   * Ferrocup handles is.
   */
  readonly folders?: () => ReadonlySet<string>;
  /** Whether it may be sent a document or a request. */
  readonly isUsed: () => boolean;
  /** Shows what the server asks to show. */
  readonly show: (message: Message) => void;
  readonly log: LogOutputChannel;
}

/** The documents that Ferrocup handles, everywhere or right in one folder. */
function selectorFor(folder?: string): TextDocumentFilter[] {
  // A folder's own path is no pattern, so a `[` in it stands for itself.
  const within = (pattern: string): GlobPattern =>
    folder === undefined ? `**/${pattern}` : { baseUri: Uri.file(folder).toString(), pattern };
  return [
    { scheme: "file", language: "java", ...(folder !== undefined && { pattern: within("*") }) },
    // By its name, because VS Code may know no language for TOML.
    { scheme: "file", pattern: within("ferrocup.toml") },
  ];
}

/** Connects a server. */
export function connect(steps: Steps, connection: Connection): Client {
  const { workers, folders, isUsed, show, log } = connection;
  const whenUsed = async (send: () => Promise<void>): Promise<void> => {
    if (isUsed()) {
      await send();
    }
  };
  const narrowed = new Narrowed();
  const options: LanguageClientOptions = {
    // With no filter the client registers for no document. `refresh` then does, folder by folder.
    documentSelector: folders === undefined ? selectorFor() : [],
    // The server takes no null, so the option is left out.
    ...(workers !== undefined && { initializationOptions: { workers } }),
    // The client writes the server's log messages and its standard error there.
    outputChannel: log,
    revealOutputChannelOn: RevealOutputChannelOn.Never,
    initializationFailedHandler: (error) => {
      steps.notOpened(error);
      return false;
    },
    errorHandler: {
      error: (error) => {
        steps.broken(error);
        return { action: ErrorAction.Continue, handled: true };
      },
      // Never the client's own restart: a late failure of the old connection would be taken for one of
      // the new. A new server gets a new client.
      closed: () => {
        steps.closed();
        return { action: CloseAction.DoNotRestart, handled: true };
      },
    },
    middleware: {
      // The server asks to be the formatter of every Java file, and other servers run beside it.
      handleRegisterCapability: async (params, next) => {
        const isNarrowed = ({ registerOptions }: Registration): boolean =>
          folders !== undefined && registerOptions?.documentSelector !== undefined;
        const others = params.registrations.filter((asked) => !isNarrowed(asked));
        await next({ registrations: others }, CancellationToken.None);
        narrowed.ask(params.registrations.filter(isNarrowed));
        refresh();
      },
      // The client opens the documents right after the answer to `initialize`, before it can be
      // stopped. Every notice about a document goes through these three, and every request through the
      // fourth.
      didOpen: (document, next) => whenUsed(() => next(document)),
      didChange: (change, next) => whenUsed(() => next(change)),
      didClose: (document, next) => whenUsed(() => next(document)),
      provideDocumentFormattingEdits: async (document, options, token, next) =>
        fit(document, await next(document, options, token), true),
      provideDocumentRangeFormattingEdits: async (document, range, options, token, next) =>
        fit(document, await next(document, range, options, token), false),
      // With this error the client gives VS Code no result, and says nothing.
      sendRequest: async (type, param, token, next) => {
        if (!isUsed()) {
          throw new ResponseError(ErrorCodes.ConnectionInactive, "The server is not used");
        }
        return next(type, param, token);
      },
    },
  };
  // With a function that starts the program, the client starts nothing by itself.
  const client = new QuietClient("ferrocup", "Ferrocup", () => steps.launch(), options);
  client.onDidChangeState(({ newState }) => {
    if (newState === State.Running) {
      steps.opened(client.initializeResult);
    }
  });
  // This takes the place of what the client does, which shows no button.
  client.onNotification(ShowMessageNotification.type, ({ type, message }) =>
    show({ text: message, buttons: ["Show Log"], isWarning: type !== MessageType.Error }),
  );
  let isReady = false;
  const refresh = (): void => {
    if (folders !== undefined && isReady && isUsed() && client.state === State.Running) {
      narrowed.registerFor(client, folders());
    }
  };
  return {
    start: async () => {
      await client.start();
      // Before this the client has not told the server that it is initialized.
      isReady = true;
      narrowed.ask(standing(client.initializeResult?.capabilities));
      refresh();
    },
    refresh,
    stop: async () => {
      if (client.state === State.Running) {
        // The client still sets things up for a moment after the answer to `initialize`. While it runs,
        // this is the start that is on its way, and starts nothing.
        await client.start();
        await client.stop();
      }
    },
  };
}

/** What a server's answer to `initialize` asks to be registered for, without another message. */
function standing(capabilities: ServerCapabilities = {}): Registration[] {
  const {
    textDocumentSync: sync,
    documentFormattingProvider: formats,
    documentRangeFormattingProvider: formatsRanges,
  } = capabilities;
  const { openClose, change } =
    typeof sync === "number" ? { openClose: sync !== 0, change: sync } : (sync ?? {});
  const asked: Registration[] = [];
  const ask = (method: string, registerOptions: object = {}): void =>
    void asked.push({ id: randomUUID(), method, registerOptions });
  if (openClose) {
    ask(DidOpenTextDocumentNotification.method);
    ask(DidCloseTextDocumentNotification.method);
  }
  if (change) {
    ask(DidChangeTextDocumentNotification.method, { syncKind: change });
  }
  if (formats) {
    ask(DocumentFormattingRequest.method, typeof formats === "object" ? formats : {});
  }
  if (formatsRanges) {
    const options = typeof formatsRanges === "object" ? formatsRanges : {};
    ask(DocumentRangeFormattingRequest.method, options);
  }
  return asked;
}

/**
 * What a server asked to be registered for, registered for one folder at a time. The client opens a
 * folder's open documents on the server with that, and closes them on it when it is taken back.
 */
class Narrowed {
  readonly #asked: Registration[] = [];
  /** How to take back what is registered, by the folder and then by what was asked for. */
  readonly #registered = new Map<string, Map<Registration, () => void>>();

  /** Adds to what is registered for each folder from now on. */
  ask(asked: readonly Registration[]): void {
    this.#asked.push(...asked);
  }

  /** Takes back what is registered for any other folder, and registers for these. */
  registerFor(client: LanguageClient, folders: ReadonlySet<string>): void {
    for (const [folder, registered] of this.#registered) {
      if (!folders.has(folder)) {
        this.#registered.delete(folder);
        // The formatter goes before the document is closed on the server.
        for (const takeBack of [...registered.values()].reverse()) {
          takeBack();
        }
      }
    }
    for (const folder of folders) {
      const registered = this.#registered.get(folder) ?? new Map<Registration, () => void>();
      this.#registered.set(folder, registered);
      for (const asked of this.#asked) {
        if (!registered.has(asked)) {
          registered.set(asked, register(client, asked, folder));
        }
      }
    }
  }
}

/** Registers one thing for the documents right in a folder, and gives what takes that back. */
function register(
  client: LanguageClient,
  { method, registerOptions }: Registration,
  folder: string,
): () => void {
  // The method is one that a server asked for, so the client may know none of its name.
  const feature = client.getFeature(method as typeof DocumentFormattingRequest.method) as
    | DynamicFeature<object>
    | undefined;
  const isSync = method.startsWith("textDocument/did");
  const documentSelector = selectorFor(folder).filter(
    // `ferrocup.toml` is sent to the server, which shows its problems and does nothing else with it.
    ({ language }) => isSync || language === "java",
  );
  const id = randomUUID();
  feature?.register({ id, registerOptions: { ...registerOptions, documentSelector } });
  return () => feature?.unregister(id);
}

/** Fits the server's edits to the document's line ending, and sets that one when it is to change. */
function fit(
  document: TextDocument,
  edits: TextEdit[] | null | undefined,
  isWhole: boolean,
): TextEdit[] {
  const own = document.eol === EndOfLine.LF ? "\n" : "\r\n";
  const described = (edits ?? []).map(({ range, newText }) => ({
    range,
    newText,
    oldText: document.getText(range),
  }));
  const { edits: fitted, ending } = fitEndings(described, own, isWhole);
  const result = fitted.map(({ range, newText }) => TextEdit.replace(range, newText));
  if (ending !== undefined) {
    result.push(TextEdit.setEndOfLine(ending === "\n" ? EndOfLine.LF : EndOfLine.CRLF));
  }
  return result;
}
