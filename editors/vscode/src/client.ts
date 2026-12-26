// The language client, which speaks the protocol with a server and connects it to VS Code. What is said
// here of the order of its steps is from the source of vscode-languageclient 12.0.0, under the MIT
// license: `lib/common/client.js` and `lib/node/main.js`.

import {
  CloseAction,
  ErrorAction,
  ErrorCodes,
  LanguageClient,
  type LanguageClientOptions,
  ResponseError,
  State,
} from "vscode-languageclient/node";
import { EndOfLine, type LogOutputChannel, type TextDocument, TextEdit } from "vscode";

import { fitEndings } from "./endings.ts";
import type { Client, Steps } from "./server.ts";

/** Connects a server. `isUsed` says whether it may be sent a document or a request. */
export function connect(steps: Steps, isUsed: () => boolean, log: LogOutputChannel): Client {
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
    outputChannel: log,
    initializationFailedHandler: (error) => {
      steps.notOpened(error);
      return false;
    },
    errorHandler: {
      error: (error) => {
        steps.broken(error);
        return { action: ErrorAction.Continue, handled: true };
      },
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
  // A function that starts the program is called for every start, and the client starts nothing by
  // itself.
  const client = new LanguageClient("ferrocup", "Ferrocup", () => steps.launch(), options);
  client.onDidChangeState(({ newState }) => {
    if (newState === State.Running) {
      steps.opened(client.initializeResult);
    }
  });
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
