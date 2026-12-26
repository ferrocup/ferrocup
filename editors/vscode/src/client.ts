// The language client, which speaks the protocol with a server and connects it to VS Code. What is said
// here of the order of its steps is from the source of vscode-languageclient 12.0.0, under the MIT
// license: `lib/common/client.js` and `lib/node/main.js`.

import {
  CloseAction,
  ErrorAction,
  ErrorCodes,
  LanguageClient,
  type LanguageClientOptions,
  MessageType,
  ResponseError,
  RevealOutputChannelOn,
  ShowMessageNotification,
  State,
} from "vscode-languageclient/node";
import { EndOfLine, type LogOutputChannel, type TextDocument, TextEdit } from "vscode";

import { fitEndings } from "./endings.ts";
import type { Message } from "./messages.ts";
import type { Client, Steps } from "./server.ts";

/** A client whose errors go to the log alone. The extension itself shows what a person must know. */
class QuietClient extends LanguageClient {
  override error(message: string, data?: unknown): void {
    super.error(message, data, false);
  }
}

/**
 * Connects a server, and sends it the number of workers when there is one. `isUsed` says whether it may be sent a document or a request, and `show` shows what
 * the server asks to show.
 */
export function connect(
  steps: Steps,
  workers: number | undefined,
  isUsed: () => boolean,
  show: (message: Message) => void,
  log: LogOutputChannel,
): Client {
  const whenUsed = async (send: () => Promise<void>): Promise<void> => {
    if (isUsed()) {
      await send();
    }
  };
  const options: LanguageClientOptions = {
    documentSelector: [
      { scheme: "file", language: "java" },
      // By its name, because VS Code may know no language for TOML.
      { scheme: "file", pattern: "**/ferrocup.toml" },
    ],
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
  return {
    start: () => client.start(),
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
