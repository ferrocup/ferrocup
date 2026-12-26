// The words of every notification, and the files that Ferrocup handles.

import type { PathProblem } from "./binary.ts";
import { PROTOCOL_VERSIONS, type Reported } from "./protocol.ts";

/** A button of a notification. */
export type Button = "Open Setting" | "Restart Server" | "Show Log";

export interface Message {
  readonly text: string;
  readonly buttons: readonly Button[];
  /** The setting that "Open Setting" opens, when it is not the path. */
  readonly setting?: "ferrocup.workers";
  /** Whether it is a warning. Any other message is an error. */
  readonly isWarning?: boolean;
}

/** What a person is told when there is no `ferr` to start. */
export function pathMessage(problem: PathProblem, platform: NodeJS.Platform): Message {
  const example = platform === "win32" ? "C:\\tools\\ferr.exe" : "/usr/local/bin/ferr";
  switch (problem.kind) {
    case "notSet":
      return {
        text: `Ferrocup needs the path of ferr. Set ferrocup.path to it, such as ${example}.`,
        buttons: ["Open Setting"],
      };
    case "notAbsolute":
      return {
        text: `ferrocup.path must be an absolute path, such as ${example}. It is "${problem.value}".`,
        buttons: ["Open Setting"],
      };
    case "noFile":
      return {
        text: `ferrocup.path is "${problem.path}", and no file is there.`,
        buttons: ["Open Setting"],
      };
    case "cannotRun":
      return {
        text: `ferrocup.path is "${problem.path}", which cannot be run: ${problem.reason}`,
        buttons: ["Open Setting", "Show Log"],
      };
  }
}

/** What a person is told when the number of workers is none. */
export function workersMessage(value: string): Message {
  return {
    text: `ferrocup.workers must be a whole number, such as 4, or 0 for as many as the system can run at once. It is ${value}.`,
    buttons: ["Open Setting"],
    setting: "ferrocup.workers",
  };
}

/** What a person is told when the program at the path did not open a session as `ferr lsp` does. */
export function noAnswerMessage(path: string): Message {
  return {
    text: `ferrocup.path is "${path}", and that program did not answer as ferr lsp does.`,
    buttons: ["Open Setting", "Restart Server", "Show Log"],
  };
}

/** What a person is told when a server stopped too often to be started again. */
export function stoppedMessage(path: string): Message {
  return {
    text: `The Ferrocup server at "${path}" keeps stopping, so it is not started again.`,
    buttons: ["Restart Server", "Show Log"],
  };
}

/** How a server ended, for the log. The product document has the exit codes of `ferr lsp`. */
export function endText(code: number | null, signal: string | null): string {
  if (code === null) {
    return `was ended by ${signal}`;
  }
  const meanings: Readonly<Record<number, string>> = {
    0: "it was shut down",
    1: "it was stopped without a shutdown",
    2: "it can't use its arguments",
    3: "the stream of messages was broken",
    101: "Ferrocup itself failed",
  };
  const meaning = meanings[code];
  return `ended with exit code ${code}${meaning === undefined ? "" : `: ${meaning}`}`;
}

/** What a person is told when the extension does not work with the server that `ferr` started. */
export function protocolMessage(
  path: string,
  { protocolVersion, ferr }: Reported,
  supported: readonly number[] = PROTOCOL_VERSIONS,
): Message {
  const program = ferr === undefined ? `"${path}"` : `ferr ${ferr} at "${path}"`;
  const speaks =
    protocolVersion === undefined
      ? "reports no version of Ferrocup's protocol"
      : `speaks version ${protocolVersion} of Ferrocup's protocol`;
  const versions = `version${supported.length === 1 ? "" : "s"} ${supported.join(", ")}`;
  return {
    text: `The Ferrocup extension cannot use ${program}. It ${speaks}, and the extension works with ${versions}.`,
    buttons: ["Open Setting", "Show Log"],
  };
}

/** What is asked of a document. */
export interface Document {
  readonly languageId: string;
  readonly fileName: string;
  readonly uri: { readonly scheme: string };
}

/** Whether a document is one that Ferrocup handles: a Java file or a `ferrocup.toml`, on disk. */
export function isHandled({ languageId, fileName, uri }: Document): boolean {
  return (
    uri.scheme === "file" && (languageId === "java" || /(^|[\\/])ferrocup\.toml$/.test(fileName))
  );
}
